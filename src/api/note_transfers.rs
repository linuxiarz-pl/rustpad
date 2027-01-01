/*
 * Copyright (C) 2026 Mateusz Gruszczyński @linuxiarz.pl
 * Source-Available Code / Dual-Licensed.
 *
 * Free for non-commercial and evaluation use under terms of BSL/GPLv3.
 * Commercial or production use requires a valid paid license.
 * See LICENSE file in repository root for details.
 */

//! Handing a workspace note over to another account.
//!
//! The sender picks a registered user. The recipient is notified by e-mail (when SMTP is
//! configured) and always sees the note in "My notes", where they accept it into their
//! private single notes or into a workspace they can write to, or decline it. Only after
//! acceptance does the note leave the sender's workspace.

use super::*;

#[derive(Debug, Deserialize)]
pub struct NoteTransferRequest {
    recipient: String,
    #[serde(default)]
    password: Option<String>,
    #[serde(default)]
    access_token: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct MoveNoteRequest {
    workspace_slug: String,
    #[serde(default)]
    password: Option<String>,
    #[serde(default)]
    access_token: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct AcceptNoteTransferRequest {
    destination: String,
    #[serde(default)]
    workspace_slug: Option<String>,
}

/// A note on its way to a new place.
struct Departure<'a> {
    note: &'a db::Note,
    source: &'a db::Workspace,
    user: &'a crate::auth::User,
    transfer_id: Option<i64>,
    /// The note gets a different audience, so old links must stop working.
    new_audience: bool,
    keep_archived: bool,
}

enum Arrival {
    Workspace(db::Workspace),
    Pad,
}

#[derive(Debug, Serialize)]
pub struct NoteTransferList {
    transfers: Vec<db::IncomingNoteTransfer>,
    destinations: Vec<db::TransferDestination>,
}

async fn require_account(
    state: &SharedState,
    headers: &HeaderMap,
    message: &str,
) -> Result<crate::auth::User, ApiError> {
    session_user(state, headers)
        .await?
        .ok_or_else(|| ApiError::forbidden(message))
}

/// Same rules as deleting the note: write access, and the owner for protected notes.
async fn authorize_note_hand_over(
    state: &SharedState,
    headers: &HeaderMap,
    workspace_slug: &str,
    note_slug: &str,
    password: Option<&str>,
    access_token: Option<&str>,
) -> Result<(crate::auth::User, db::Workspace, db::Note), ApiError> {
    let user = require_account(
        state,
        headers,
        "Sign in to hand a note over to another user.",
    )
    .await?;
    let token = resource_request_token(headers, "workspace", workspace_slug, access_token);
    let (workspace, note) = authorized_note(
        state,
        workspace_slug,
        note_slug,
        password,
        token,
        bearer_token(headers),
        headers,
    )
    .await?;
    let level = if verify_resource_password(
        state,
        headers,
        "workspace",
        &workspace.slug,
        workspace.password_hash.as_deref(),
        password,
    )
    .await?
        || (workspace.is_private == 0 && workspace.password_hash.is_none())
    {
        AccessLevel::Write
    } else {
        request_access_level(
            state,
            headers,
            "workspace",
            workspace_slug,
            token,
            bearer_token(headers),
        )
        .await?
    };
    require_write(level)?;
    if note.protected && !requester_owns_note(state, headers, &workspace, &note).await? {
        return Err(ApiError::forbidden(
            "This note is protected. Only its owner can hand it over.",
        ));
    }
    Ok((user, workspace, note))
}

/// Rights that do not belong to the sender's account, recorded so they can be
/// checked again on acceptance: the workspace password (valid until it changes),
/// a share link for editing (until it expires or is revoked) and authorship proven
/// by this browser's guest identifier.
async fn access_basis(
    state: &SharedState,
    headers: &HeaderMap,
    workspace: &db::Workspace,
    note: &db::Note,
    password: Option<&str>,
    access_token: Option<&str>,
) -> Result<Option<String>, ApiError> {
    let mut basis = Vec::new();
    if let Some(hash) = workspace.password_hash.as_deref() {
        let mut knows_password = verify_resource_password(
            state,
            headers,
            "workspace",
            &workspace.slug,
            Some(hash),
            password,
        )
        .await?;
        for token in [
            access_token,
            crate::security::resource_token(headers, "workspace", &workspace.slug),
        ] {
            knows_password = knows_password
                || verify_password_access_token(state, "workspace", &workspace.slug, token).await?;
        }
        if knows_password {
            basis.push(basis_entry("password", hash));
        }
    }
    for token in [
        access_token,
        crate::security::share_session_token(headers, "workspace", &workspace.slug),
        authorization_token(headers),
    ] {
        let id = crate::auth::share_link_id(state, "workspace", &workspace.slug, token)
            .await
            .map_err(|error| ApiError::forbidden(&error.message))?;
        if let Some(id) = id
            && share_link_allows_writing(state, workspace, &id).await?
        {
            basis.push(format!("{SHARE_LINK_BASIS}{id}"));
            break;
        }
    }
    for (kind, guest_id) in [
        ("note", note.created_by_guest_id.as_deref()),
        ("workspace", workspace.created_by_guest_id.as_deref()),
    ] {
        if let Some(guest_id) = guest_id
            && guest_owner_is_requester(headers, Some(guest_id))
        {
            basis.push(basis_entry(kind, guest_id));
        }
    }
    Ok((!basis.is_empty()).then(|| basis.join(";")))
}

const SHARE_LINK_BASIS: &str = "share:";

async fn share_link_allows_writing(
    state: &SharedState,
    workspace: &db::Workspace,
    link_id: &str,
) -> Result<bool, ApiError> {
    let permission =
        crate::auth::stored_share_link_permission(state, "workspace", &workspace.slug, link_id)
            .await
            .map_err(|error| ApiError::forbidden(&error.message))?;
    Ok(permission.as_deref() == Some("rw"))
}

fn basis_entry(kind: &str, value: &str) -> String {
    format!("{kind}:{}", hex::encode(&Sha256::digest(value)[..16]))
}

/// The sender's present rights to hand the note over, or None when there are none.
/// Uses only stored data, because the sender is not there when the note is accepted.
async fn hand_over_rights(
    state: &SharedState,
    sender_id: i64,
    basis: Option<&str>,
    workspace: &db::Workspace,
    note: &db::Note,
) -> Result<Option<db::AccountWorkspaceRights>, ApiError> {
    let Some(mut rights) = db::account_workspace_rights(&state.db, sender_id, workspace).await?
    else {
        return Ok(None);
    };
    let proven = |kind: &str, value: Option<&str>| {
        value.is_some_and(|value| {
            let expected = basis_entry(kind, value);
            basis.is_some_and(|basis| basis.split(';').any(|entry| entry == expected))
        })
    };
    rights.write |= workspace.is_private == 0
        && (workspace.password_hash.is_none()
            || proven("password", workspace.password_hash.as_deref()));
    let share_link = basis
        .and_then(|basis| {
            basis
                .split(';')
                .find_map(|entry| entry.strip_prefix(SHARE_LINK_BASIS))
        })
        .filter(|_| !rights.write);
    if let Some(link_id) = share_link {
        rights.write = share_link_allows_writing(state, workspace, link_id).await?;
    }
    rights.owner |= proven("workspace", workspace.created_by_guest_id.as_deref());
    let owns_note = rights.owner
        || note.created_by_user_id == Some(sender_id)
        || proven("note", note.created_by_guest_id.as_deref());
    Ok((rights.write && (!note.protected || owns_note)).then_some(rights))
}

pub async fn transfer_note(
    State(state): State<SharedState>,
    headers: HeaderMap,
    Path((workspace_slug, note_slug)): Path<(String, String)>,
    Json(payload): Json<NoteTransferRequest>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let (sender, workspace, note) = authorize_note_hand_over(
        &state,
        &headers,
        &workspace_slug,
        &note_slug,
        payload.password.as_deref(),
        payload.access_token.as_deref(),
    )
    .await?;
    let identifier = payload.recipient.trim();
    if identifier.is_empty() || identifier.chars().count() > 254 {
        return Err(ApiError::bad_request(
            "Enter the e-mail address or user name of the recipient.",
        ));
    }
    let basis = access_basis(
        &state,
        &headers,
        &workspace,
        &note,
        payload.password.as_deref(),
        payload.access_token.as_deref(),
    )
    .await?;
    if hand_over_rights(&state, sender.id, basis.as_deref(), &workspace, &note)
        .await?
        .is_none()
    {
        return Err(ApiError::forbidden(
            "You do not have permission to hand this note over.",
        ));
    }
    // Counted before the lookup, which also answers whether an account exists.
    crate::auth::limit_mail(&state, sender.id, 1)
        .await
        .map_err(|error| ApiError::rate_limited(&error.message))?;
    let recipient = crate::auth::find_note_transfer_recipient(&state, identifier)
        .await
        .map_err(|error| ApiError::internal(&error.message))?
        .filter(|user| user.confirmed_at.is_some())
        .ok_or_else(|| ApiError::bad_request("No active registered account for this recipient."))?;
    if recipient.id == sender.id {
        return Err(ApiError::bad_request(
            "You cannot hand a note over to yourself.",
        ));
    }
    db::upsert_note_transfer(
        &state.db,
        note.id,
        sender.id,
        recipient.id,
        basis.as_deref(),
    )
    .await?;

    let mut email_sent = false;
    if let Some(smtp) = state.smtp.as_ref()
        && crate::auth::limit_mail_recipient(&state, &recipient.email)
            .await
            .is_ok()
    {
        match crate::auth::send_note_transfer_notification(
            smtp,
            &sender,
            &recipient,
            &note.title,
            &workspace.title,
        )
        .await
        {
            Ok(()) => email_sent = true,
            // The transfer stays visible in the recipient's "My notes" either way.
            Err(error) => tracing::warn!(
                error = %error.message,
                note_id = note.id,
                "note transfer e-mail could not be sent"
            ),
        }
    }
    Ok(Json(serde_json::json!({
        "ok": true,
        "recipient": recipient.nickname,
        "email_sent": email_sent,
    })))
}

/// Moves a note into another workspace the requester can write to.
pub async fn move_note(
    State(state): State<SharedState>,
    headers: HeaderMap,
    Path((workspace_slug, note_slug)): Path<(String, String)>,
    Json(payload): Json<MoveNoteRequest>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let (user, workspace, note) = authorize_note_hand_over(
        &state,
        &headers,
        &workspace_slug,
        &note_slug,
        payload.password.as_deref(),
        payload.access_token.as_deref(),
    )
    .await?;
    let target_slug = payload.workspace_slug.trim();
    if target_slug.is_empty() {
        return Err(ApiError::bad_request("Choose a workspace."));
    }
    let target = writable_workspace(&state, &user, target_slug, workspace.id).await?;
    let rights = async |workspace: &db::Workspace| -> Result<_, ApiError> {
        Ok(db::account_workspace_rights(&state.db, user.id, workspace)
            .await?
            .unwrap_or_default())
    };
    let owns_source = rights(&workspace).await?.owner;
    let owns_target = rights(&target).await?.owner;
    let url = relocate(
        &state,
        Departure {
            note: &note,
            source: &workspace,
            user: &user,
            transfer_id: None,
            new_audience: !(owns_source && owns_target),
            keep_archived: workspace.archive_deleted_notes != 0
                && !owns_source
                && !workspace_creator_is_requester(&headers, &workspace),
        },
        Arrival::Workspace(target),
    )
    .await?
    .ok_or_else(ApiError::not_found_note)?;
    Ok(Json(serde_json::json!({"ok": true, "url": url})))
}

async fn writable_workspace(
    state: &SharedState,
    user: &crate::auth::User,
    slug: &str,
    source_workspace_id: i64,
) -> Result<db::Workspace, ApiError> {
    let writable = db::list_transfer_destinations(&state.db, user.id)
        .await?
        .into_iter()
        .any(|destination| destination.slug == slug);
    if !writable {
        return Err(ApiError::forbidden(
            "You can move notes only into your own workspaces or workspaces shared with you for editing.",
        ));
    }
    let target = db::find_workspace(&state.db, slug)
        .await?
        .ok_or_else(ApiError::not_found_workspace)?;
    if target.id == source_workspace_id {
        return Err(ApiError::bad_request(
            "The note is already in this workspace. Choose another destination.",
        ));
    }
    Ok(target)
}

/// Workspaces the signed-in user can move notes into.
pub async fn note_move_destinations(
    State(state): State<SharedState>,
    headers: HeaderMap,
) -> Result<Json<Vec<db::TransferDestination>>, ApiError> {
    let user = require_account(&state, &headers, "Log in first.").await?;
    Ok(Json(
        db::list_transfer_destinations(&state.db, user.id).await?,
    ))
}

pub async fn cancel_note_transfer(
    State(state): State<SharedState>,
    headers: HeaderMap,
    Path((workspace_slug, note_slug)): Path<(String, String)>,
    Json(payload): Json<PasswordRequest>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let (_user, _workspace, note) = authorize_note_hand_over(
        &state,
        &headers,
        &workspace_slug,
        &note_slug,
        payload.password.as_deref(),
        payload.access_token.as_deref(),
    )
    .await?;
    let cancelled = db::delete_note_transfer_for_note(&state.db, note.id).await?;
    Ok(Json(
        serde_json::json!({"ok": true, "cancelled": cancelled}),
    ))
}

pub async fn list_note_transfers(
    State(state): State<SharedState>,
    headers: HeaderMap,
) -> Result<Json<NoteTransferList>, ApiError> {
    let user = require_account(&state, &headers, "Log in first.").await?;
    Ok(Json(NoteTransferList {
        transfers: db::list_incoming_note_transfers(
            &state.db,
            user.id,
            state.settings.note_transfer_ttl_days,
        )
        .await?,
        destinations: db::list_transfer_destinations(&state.db, user.id).await?,
    }))
}

pub async fn decline_note_transfer(
    State(state): State<SharedState>,
    headers: HeaderMap,
    Path(transfer_id): Path<i64>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let user = require_account(&state, &headers, "Log in first.").await?;
    if !db::delete_incoming_note_transfer(&state.db, transfer_id, user.id).await? {
        return Err(transfer_not_found());
    }
    Ok(Json(serde_json::json!({"ok": true})))
}

fn transfer_not_found() -> ApiError {
    ApiError::not_found("This note is no longer waiting for you.")
}

pub async fn accept_note_transfer(
    State(state): State<SharedState>,
    headers: HeaderMap,
    Path(transfer_id): Path<i64>,
    Json(payload): Json<AcceptNoteTransferRequest>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let user = require_account(&state, &headers, "Log in first.").await?;
    let record = db::find_incoming_note_transfer(
        &state.db,
        transfer_id,
        user.id,
        state.settings.note_transfer_ttl_days,
    )
    .await?
    .ok_or_else(transfer_not_found)?;
    let note = db::find_note(&state.db, record.workspace_id, &record.note_slug)
        .await?
        .ok_or_else(transfer_not_found)?;
    let source = db::find_workspace(&state.db, &record.workspace_slug)
        .await?
        .ok_or_else(transfer_not_found)?;
    let rights = hand_over_rights(
        &state,
        record.sender_id,
        record.access_basis.as_deref(),
        &source,
        &note,
    )
    .await?
    .ok_or_else(|| {
        ApiError::forbidden(
            "The sender can no longer hand this note over. Ask them or the workspace owner to send it again.",
        )
    })?;
    let arrival = match payload.destination.trim() {
        "workspace" => {
            let target_slug = payload
                .workspace_slug
                .as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .ok_or_else(|| ApiError::bad_request("Choose a workspace."))?;
            Arrival::Workspace(
                writable_workspace(&state, &user, target_slug, record.workspace_id).await?,
            )
        }
        "pad" => Arrival::Pad,
        _ => return Err(ApiError::bad_request("Unknown destination.")),
    };
    let url = relocate(
        &state,
        Departure {
            note: &note,
            source: &source,
            user: &user,
            transfer_id: Some(record.id),
            new_audience: true,
            keep_archived: source.archive_deleted_notes != 0 && !rights.owner,
        },
        arrival,
    )
    .await?
    .ok_or_else(transfer_not_found)?;
    Ok(Json(serde_json::json!({"ok": true, "url": url})))
}

/// Moves the note and returns its new address, or None when it is no longer
/// available. Files are copied first and the originals deleted last, so a failure
/// at any point leaves the note where it was.
async fn relocate(
    state: &SharedState,
    departure: Departure<'_>,
    arrival: Arrival,
) -> Result<Option<String>, ApiError> {
    let note = departure.note;
    let files = db::list_note_files(&state.db, note.id).await?;
    let old_token = db::existing_note_file_token(&state.db, note.id).await?;
    let source_owner = db::workspace_storage_owner(&state.db, departure.source.id).await?;
    let target_owner = match &arrival {
        Arrival::Workspace(workspace) => {
            db::workspace_storage_owner(&state.db, workspace.id).await?
        }
        Arrival::Pad => db::StorageOwner::Account(departure.user.id),
    };
    let size: i64 = files.iter().map(|file| file.size_bytes).sum();
    if size > 0 && (source_owner != target_owner || departure.keep_archived) {
        // Saves copying the files; the decisive check is in the transaction.
        let used = db::storage_used(&state.db, target_owner).await?;
        if !target_owner.fits(state.settings.storage, used.saturating_add(size)) {
            return Err(no_room_for_note(departure.user, target_owner));
        }
    }
    let (target, url, files_kind, files_owner) = match &arrival {
        Arrival::Workspace(workspace) => {
            let slug = unique_note_slug(state, workspace.id, &note.slug).await?;
            let url = format!("/w/{}/n/{slug}", workspace.slug);
            if departure.keep_archived {
                let note_id =
                    db::reserve_note(&state.db, workspace.id, &slug, &note.title, note.protected)
                        .await
                        .map_err(address_taken)?;
                (
                    Target::Copy {
                        workspace_id: workspace.id,
                        note_id,
                    },
                    url,
                    "notes",
                    note_id,
                )
            } else {
                (
                    Target::Move {
                        workspace_id: workspace.id,
                        slug,
                    },
                    url,
                    "notes",
                    note.id,
                )
            }
        }
        Arrival::Pad => {
            let base = slugify(&note.title);
            let base = if base.is_empty() { "note" } else { &base };
            let slug = unique_pad_slug(state, base).await?;
            let pad = db::create_pad(&state.db, &slug, &note.title, None, None)
                .await
                .map_err(address_taken)?;
            (
                Target::Pad { pad_id: pad.id },
                format!("/p/{slug}"),
                "pads",
                pad.id,
            )
        }
    };
    let changes_files = departure.new_audience || !matches!(target, Target::Move { .. });
    let new_token = changes_files.then(|| new_file_token(files_kind, old_token.as_deref()));

    let mut copied_keys = Vec::new();
    let result = async {
        if let (Some(old), Some(new)) = (old_token.as_deref(), new_token.as_deref()) {
            copy_files(
                state,
                note.id,
                &files,
                old,
                (files_kind, files_owner, new),
                &mut copied_keys,
            )
            .await?;
        }
        let moved = db::relocate_note(
            &state.db,
            &db::Relocation {
                note_id: note.id,
                source_workspace_id: departure.source.id,
                target: target.as_relocation(),
                transfer_id: departure.transfer_id,
                user_id: departure.user.id,
                new_owner: departure
                    .transfer_id
                    .map(|_| departure.user.nickname.as_str()),
                new_file_token: new_token.as_deref(),
                old_file_token: old_token.as_deref(),
                files: &files,
                keep_archived: departure.keep_archived,
                source_owner,
                target_owner,
                storage_limits: state.settings.storage,
            },
        )
        .await?;
        match moved {
            db::RelocationOutcome::Moved => Ok(true),
            db::RelocationOutcome::Unavailable => Ok(false),
            db::RelocationOutcome::StorageFull => {
                Err(no_room_for_note(departure.user, target_owner))
            }
        }
    }
    .await;
    if !matches!(result, Ok(true)) {
        for key in &copied_keys {
            let _ = state.storage.delete(key).await;
        }
        let discarded = match target {
            Target::Pad { pad_id } => db::delete_pad_by_id(&state.db, pad_id).await,
            Target::Copy { note_id, .. } => db::delete_note(&state.db, note_id).await,
            Target::Move { .. } => Ok(()),
        };
        if let Err(error) = discarded {
            tracing::warn!(%error, note_id = note.id, "could not remove an unused note copy");
        }
        return result.map(|_| None);
    }

    // The note has its new place. Nothing below may turn this into an error.
    state
        .close_note_room(&departure.source.slug, &note.slug)
        .await;
    if changes_files && !departure.keep_archived {
        for file in &files {
            if let Err(error) =
                crate::storage::delete_url_file(&state.storage, "notes", note.id, &file.url).await
            {
                tracing::warn!(%error, note_id = note.id, "could not remove a moved note file");
            }
        }
    }
    if !departure.keep_archived
        && let Err(error) = db::delete_resource_editor_state(
            &state.db,
            "note",
            &format!("{}/{}", departure.source.slug, note.slug),
        )
        .await
    {
        tracing::warn!(%error, note_id = note.id, "could not remove editor settings of a moved note");
    }
    Ok(Some(url))
}

fn no_room_for_note(user: &crate::auth::User, owner: db::StorageOwner) -> ApiError {
    ApiError::storage_full(if owner == db::StorageOwner::Account(user.id) {
        "You do not have enough room for the attachments of this note."
    } else {
        "There is not enough room for the attachments of this note in that workspace."
    })
}

/// Another request took the same address between the check and the insert.
fn address_taken(error: sqlx::Error) -> ApiError {
    if error
        .as_database_error()
        .is_some_and(|error| error.is_unique_violation())
    {
        ApiError::conflict("This note is being moved right now. Refresh the page and try again.")
    } else {
        error.into()
    }
}

enum Target {
    Move { workspace_id: i64, slug: String },
    Copy { workspace_id: i64, note_id: i64 },
    Pad { pad_id: i64 },
}

impl Target {
    fn as_relocation(&self) -> db::RelocationTarget<'_> {
        match self {
            Self::Move { workspace_id, slug } => db::RelocationTarget::Move {
                workspace_id: *workspace_id,
                slug,
            },
            Self::Copy {
                workspace_id,
                note_id,
            } => db::RelocationTarget::Copy {
                workspace_id: *workspace_id,
                note_id: *note_id,
            },
            Self::Pad { pad_id } => db::RelocationTarget::Pad { pad_id: *pad_id },
        }
    }
}

/// Keeps the length of the old token, because authorship marks refer to
/// positions in the content that contains the file links.
fn new_file_token(files_kind: &str, old_token: Option<&str>) -> String {
    let length = old_token
        .map(|token| token.len().saturating_sub(2))
        .filter(|length| *length >= 16)
        .unwrap_or(24);
    let prefix = if files_kind == "pads" { 'p' } else { 'n' };
    format!("{prefix}_{}", db::random_suffix(length))
}

async fn copy_files(
    state: &SharedState,
    note_id: i64,
    files: &[db::NoteFile],
    old_token: &str,
    (kind, owner_id, new_token): (&str, i64, &str),
    copied_keys: &mut Vec<String>,
) -> Result<(), ApiError> {
    let cache_control = crate::cache::cache_control(state.file_cache_max_age_seconds);
    for file in files {
        let source = crate::storage::object_key("notes", note_id, old_token, &file.filename);
        let legacy = crate::storage::legacy_key(note_id, old_token, &file.filename);
        let bytes = match state.storage.get_local_with_legacy(&source, &legacy).await {
            Ok(bytes) => bytes,
            Err(error) => {
                // Only a file that is already gone may be skipped. Any other failure
                // must stop the move before the original is deleted.
                if state.storage.exists(&source).await.unwrap_or(true) {
                    tracing::error!(%error, note_id, file = %file.filename, "could not read a note file");
                    return Err(ApiError::internal("Failed to copy the note files"));
                }
                tracing::warn!(%error, note_id, file = %file.filename, "skipping a missing note file");
                continue;
            }
        };
        let target = crate::storage::object_key(kind, owner_id, new_token, &file.filename);
        copied_keys.push(target.clone());
        state
            .storage
            .put(&target, bytes, &file.mime_type, &cache_control)
            .await
            .map_err(|_| ApiError::internal("Failed to copy the note files"))?;
    }
    Ok(())
}

#[cfg(test)]
#[path = "../tests/note_transfers.rs"]
mod tests;

#[cfg(test)]
#[path = "../tests/storage_limits.rs"]
mod storage_limit_tests;
