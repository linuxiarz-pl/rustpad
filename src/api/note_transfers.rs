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
    let level = if db::verify_workspace_password(&workspace, password)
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
    db::upsert_note_transfer(&state.db, note.id, sender.id, recipient.id).await?;

    let mut email_sent = false;
    if let Some(smtp) = state.smtp.as_ref() {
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
    let writable = db::list_transfer_destinations(&state.db, user.id)
        .await?
        .into_iter()
        .any(|destination| destination.slug == target_slug);
    if !writable {
        return Err(ApiError::forbidden(
            "You can move notes only into your own workspaces or workspaces shared with you for editing.",
        ));
    }
    let target = db::find_workspace(&state.db, target_slug)
        .await?
        .ok_or_else(ApiError::not_found_workspace)?;
    if target.id == workspace.id {
        return Err(ApiError::bad_request(
            "The note is already in this workspace. Choose another destination.",
        ));
    }
    let slug = unique_note_slug(&state, target.id, &note.slug).await?;
    if !db::move_note_between_workspaces(&state.db, note.id, workspace.id, target.id, &slug).await?
    {
        return Err(ApiError::not_found_note());
    }
    db::delete_resource_editor_state(
        &state.db,
        "note",
        &format!("{}/{}", workspace.slug, note.slug),
    )
    .await?;
    Ok(Json(serde_json::json!({
        "ok": true,
        "url": format!("/w/{}/n/{}", target.slug, slug),
    })))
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
        transfers: db::list_incoming_note_transfers(&state.db, user.id).await?,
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
    let record = db::find_incoming_note_transfer(&state.db, transfer_id, user.id)
        .await?
        .ok_or_else(transfer_not_found)?;
    let note = db::find_note(&state.db, record.workspace_id, &record.note_slug)
        .await?
        .ok_or_else(transfer_not_found)?;
    let url = match payload.destination.trim() {
        "workspace" => {
            let target_slug = payload
                .workspace_slug
                .as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .ok_or_else(|| ApiError::bad_request("Choose a workspace."))?;
            accept_into_workspace(&state, &user, &record, &note, target_slug).await?
        }
        "pad" => accept_as_pad(&state, &user, &record, &note).await?,
        _ => return Err(ApiError::bad_request("Unknown destination.")),
    };
    Ok(Json(serde_json::json!({"ok": true, "url": url})))
}

async fn accept_into_workspace(
    state: &SharedState,
    user: &crate::auth::User,
    record: &db::NoteTransferRecord,
    note: &db::Note,
    target_slug: &str,
) -> Result<String, ApiError> {
    let writable = db::list_transfer_destinations(&state.db, user.id)
        .await?
        .into_iter()
        .any(|destination| destination.slug == target_slug);
    if !writable {
        return Err(ApiError::forbidden(
            "You can move notes only into your own workspaces or workspaces shared with you for editing.",
        ));
    }
    let target = db::find_workspace(&state.db, target_slug)
        .await?
        .ok_or_else(ApiError::not_found_workspace)?;
    if target.id == record.workspace_id {
        return Err(ApiError::bad_request(
            "The note is already in this workspace. Choose another destination.",
        ));
    }
    let slug = unique_note_slug(state, target.id, &note.slug).await?;
    let moved = db::move_note_to_workspace(
        &state.db,
        record.id,
        note.id,
        record.workspace_id,
        target.id,
        &slug,
        user.id,
        &user.nickname,
    )
    .await?;
    if !moved {
        return Err(transfer_not_found());
    }
    db::delete_resource_editor_state(
        &state.db,
        "note",
        &format!("{}/{}", record.workspace_slug, record.note_slug),
    )
    .await?;
    Ok(format!("/w/{}/n/{}", target.slug, slug))
}

async fn accept_as_pad(
    state: &SharedState,
    user: &crate::auth::User,
    record: &db::NoteTransferRecord,
    note: &db::Note,
) -> Result<String, ApiError> {
    let base = slugify(&note.title);
    let base = if base.is_empty() {
        "note".to_owned()
    } else {
        base
    };
    let pad_slug = unique_pad_slug(state, &base).await?;
    let pad = db::create_pad(&state.db, &pad_slug, &note.title, None, None).await?;
    let mut copied_keys = Vec::new();
    if let Err(error) = fill_pad_from_note(state, user, note, &pad, &mut copied_keys).await {
        for key in &copied_keys {
            let _ = state.storage.delete(key).await;
        }
        let _ = db::delete_pad_by_id(&state.db, pad.id).await;
        return Err(error);
    }

    // The note now lives in the recipient's pad: remove it from the sender's workspace.
    db::delete_incoming_note_transfer(&state.db, record.id, user.id).await?;
    for file in db::list_note_files(&state.db, note.id).await? {
        if let Err(error) =
            crate::storage::delete_url_file(&state.storage, "notes", note.id, &file.url).await
        {
            tracing::warn!(%error, note_id = note.id, "could not remove a transferred note file");
        }
    }
    db::delete_resource_editor_state(
        &state.db,
        "note",
        &format!("{}/{}", record.workspace_slug, record.note_slug),
    )
    .await?;
    db::delete_note(&state.db, note.id).await?;
    Ok(format!("/p/{}", pad.slug))
}

async fn fill_pad_from_note(
    state: &SharedState,
    user: &crate::auth::User,
    note: &db::Note,
    pad: &db::Pad,
    copied_keys: &mut Vec<String>,
) -> Result<(), ApiError> {
    sqlx::query(queries::get(state.db.kind(), queries::USER_ATTACH_PAD))
        .bind(user.id)
        .bind(&pad.slug)
        .execute(state.db.pool())
        .await?;
    // A handed-over note starts private; its new owner can publish it later.
    sqlx::query(queries::get(state.db.kind(), queries::USER_SET_PAD_PRIVACY))
        .bind(true)
        .bind(&pad.slug)
        .execute(state.db.pool())
        .await?;
    if !note.content.is_empty() {
        db::save_pad_revision(
            &state.db,
            pad.id,
            &note.content,
            Some(user.nickname.as_str()),
            &note.owner_map,
        )
        .await?;
    }

    let files = db::list_note_files(&state.db, note.id).await?;
    if files.is_empty() {
        return Ok(());
    }
    // Keep the note's file token so links already present in the Markdown keep working.
    let token = db::note_file_token(&state.db, note.id).await?;
    let cache_control = crate::cache::cache_control(state.file_cache_max_age_seconds);
    for file in files {
        let source = crate::storage::object_key("notes", note.id, &token, &file.filename);
        let legacy = crate::storage::legacy_key(note.id, &token, &file.filename);
        let bytes = match state.storage.get_local_with_legacy(&source, &legacy).await {
            Ok(bytes) => bytes,
            Err(error) => {
                tracing::warn!(%error, note_id = note.id, file = %file.filename, "skipping missing note file during transfer");
                continue;
            }
        };
        let target = crate::storage::object_key("pads", pad.id, &token, &file.filename);
        state
            .storage
            .put(&target, bytes, &file.mime_type, &cache_control)
            .await
            .map_err(|_| ApiError::internal("Failed to copy the note files"))?;
        copied_keys.push(target);
        db::register_pad_file(
            &state.db,
            pad.id,
            &file.filename,
            &file.url,
            &file.mime_type,
            file.size_bytes,
        )
        .await?;
    }
    db::set_pad_file_token(&state.db, pad.id, &token).await?;
    Ok(())
}

#[cfg(test)]
#[path = "../tests/note_transfers.rs"]
mod tests;
