use crate::{
    auth,
    collab::{self, AppliedOperation, OwnerReplacement, TextOperation},
    db,
    state::{AppState, ConnectionSlot, NoteUpdate, PresenceUser, RoomEvent, SharedState},
};
use axum::{
    extract::{
        Path, State, WebSocketUpgrade,
        ws::{Message, WebSocket},
    },
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use futures_util::{SinkExt, StreamExt};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::HashSet,
    time::{Duration, Instant},
};
use tracing::{debug, info, warn};

mod pad;

pub use pad::upgrade_pad;

const FIRST_MESSAGE_TIMEOUT: Duration = Duration::from_secs(15);
const MAX_MESSAGE_BYTES: usize = 8 * 1024 * 1024;
const DOCUMENT_GONE: &str = "This note was moved or deleted.";
const HEARTBEAT_INTERVAL_MS: u64 = 10_000;
const HEARTBEAT_TIMEOUT_MS: u64 = 30_000;
const MAX_RECONNECT_DELAY_MS: u64 = 12_000;
const LATENCY_SAMPLE_WINDOW: usize = 20;

#[derive(Debug, Clone, Default, Deserialize)]
struct ClientDiagnostics {
    #[serde(default)]
    language: Option<String>,
    #[serde(default)]
    timezone: Option<String>,
    #[serde(default)]
    platform: Option<String>,
}

#[derive(Debug, Clone)]
struct RequestClientContext {
    client_id: String,
    user_agent: Option<String>,
    accept_language: Option<String>,
}

impl RequestClientContext {
    fn from_headers(headers: &HeaderMap, client_key: &str) -> Self {
        let digest = Sha256::digest(client_key.as_bytes());
        Self {
            client_id: hex::encode(&digest[..8]),
            user_agent: diagnostic_header(headers, header::USER_AGENT.as_str(), 180),
            accept_language: diagnostic_header(headers, header::ACCEPT_LANGUAGE.as_str(), 100),
        }
    }
}

#[derive(Debug, Serialize)]
struct QualityThresholds {
    excellent_max_ms: u64,
    good_max_ms: u64,
    degraded_max_ms: u64,
}

#[derive(Debug, Serialize)]
struct DiagnosticClient {
    id: String,
    user_agent: Option<String>,
    accept_language: Option<String>,
    language: Option<String>,
    timezone: Option<String>,
    platform: Option<String>,
}

#[derive(Debug, Serialize)]
struct ConnectionDiagnostics {
    heartbeat_interval_ms: u64,
    heartbeat_timeout_ms: u64,
    max_reconnect_delay_ms: u64,
    latency_sample_window: usize,
    quality_thresholds: QualityThresholds,
    client: DiagnosticClient,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum ClientMessage {
    Authenticate {
        password: Option<String>,
        access_token: Option<String>,
        nickname: Option<String>,
        guest_id: Option<String>,
        color: Option<String>,
        #[serde(default)]
        diagnostics: Option<ClientDiagnostics>,
        #[serde(default)]
        client_id: Option<String>,
        #[serde(default)]
        known_revision_id: Option<i64>,
    },
    Update {
        base_revision_id: i64,
        update_id: u64,
        operation: TextOperation,
        #[serde(default)]
        owner_replacements: Vec<OwnerReplacement>,
    },
    Ping {
        nonce: u64,
    },
    Chat {
        text: String,
    },
    SetColor {
        color: Option<String>,
    },
}

#[derive(Debug, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum ServerMessage {
    Authenticated {
        workspace_title: String,
        note_title: String,
        content: String,
        owner_map: String,
        revision_id: i64,
        access_level: String,
        catchup_operations: Vec<AppliedOperation>,
        acknowledged_update_ids: Vec<u64>,
        resync_required: bool,
    },
    Document {
        base_revision_id: i64,
        revision_id: i64,
        updated_at: String,
        author: Option<String>,
        client_id: String,
        update_id: u64,
        operation: TextOperation,
        owner_replacements: Vec<OwnerReplacement>,
    },
    Resync {
        content: String,
        revision_id: i64,
        owner_map: String,
        acknowledged_update_ids: Vec<u64>,
    },
    Presence {
        users: Vec<PresenceUser>,
    },
    Chat {
        sender: String,
        text: String,
    },
    Pong {
        nonce: u64,
    },
    Diagnostics {
        diagnostics: ConnectionDiagnostics,
    },
    PasswordRequired,
    PasswordChanged,
    Error {
        message: String,
    },
}

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum WorkspaceWatchClientMessage {
    Authenticate {
        #[serde(default)]
        access_token: Option<String>,
        #[serde(default)]
        client_id: Option<String>,
    },
    Ping {
        nonce: u64,
    },
}

#[derive(Debug, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum WorkspaceWatchServerMessage {
    Watching,
    Pong { nonce: u64 },
    PasswordRequired,
    PasswordChanged,
    Error { message: String },
}

fn connection_diagnostics(
    request: &RequestClientContext,
    client: Option<ClientDiagnostics>,
) -> ConnectionDiagnostics {
    let client = client.unwrap_or_default();
    ConnectionDiagnostics {
        heartbeat_interval_ms: HEARTBEAT_INTERVAL_MS,
        heartbeat_timeout_ms: HEARTBEAT_TIMEOUT_MS,
        max_reconnect_delay_ms: MAX_RECONNECT_DELAY_MS,
        latency_sample_window: LATENCY_SAMPLE_WINDOW,
        quality_thresholds: QualityThresholds {
            excellent_max_ms: 100,
            good_max_ms: 250,
            degraded_max_ms: 600,
        },
        client: DiagnosticClient {
            id: request.client_id.clone(),
            user_agent: request.user_agent.clone(),
            accept_language: request.accept_language.clone(),
            language: clean_diagnostic_text(client.language, 40),
            timezone: clean_diagnostic_text(client.timezone, 80),
            platform: clean_diagnostic_text(client.platform, 80),
        },
    }
}

fn diagnostic_header(headers: &HeaderMap, name: &str, max_chars: usize) -> Option<String> {
    headers
        .get(name)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.split(',').next())
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
        .and_then(|value| clean_diagnostic_text(Some(value), max_chars))
}

fn clean_diagnostic_text(value: Option<String>, max_chars: usize) -> Option<String> {
    value
        .map(|value| {
            value
                .trim()
                .chars()
                .filter(|character| !character.is_control())
                .take(max_chars)
                .collect::<String>()
        })
        .filter(|value| !value.is_empty())
}

async fn resource_permission_from_tokens(
    state: &SharedState,
    kind: &str,
    slug: &str,
    access_tokens: &[Option<&str>],
    session_token: Option<&str>,
) -> Option<String> {
    let mut read_allowed = false;
    for token in access_tokens {
        match auth::share_access_permission(state, kind, slug, *token)
            .await
            .ok()
            .flatten()
            .as_deref()
        {
            Some("rw") => return Some("rw".into()),
            Some("ro") => read_allowed = true,
            _ => {}
        }
    }
    match auth::account_resource_permission(state, kind, slug, session_token)
        .await
        .ok()
        .flatten()
        .as_deref()
    {
        Some("rw") => Some("rw".into()),
        Some("ro") if !read_allowed => Some("ro".into()),
        _ if read_allowed => Some("ro".into()),
        _ => None,
    }
}

async fn password_access_from_tokens(
    state: &SharedState,
    kind: &str,
    slug: &str,
    access_tokens: &[Option<&str>],
) -> bool {
    for token in access_tokens {
        if crate::api::verify_password_access_token(state, kind, slug, *token)
            .await
            .unwrap_or(false)
        {
            return true;
        }
    }
    false
}

fn password_event_excludes_connection(
    except_client_id: Option<&str>,
    connection_client_id: &str,
) -> bool {
    except_client_id.is_some_and(|except_client_id| except_client_id == connection_client_id)
}

async fn current_resource_access(
    state: &SharedState,
    kind: &str,
    slug: &str,
    access_tokens: &[Option<&str>],
    session_token: Option<&str>,
    verified_password: Option<&str>,
) -> (bool, bool) {
    let permission =
        resource_permission_from_tokens(state, kind, slug, access_tokens, session_token).await;
    let (read_allowed, mut write_allowed) =
        if auth::resource_is_public_unprotected(state, kind, slug)
            .await
            .unwrap_or(false)
        {
            (true, true)
        } else {
            let write_allowed = permission.as_deref() == Some("rw")
                || password_access_from_tokens(state, kind, slug, access_tokens).await
                || password_is_current(state, kind, slug, verified_password).await;
            (write_allowed || permission.is_some(), write_allowed)
        };
    // With a directory login, guests can only edit through a share link.
    if state.ldap.is_some() && write_allowed && permission.as_deref() != Some("rw") {
        write_allowed = match session_token {
            Some(token) => auth::user_from_token(state, token)
                .await
                .ok()
                .flatten()
                .is_some(),
            None => false,
        };
    }
    (read_allowed, write_allowed)
}

/// Whether the password a connection was opened with is still the current one.
async fn password_is_current(
    state: &SharedState,
    kind: &str,
    slug: &str,
    verified_password: Option<&str>,
) -> bool {
    let Some(verified) = verified_password else {
        return false;
    };
    let current = match kind {
        "workspace" => db::find_workspace(&state.db, slug)
            .await
            .ok()
            .flatten()
            .and_then(|workspace| workspace.password_hash),
        _ => db::find_pad(&state.db, slug)
            .await
            .ok()
            .flatten()
            .and_then(|pad| pad.password_hash),
    };
    current.as_deref() == Some(verified)
}

/// Waits for the authentication message, but does not keep silent connections.
async fn receive_first(socket: &mut WebSocket) -> Option<Result<Message, axum::Error>> {
    tokio::time::timeout(FIRST_MESSAGE_TIMEOUT, socket.recv())
        .await
        .ok()
        .flatten()
}

/// Applies the connection and message limits shared by all sockets.
fn limited_upgrade(
    ws: WebSocketUpgrade,
    state: &SharedState,
    headers: &HeaderMap,
) -> Result<(WebSocketUpgrade, ConnectionSlot), Response> {
    let client_key = crate::security::client_key(headers);
    let Some(slot) = state.open_connection(&client_key) else {
        warn!(%client_key, "websocket rejected: too many connections");
        return Err((StatusCode::TOO_MANY_REQUESTS, "Too many connections").into_response());
    };
    Ok((
        ws.max_message_size(MAX_MESSAGE_BYTES)
            .max_frame_size(MAX_MESSAGE_BYTES),
        slot,
    ))
}

pub async fn upgrade_workspace_watch(
    ws: WebSocketUpgrade,
    headers: HeaderMap,
    Path(workspace_slug): Path<String>,
    State(state): State<SharedState>,
) -> Response {
    if !crate::security::websocket_origin_allowed(&headers) {
        warn!(%workspace_slug, "workspace watch websocket rejected: invalid origin");
        return (StatusCode::FORBIDDEN, "Invalid WebSocket origin").into_response();
    }
    let account_token = crate::security::session_token(&headers).map(str::to_owned);
    let share_session_token =
        crate::security::share_session_token(&headers, "workspace", &workspace_slug)
            .map(str::to_owned);
    let resource_token =
        crate::security::resource_token(&headers, "workspace", &workspace_slug).map(str::to_owned);
    let (ws, slot) = match limited_upgrade(ws, &state, &headers) {
        Ok(upgrade) => upgrade,
        Err(response) => return response,
    };
    ws.on_upgrade(move |socket| async move {
        let _slot = slot;
        handle_workspace_watch(
            socket,
            state,
            workspace_slug,
            account_token,
            share_session_token,
            resource_token,
        )
        .await;
    })
}

async fn workspace_watch_access_lost_message(
    state: &SharedState,
    workspace_slug: &str,
) -> WorkspaceWatchServerMessage {
    if db::find_workspace(&state.db, workspace_slug)
        .await
        .ok()
        .flatten()
        .is_some_and(|workspace| workspace.password_hash.is_some())
    {
        WorkspaceWatchServerMessage::PasswordRequired
    } else {
        WorkspaceWatchServerMessage::Error {
            message: "Access expired or revoked".into(),
        }
    }
}

async fn handle_workspace_watch(
    mut socket: WebSocket,
    state: SharedState,
    workspace_slug: String,
    cookie_session_token: Option<String>,
    cookie_share_session_token: Option<String>,
    cookie_password_token: Option<String>,
) {
    let (explicit_access_token, collaboration_client_id) = match receive_first(&mut socket).await {
        Some(Ok(Message::Text(text))) => {
            match serde_json::from_str::<WorkspaceWatchClientMessage>(&text) {
                Ok(WorkspaceWatchClientMessage::Authenticate {
                    access_token,
                    client_id,
                }) => (
                    access_token
                        .as_deref()
                        .map(str::trim)
                        .filter(|value| !value.is_empty() && *value != "cookie")
                        .map(str::to_owned),
                    clean_collaboration_client_id(client_id)
                        .unwrap_or_else(|| format!("watch_{}", db::random_suffix(24))),
                ),
                _ => {
                    let _ = send_workspace_watch(
                        &mut socket,
                        &WorkspaceWatchServerMessage::Error {
                            message: "Authentication required".into(),
                        },
                    )
                    .await;
                    return;
                }
            }
        }
        _ => return,
    };

    let Some(workspace) = db::find_workspace(&state.db, &workspace_slug)
        .await
        .ok()
        .flatten()
    else {
        let _ = send_workspace_watch(
            &mut socket,
            &WorkspaceWatchServerMessage::Error {
                message: "Workspace not found".into(),
            },
        )
        .await;
        return;
    };

    let session_token = cookie_session_token;
    let external_tokens = [
        explicit_access_token.as_deref(),
        cookie_share_session_token.as_deref(),
        cookie_password_token.as_deref(),
    ];
    let channel = state.workspace_channel(&workspace_slug).await;
    let mut updates = channel.subscribe();
    let (read_allowed, _) = current_resource_access(
        &state,
        "workspace",
        &workspace_slug,
        &external_tokens,
        session_token.as_deref(),
        None,
    )
    .await;
    if !read_allowed {
        let message = if workspace.password_hash.is_some() {
            WorkspaceWatchServerMessage::PasswordRequired
        } else {
            WorkspaceWatchServerMessage::Error {
                message: "Workspace not found".into(),
            }
        };
        let _ = send_workspace_watch(&mut socket, &message).await;
        return;
    }
    if send_workspace_watch(&mut socket, &WorkspaceWatchServerMessage::Watching)
        .await
        .is_err()
    {
        return;
    }

    let (mut sender, mut receiver) = socket.split();
    let mut access_refresh = tokio::time::interval(Duration::from_secs(10));
    access_refresh.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        tokio::select! {
            incoming = receiver.next() => {
                match incoming {
                    Some(Ok(Message::Text(text))) => {
                        match serde_json::from_str::<WorkspaceWatchClientMessage>(&text) {
                            Ok(WorkspaceWatchClientMessage::Ping { nonce }) => {
                                if send_workspace_watch_split(
                                    &mut sender,
                                    &WorkspaceWatchServerMessage::Pong { nonce },
                                ).await.is_err() {
                                    break;
                                }
                            }
                            Ok(WorkspaceWatchClientMessage::Authenticate { .. }) => {}
                            Err(error) => warn!(%error, %workspace_slug, "invalid workspace watch message"),
                        }
                    }
                    Some(Ok(Message::Close(_))) | None => break,
                    Some(Ok(_)) => {}
                    Some(Err(error)) => {
                        debug!(%error, %workspace_slug, "workspace watch receive error");
                        break;
                    }
                }
            }
            _ = access_refresh.tick() => {
                let (read_allowed, _) = current_resource_access(
                    &state,
                    "workspace",
                    &workspace_slug,
                    &external_tokens,
                    session_token.as_deref(),
                    None,
                ).await;
                if !read_allowed {
                    let message = workspace_watch_access_lost_message(
                        &state,
                        &workspace_slug,
                    ).await;
                    let _ = send_workspace_watch_split(
                        &mut sender,
                        &message,
                    ).await;
                    break;
                }
            }
            update = updates.recv() => {
                match update {
                    Ok(RoomEvent::PasswordRequired { except_client_id }) => {
                        if password_event_excludes_connection(
                            except_client_id.as_deref(),
                            &collaboration_client_id,
                        ) {
                            let _ = send_workspace_watch_split(
                                &mut sender,
                                &WorkspaceWatchServerMessage::PasswordChanged,
                            ).await;
                            break;
                        }
                        let (read_allowed, _) = current_resource_access(
                            &state,
                            "workspace",
                            &workspace_slug,
                            &external_tokens,
                            session_token.as_deref(),
                            None,
                        ).await;
                        if !read_allowed {
                            let _ = send_workspace_watch_split(
                                &mut sender,
                                &WorkspaceWatchServerMessage::PasswordRequired,
                            ).await;
                            break;
                        }
                    }
                    Ok(_) => {}
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {
                        let (read_allowed, _) = current_resource_access(
                            &state,
                            "workspace",
                            &workspace_slug,
                            &external_tokens,
                            session_token.as_deref(),
                            None,
                        ).await;
                        if !read_allowed {
                            let _ = send_workspace_watch_split(
                                &mut sender,
                                &WorkspaceWatchServerMessage::PasswordRequired,
                            ).await;
                            break;
                        }
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                }
            }
        }
    }
}

// Merged from note.rs
pub async fn upgrade(
    ws: WebSocketUpgrade,
    headers: HeaderMap,
    Path((workspace_slug, note_slug)): Path<(String, String)>,
    State(state): State<SharedState>,
) -> Response {
    if !crate::security::websocket_origin_allowed(&headers) {
        warn!(%workspace_slug, %note_slug, "note websocket rejected: invalid origin");
        return (StatusCode::FORBIDDEN, "Invalid WebSocket origin").into_response();
    }
    let account_token = crate::security::session_token(&headers).map(str::to_owned);
    let share_session_token =
        crate::security::share_session_token(&headers, "workspace", &workspace_slug)
            .map(str::to_owned);
    let resource_token =
        crate::security::resource_token(&headers, "workspace", &workspace_slug).map(str::to_owned);
    let client_key = crate::security::client_key(&headers);
    let client_context = RequestClientContext::from_headers(&headers, &client_key);
    let (ws, slot) = match limited_upgrade(ws, &state, &headers) {
        Ok(upgrade) => upgrade,
        Err(response) => return response,
    };
    ws.on_upgrade(move |socket| async move {
        let _slot = slot;
        handle_socket(
            socket,
            state,
            workspace_slug,
            note_slug,
            account_token,
            share_session_token,
            resource_token,
            client_key,
            client_context,
        )
        .await;
    })
}

#[allow(clippy::too_many_arguments)]
async fn handle_socket(
    mut socket: WebSocket,
    state: SharedState,
    workspace_slug: String,
    note_slug: String,
    cookie_session_token: Option<String>,
    cookie_share_session_token: Option<String>,
    cookie_password_token: Option<String>,
    client_key: String,
    client_context: RequestClientContext,
) {
    info!(%workspace_slug, %note_slug, "note websocket connected");
    let Some(workspace) = db::find_workspace(&state.db, &workspace_slug)
        .await
        .ok()
        .flatten()
    else {
        warn!(%workspace_slug, %note_slug, "note websocket rejected: workspace not found");
        let _ = send_error(&mut socket, "Workspace not found").await;
        return;
    };
    let Some(note) = db::find_note(&state.db, workspace.id, &note_slug)
        .await
        .ok()
        .flatten()
    else {
        warn!(%workspace_slug, %note_slug, "note websocket rejected: note not found");
        let _ = send_error(&mut socket, "Note not found").await;
        return;
    };
    let (
        password,
        access_token,
        nickname,
        guest_id,
        color,
        client_diagnostics,
        collaboration_client_id,
        known_revision_id,
    ) = match receive_first(&mut socket).await {
        Some(Ok(Message::Text(text))) => match serde_json::from_str::<ClientMessage>(&text) {
            Ok(ClientMessage::Authenticate {
                password,
                access_token,
                nickname,
                guest_id,
                color,
                diagnostics,
                client_id,
                known_revision_id,
            }) => (
                password,
                access_token,
                clean_nickname(nickname),
                clean_guest_id(guest_id),
                clean_color(color),
                diagnostics,
                clean_collaboration_client_id(client_id)
                    .unwrap_or_else(|| format!("legacy_{}", db::random_suffix(24))),
                known_revision_id.filter(|revision_id| *revision_id >= 0),
            ),
            _ => {
                let _ = send_error(&mut socket, "Wymagane uwierzytelnienie").await;
                return;
            }
        },
        _ => return,
    };
    let session_token = cookie_session_token;
    let explicit_access_token = access_token
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty() && *value != "cookie")
        .map(str::to_owned);
    let external_tokens = [
        explicit_access_token.as_deref(),
        cookie_share_session_token.as_deref(),
        cookie_password_token.as_deref(),
    ];
    let nickname = match auth::authorize_nickname(&state, nickname, session_token.clone()).await {
        Ok(value) => value,
        Err(message) => {
            let _ = send_error(&mut socket, &message).await;
            return;
        }
    };
    let presence_identity = match session_token.as_deref() {
        Some(token) => auth::user_from_token(&state, token)
            .await
            .ok()
            .flatten()
            .map(|user| format!("user:{}", user.id)),
        None => guest_id.as_ref().and_then(|id| {
            nickname
                .as_ref()
                .map(|name| format!("guest:{id}:{}", name.to_lowercase()))
        }),
    };
    let permission = resource_permission_from_tokens(
        &state,
        "workspace",
        &workspace_slug,
        &external_tokens,
        session_token.as_deref(),
    )
    .await;
    let anonymous_token_ok =
        password_access_from_tokens(&state, "workspace", &workspace_slug, &external_tokens).await;
    let mut password_ok = false;
    if let Some(hash) = workspace.password_hash.as_deref()
        && let Some(password) = password.as_deref().filter(|value| !value.trim().is_empty())
        && permission.as_deref() != Some("rw")
        && !anonymous_token_ok
    {
        password_ok = match state
            .verify_resource_password(&client_key, "workspace", &workspace_slug, hash, password)
            .await
        {
            Ok(password_ok) => password_ok,
            Err(seconds) => {
                let message =
                    format!("Too many password attempts. Try again in {seconds} seconds.");
                let _ = send_error(&mut socket, &message).await;
                return;
            }
        };
    }
    // The password counts only as long as it is still the current one.
    let verified_password = workspace.password_hash.as_deref().filter(|_| password_ok);
    if workspace.is_private != 0 && permission.is_none() && !anonymous_token_ok {
        let _ = send_error(&mut socket, "Workspace not found").await;
        return;
    }
    if workspace.password_hash.is_some()
        && !password_ok
        && permission.is_none()
        && !anonymous_token_ok
    {
        warn!(
            workspace_id = workspace.id,
            note_id = note.id,
            "note websocket rejected: invalid workspace password"
        );
        let _ = send_error(&mut socket, "Invalid password").await;
        return;
    }
    let (_, write_allowed) = current_resource_access(
        &state,
        "workspace",
        &workspace_slug,
        &external_tokens,
        session_token.as_deref(),
        verified_password,
    )
    .await;
    info!(workspace_id = workspace.id, note_id = note.id, nickname = ?nickname, "note websocket authenticated");
    let room_key = AppState::note_room_key(&workspace_slug, &note_slug);
    let collaboration_snapshot = match db::note_collaboration_snapshot(&state.db, note.id).await {
        Ok(snapshot) => snapshot,
        Err(error) => {
            warn!(%error, workspace_id = workspace.id, note_id = note.id, "failed to load collaborative document");
            let _ = send_error(&mut socket, "Failed to load the document").await;
            return;
        }
    };
    let collaborative_document = state
        .collaborative_document(
            // A new document may get the address of a moved or deleted one.
            &format!("{room_key}#{}", note.id),
            collaboration_snapshot.content,
            collaboration_snapshot.owner_map,
            collaboration_snapshot.revision_id,
        )
        .await;
    // Subscribe before taking the authentication snapshot. Updates committed after
    // the snapshot are then queued for this connection instead of falling into a gap.
    let channel = state.note_channel(&workspace_slug, &note_slug).await;
    let mut updates = channel.subscribe();
    let persisted_acknowledged_update_id = match db::latest_note_collaboration_update_id(
        &state.db,
        note.id,
        &collaboration_client_id,
    )
    .await
    {
        Ok(update_id) => update_id,
        Err(error) => {
            warn!(%error, workspace_id = workspace.id, note_id = note.id, "failed to load collaborative acknowledgement");
            let _ = send_error(&mut socket, "Failed to load the document").await;
            return;
        }
    };
    let (
        authenticated_content,
        authenticated_owner_map,
        authenticated_revision_id,
        catchup_operations,
        acknowledged_update_ids,
        resync_required,
    ) = {
        let mut document = collaborative_document.lock().await;
        if let Some(update_id) = persisted_acknowledged_update_id {
            document.acknowledge(&collaboration_client_id, update_id);
        }
        let (catchup_operations, resync_required) = match known_revision_id {
            Some(revision_id) => match document.operations_after(revision_id) {
                Some(operations) => (operations, false),
                None => (Vec::new(), revision_id != document.revision_id),
            },
            None => (Vec::new(), false),
        };
        (
            document.content.clone(),
            document.owner_map.clone(),
            document.revision_id,
            catchup_operations,
            document.acknowledged_updates(&collaboration_client_id),
            resync_required,
        )
    };
    if send(
        &mut socket,
        &ServerMessage::Authenticated {
            workspace_title: workspace.title.clone(),
            note_title: note.title.clone(),
            content: authenticated_content,
            owner_map: authenticated_owner_map,
            revision_id: authenticated_revision_id,
            catchup_operations,
            acknowledged_update_ids,
            resync_required,
            access_level: if write_allowed {
                "full".into()
            } else {
                "read_only".into()
            },
        },
    )
    .await
    .is_err()
    {
        return;
    }
    let display_name = nickname.clone().unwrap_or_else(|| "Guest".into());
    let (connection_id, users) = state
        .join_room(&room_key, display_name.clone(), color, presence_identity)
        .await;
    let _ = channel.send(RoomEvent::Presence(users));
    let mut last_chat = Instant::now() - Duration::from_secs(1);
    let mut access_refresh = tokio::time::interval(Duration::from_secs(10));
    access_refresh.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    access_refresh.tick().await;
    let (mut sender, mut receiver) = socket.split();
    let mut last_broadcast_access_check = Instant::now() - Duration::from_secs(2);
    if send_split(
        &mut sender,
        &ServerMessage::Diagnostics {
            diagnostics: connection_diagnostics(&client_context, client_diagnostics),
        },
    )
    .await
    .is_err()
    {
        let users = state.leave_room(&room_key, connection_id).await;
        let _ = channel.send(RoomEvent::Presence(users));
        return;
    }
    loop {
        tokio::select! {
            incoming=receiver.next()=>match incoming {
                Some(Ok(Message::Text(text)))=>match serde_json::from_str::<ClientMessage>(&text) {
                    Ok(ClientMessage::Update{base_revision_id,update_id,operation,owner_replacements})=>{
                        let (read_allowed, current_write_allowed) = current_resource_access(
                            &state,
                            "workspace",
                            &workspace_slug,
                            &external_tokens,
                            session_token.as_deref(),
                            verified_password,
                        ).await;
                        if !read_allowed { let _=send_split(&mut sender,&ServerMessage::Error{message:"Access expired or revoked".into()}).await; break; }
                        if !current_write_allowed { let _=send_split(&mut sender,&ServerMessage::Error{message:"Read-only access".into()}).await; continue; }
                        if update_id == 0
                            || update_id > i64::MAX as u64
                            || !valid_owner_replacements(&owner_replacements)
                        {
                            let _=send_split(&mut sender,&ServerMessage::Error{message:"Invalid collaborative update".into()}).await;
                            continue;
                        }
                        let mut document = collaborative_document.lock().await;
                        if document.has_applied_update(&collaboration_client_id, update_id) {
                            let snapshot = (
                                document.content.clone(),
                                document.revision_id,
                                document.owner_map.clone(),
                                document.acknowledged_updates(&collaboration_client_id),
                            );
                            drop(document);
                            let _ = send_split(&mut sender, &ServerMessage::Resync {
                                content: snapshot.0,
                                revision_id: snapshot.1,
                                owner_map: snapshot.2,
                                acknowledged_update_ids: snapshot.3,
                            }).await;
                            continue;
                        }
                        let transformed = match document.transform_from(
                            base_revision_id,
                            &operation,
                            &collaboration_client_id,
                            update_id,
                        ) {
                            Ok(operation) => operation,
                            Err(collab::OperationError::RevisionUnavailable) => {
                                let snapshot = (
                                    document.content.clone(),
                                    document.revision_id,
                                    document.owner_map.clone(),
                                    document.acknowledged_updates(&collaboration_client_id),
                                );
                                drop(document);
                                let _=send_split(&mut sender,&ServerMessage::Resync{
                                    content:snapshot.0,
                                    revision_id:snapshot.1,
                                    owner_map:snapshot.2,
                                    acknowledged_update_ids:snapshot.3,
                                }).await;
                                continue;
                            }
                            Err(error) => {
                                drop(document);
                                warn!(%error, workspace_id = workspace.id, note_id = note.id, "invalid collaborative operation");
                                let _=send_split(&mut sender,&ServerMessage::Error{message:"Invalid collaborative update".into()}).await;
                                continue;
                            }
                        };
                        let applied_base_revision_id = document.revision_id;
                        let (content,owner_map)=match collab::apply_operation_to_document(
                            &document.content,
                            &document.owner_map,
                            &transformed,
                            &owner_replacements,
                        ) {
                            Ok(document) => document,
                            Err(error) => {
                                drop(document);
                                warn!(%error, workspace_id = workspace.id, note_id = note.id, "failed to apply collaborative operation");
                                let _=send_split(&mut sender,&ServerMessage::Error{message:"Invalid collaborative update".into()}).await;
                                continue;
                            }
                        };
                        if content.len()>2_000_000 {
                            drop(document);
                            let _=send_split(&mut sender,&ServerMessage::Error{message:"The document is too large".into()}).await;
                            continue;
                        }
                        match db::save_collaborative_revision(
                            &state.db,
                            note.id,
                            workspace.id,
                            &content,
                            nickname.as_deref(),
                            &owner_map,
                            &collaboration_client_id,
                            update_id as i64,
                        ).await {
                            Ok((revision_id,updated_at))=>{
                                document.content=content.clone();
                                document.owner_map=owner_map.clone();
                                document.revision_id=revision_id;
                                document.record(AppliedOperation{
                                    base_revision_id:applied_base_revision_id,
                                    revision_id,
                                    client_id:collaboration_client_id.clone(),
                                    update_id,
                                    operation:transformed.clone(),
                                    owner_replacements:owner_replacements.clone(),
                                });
                                let _=channel.send(RoomEvent::Document(NoteUpdate{
                                    base_revision_id:applied_base_revision_id,
                                    revision_id,
                                    updated_at,
                                    author:nickname.clone(),
                                    client_id:collaboration_client_id.clone(),
                                    update_id,
                                    operation:transformed,
                                    owner_replacements,
                                }));
                                drop(document);
                                if let Err(error) = db::merge_recent_revision(
                                    &state.db,
                                    db::RevisionTable::Note,
                                    note.id,
                                    revision_id,
                                    &collaboration_client_id,
                                    state.settings.history_merge_seconds,
                                ).await {
                                    warn!(%error, document_id = note.id, "failed to merge document history");
                                }
                            }
                            Err(sqlx::Error::RowNotFound)=>{
                                drop(document);
                                let _=send_split(&mut sender,&ServerMessage::Error{message:DOCUMENT_GONE.into()}).await;
                                break;
                            }
                            Err(error)=>{
                                drop(document);
                                warn!(%error, workspace_id = workspace.id, note_id = note.id, "failed to save revision");
                                let _=send_split(&mut sender,&ServerMessage::Error{message:"Failed to save the document".into()}).await;
                            }
                        }
                    }
                    Ok(ClientMessage::Ping{nonce})=>{ let _=send_split(&mut sender,&ServerMessage::Pong{nonce}).await; },
                    Ok(ClientMessage::Chat{text})=>{
                        let text=clean_chat(text);
                        if !text.is_empty() && last_chat.elapsed() >= Duration::from_millis(500) { last_chat=Instant::now(); let _=channel.send(RoomEvent::Chat{sender:display_name.clone(),text}); }
                    }
                    Ok(ClientMessage::SetColor{color})=>{ let users=state.update_room_color(&room_key,connection_id,clean_color(color)).await; let _=channel.send(RoomEvent::Presence(users)); },
                    Ok(ClientMessage::Authenticate{..})=>{}, Err(error)=>warn!(%error,"invalid websocket message"),
                },
                Some(Ok(Message::Close(_)))|None=>break, Some(Ok(_))=>{}, Some(Err(error))=>{debug!(%error,"websocket receive error");break;}
            },
            _=access_refresh.tick()=>{
                let (read_allowed, _) = current_resource_access(
                    &state,
                    "workspace",
                    &workspace_slug,
                    &external_tokens,
                    session_token.as_deref(),
                    verified_password,
                ).await;
                if !read_allowed {
                    let _=send_split(&mut sender,&ServerMessage::Error{message:"Access expired or revoked".into()}).await;
                    break;
                }
                if !db::note_is_at(&state.db, note.id, workspace.id).await.unwrap_or(true) {
                    let _=send_split(&mut sender,&ServerMessage::Error{message:DOCUMENT_GONE.into()}).await;
                    break;
                }
            },
            update=updates.recv()=>{
                if let Ok(RoomEvent::PasswordRequired { except_client_id }) = &update {
                    if password_event_excludes_connection(
                        except_client_id.as_deref(),
                        &collaboration_client_id,
                    ) {
                        let _=send_split(&mut sender,&ServerMessage::PasswordChanged).await;
                        break;
                    }
                    let (read_allowed, _) = current_resource_access(
                        &state,
                        "workspace",
                        &workspace_slug,
                        &external_tokens,
                        session_token.as_deref(),
                        None,
                    ).await;
                    if !read_allowed {
                        let _=send_split(&mut sender,&ServerMessage::PasswordRequired).await;
                        break;
                    }
                    continue;
                }
                // Broadcasts can arrive hundreds of times a second per connection.
                // Keep access checks off the per-message hot path; the separate
                // access_refresh ticker also enforces revocation while idle.
                if last_broadcast_access_check.elapsed() >= Duration::from_secs(1) {
                    let (read_allowed, _) = current_resource_access(
                        &state,
                        "workspace",
                        &workspace_slug,
                        &external_tokens,
                        session_token.as_deref(),
                        verified_password,
                    ).await;
                    if !read_allowed {
                        let _=send_split(&mut sender,&ServerMessage::Error{message:"Access expired or revoked".into()}).await;
                        break;
                    }
                    last_broadcast_access_check = Instant::now();
                }
                match update {
                    Ok(RoomEvent::Document(update))=>if send_split(&mut sender,&ServerMessage::Document{base_revision_id:update.base_revision_id,revision_id:update.revision_id,updated_at:update.updated_at,author:update.author,client_id:update.client_id,update_id:update.update_id,operation:update.operation,owner_replacements:update.owner_replacements}).await.is_err(){break;},
                    Ok(RoomEvent::Presence(users))=>if send_split(&mut sender,&ServerMessage::Presence{users}).await.is_err(){break;},
                    Ok(RoomEvent::Chat{sender:chat_sender,text})=>if send_split(&mut sender,&ServerMessage::Chat{sender:chat_sender,text}).await.is_err(){break;},
                    Ok(RoomEvent::Closed)=>{
                        let _=send_split(&mut sender,&ServerMessage::Error{message:DOCUMENT_GONE.into()}).await;
                        break;
                    },
                    Ok(RoomEvent::PasswordRequired { .. })=>{},
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(_))=>{
                        let document=collaborative_document.lock().await;
                        let snapshot=(document.content.clone(),document.revision_id,document.owner_map.clone(),document.acknowledged_updates(&collaboration_client_id));
                        drop(document);
                        if send_split(&mut sender,&ServerMessage::Resync{content:snapshot.0,revision_id:snapshot.1,owner_map:snapshot.2,acknowledged_update_ids:snapshot.3}).await.is_err(){break;}
                    },
                    Err(tokio::sync::broadcast::error::RecvError::Closed)=>break,
                }
            }
        }
    }
    let users = state.leave_room(&room_key, connection_id).await;
    let _ = channel.send(RoomEvent::Presence(users));
    info!(
        workspace_id = workspace.id,
        note_id = note.id,
        "note websocket disconnected"
    );
}
pub(crate) fn clean_collaboration_client_id(value: Option<String>) -> Option<String> {
    value
        .map(|value| value.trim().chars().take(64).collect::<String>())
        .filter(|value| {
            value.len() >= 8
                && value.chars().all(|character| {
                    character.is_ascii_alphanumeric() || matches!(character, '-' | '_')
                })
        })
}

fn valid_owner_replacements(replacements: &[OwnerReplacement]) -> bool {
    if replacements.len() > 64 {
        return false;
    }
    let mut owners = HashSet::with_capacity(replacements.len());
    replacements.iter().all(|replacement| {
        !replacement.owner.is_empty()
            && replacement.owner.chars().count() <= 80
            && !replacement.replacement.is_empty()
            && replacement.replacement.chars().count() <= 120
            && !replacement.owner.chars().any(char::is_control)
            && !replacement
                .replacement
                .chars()
                .any(|character| character.is_control() && character != '\u{001f}')
            && owners.insert(replacement.owner.as_str())
    })
}

fn clean_nickname(value: Option<String>) -> Option<String> {
    value
        .map(|v| v.trim().chars().take(40).collect::<String>())
        .filter(|v| !v.is_empty())
}
fn clean_guest_id(value: Option<String>) -> Option<String> {
    value
        .map(|v| v.trim().chars().take(64).collect::<String>())
        .filter(|v| {
            v.len() >= 16
                && v.chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        })
}
fn clean_color(value: Option<String>) -> Option<String> {
    value.map(|v| v.trim().to_ascii_lowercase()).filter(|v| {
        v.len() == 7 && v.starts_with('#') && v[1..].chars().all(|c| c.is_ascii_hexdigit())
    })
}
fn clean_chat(value: String) -> String {
    value
        .chars()
        .map(|c| {
            if matches!(c, '\r' | '\n' | '\0') {
                ' '
            } else {
                c
            }
        })
        .collect::<String>()
        .trim()
        .chars()
        .take(1000)
        .collect()
}
async fn send_error(socket: &mut WebSocket, message: &str) -> Result<(), axum::Error> {
    send(
        socket,
        &ServerMessage::Error {
            message: message.into(),
        },
    )
    .await
}
async fn send(socket: &mut WebSocket, message: &ServerMessage) -> Result<(), axum::Error> {
    socket
        .send(Message::Text(
            serde_json::to_string(message).unwrap().into(),
        ))
        .await
}
async fn send_split(
    sender: &mut futures_util::stream::SplitSink<WebSocket, Message>,
    message: &ServerMessage,
) -> Result<(), axum::Error> {
    sender
        .send(Message::Text(
            serde_json::to_string(message).unwrap().into(),
        ))
        .await
}

async fn send_workspace_watch(
    socket: &mut WebSocket,
    message: &WorkspaceWatchServerMessage,
) -> Result<(), axum::Error> {
    socket
        .send(Message::Text(
            serde_json::to_string(message).unwrap().into(),
        ))
        .await
}

async fn send_workspace_watch_split(
    sender: &mut futures_util::stream::SplitSink<WebSocket, Message>,
    message: &WorkspaceWatchServerMessage,
) -> Result<(), axum::Error> {
    sender
        .send(Message::Text(
            serde_json::to_string(message).unwrap().into(),
        ))
        .await
}

// Merged from pad.rs

#[cfg(test)]
#[path = "../tests/websocket.rs"]
mod tests;
