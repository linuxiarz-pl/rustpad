use crate::{
    auth, db,
    state::{AppState, NoteUpdate, PresenceUser, RoomEvent, SharedState},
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
use std::time::{Duration, Instant};
use tracing::{debug, info, warn};

mod pad;

pub use pad::upgrade_pad;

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
    },
    Update {
        content: String,
        owner_map: Option<String>,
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
        access_level: String,
    },
    Document {
        content: String,
        revision_id: i64,
        updated_at: String,
        author: Option<String>,
        owner_map: String,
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
    Error {
        message: String,
    },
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

async fn current_resource_access(
    state: &SharedState,
    kind: &str,
    slug: &str,
    access_tokens: &[Option<&str>],
    session_token: Option<&str>,
    password_ok: bool,
    public_unprotected: bool,
) -> (bool, bool) {
    let permission =
        resource_permission_from_tokens(state, kind, slug, access_tokens, session_token).await;
    let password_token_ok = password_access_from_tokens(state, kind, slug, access_tokens).await;
    let write_allowed = public_unprotected
        || password_ok
        || password_token_ok
        || permission.as_deref() == Some("rw");
    let read_allowed = write_allowed || permission.as_deref() == Some("ro");
    (read_allowed, write_allowed)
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
    ws.on_upgrade(move |socket| {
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
    })
}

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
    let (password, access_token, nickname, guest_id, color, client_diagnostics) =
        match socket.recv().await {
            Some(Ok(Message::Text(text))) => match serde_json::from_str::<ClientMessage>(&text) {
                Ok(ClientMessage::Authenticate {
                    password,
                    access_token,
                    nickname,
                    guest_id,
                    color,
                    diagnostics,
                }) => (
                    password,
                    access_token,
                    clean_nickname(nickname),
                    clean_guest_id(guest_id),
                    clean_color(color),
                    diagnostics,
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
    let anonymous_token_ok = password_access_from_tokens(
        &state,
        "workspace",
        &workspace_slug,
        &external_tokens,
    )
    .await;
    let password_limit_key = format!("resource-password:{client_key}:workspace:{workspace_slug}");
    let password_attempted = password
        .as_deref()
        .map(str::trim)
        .is_some_and(|value| !value.is_empty());
    if workspace.password_hash.is_some()
        && permission.as_deref() != Some("rw")
        && !anonymous_token_ok
        && password_attempted
    {
        let window = std::time::Duration::from_secs(15 * 60);
        if let Err(seconds) = state
            .check_rate_limit(format!("resource-password-client:{client_key}"), 50, window)
            .await
        {
            let _ = send_error(
                &mut socket,
                &format!("Too many password attempts. Try again in {seconds} seconds."),
            )
            .await;
            return;
        }
        if let Err(seconds) = state
            .check_rate_limit(password_limit_key.clone(), 10, window)
            .await
        {
            let _ = send_error(
                &mut socket,
                &format!("Too many password attempts. Try again in {seconds} seconds."),
            )
            .await;
            return;
        }
    }
    let password_ok = db::verify_workspace_password(&workspace, password.as_deref());
    if password_ok {
        state.clear_rate_limit(&password_limit_key).await;
    }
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
    let public_unprotected = workspace.is_private == 0 && workspace.password_hash.is_none();
    let (_, write_allowed) = current_resource_access(
        &state,
        "workspace",
        &workspace_slug,
        &external_tokens,
        session_token.as_deref(),
        password_ok,
        public_unprotected,
    )
    .await;
    info!(workspace_id = workspace.id, note_id = note.id, nickname = ?nickname, "note websocket authenticated");
    if send(
        &mut socket,
        &ServerMessage::Authenticated {
            workspace_title: workspace.title.clone(),
            note_title: note.title.clone(),
            content: note.content.clone(),
            owner_map: note.owner_map.clone(),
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
    let room_key = AppState::note_room_key(&workspace_slug, &note_slug);
    let channel = state.note_channel(&workspace_slug, &note_slug).await;
    let mut updates = channel.subscribe();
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
                    Ok(ClientMessage::Update{content,owner_map})=>{
                        let (read_allowed, current_write_allowed) = current_resource_access(
                            &state,
                            "workspace",
                            &workspace_slug,
                            &external_tokens,
                            session_token.as_deref(),
                            password_ok,
                            public_unprotected,
                        ).await;
                        if !read_allowed { let _=send_split(&mut sender,&ServerMessage::Error{message:"Access expired or revoked".into()}).await; break; }
                        if !current_write_allowed { let _=send_split(&mut sender,&ServerMessage::Error{message:"Read-only access".into()}).await; continue; }
                        if content.len()>2_000_000 { let _=send_split(&mut sender,&ServerMessage::Error{message:"The document is too large".into()}).await; continue; }
                        let owner_map=owner_map.unwrap_or_else(||"[]".into());
                        match db::save_revision(&state.db,note.id,workspace.id,&content,nickname.as_deref(),&owner_map).await {
                            Ok((revision_id,updated_at))=>{let _=channel.send(RoomEvent::Document(NoteUpdate{content,revision_id,updated_at,author:nickname.clone(),owner_map}));}
                            Err(error)=>warn!(%error, workspace_id = workspace.id, note_id = note.id, "failed to save revision"),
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
                    password_ok,
                    public_unprotected,
                ).await;
                if !read_allowed {
                    let _=send_split(&mut sender,&ServerMessage::Error{message:"Access expired or revoked".into()}).await;
                    break;
                }
            },
            update=updates.recv()=>{
                let (read_allowed, _) = current_resource_access(
                    &state,
                    "workspace",
                    &workspace_slug,
                    &external_tokens,
                    session_token.as_deref(),
                    password_ok,
                    public_unprotected,
                ).await;
                if !read_allowed {
                    let _=send_split(&mut sender,&ServerMessage::Error{message:"Access expired or revoked".into()}).await;
                    break;
                }
                match update {
                    Ok(RoomEvent::Document(update))=>if send_split(&mut sender,&ServerMessage::Document{content:update.content,revision_id:update.revision_id,updated_at:update.updated_at,author:update.author,owner_map:update.owner_map}).await.is_err(){break;},
                    Ok(RoomEvent::Presence(users))=>if send_split(&mut sender,&ServerMessage::Presence{users}).await.is_err(){break;},
                    Ok(RoomEvent::Chat{sender:chat_sender,text})=>if send_split(&mut sender,&ServerMessage::Chat{sender:chat_sender,text}).await.is_err(){break;},
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(_))=>if let Ok(Some(current))=db::find_note(&state.db,workspace.id,&note_slug).await { if send_split(&mut sender,&ServerMessage::Document{content:current.content,revision_id:0,updated_at:current.updated_at,author:None,owner_map:current.owner_map}).await.is_err(){break;} },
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

// Merged from pad.rs
