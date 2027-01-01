/*
 * Copyright (C) 2026 Mateusz Gruszczyński @linuxiarz.pl
 * Source-Available Code / Dual-Licensed.
 *
 * Free for non-commercial and evaluation use under terms of BSL/GPLv3.
 * Commercial or production use requires a valid paid license.
 * See LICENSE file in repository root for details.
 */

use super::pads_public::authorized_pad;
use super::*;

pub async fn upload_pad_file(
    State(state): State<SharedState>,
    headers: HeaderMap,
    Path(slug): Path<String>,
    mut multipart: Multipart,
) -> Result<Json<serde_json::Value>, ApiError> {
    let upload_max_size_bytes = require_upload_permission(&state, &headers).await?;
    let mut password: Option<String> = None;
    let mut access_token: Option<String> = None;
    let mut file: Option<(String, Vec<u8>)> = None;
    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|_| ApiError::bad_request("Invalid form data"))?
    {
        let name = field.name().unwrap_or_default().to_owned();
        if name == "password" {
            password = Some(
                field
                    .text()
                    .await
                    .map_err(|_| ApiError::bad_request("Invalid password"))?,
            );
        } else if name == "access_token" {
            access_token = Some(
                field
                    .text()
                    .await
                    .map_err(|_| ApiError::bad_request("Invalid access token"))?,
            );
        } else if name == "file" {
            let filename = field.file_name().unwrap_or("plik").to_owned();
            let bytes = field
                .bytes()
                .await
                .map_err(|_| ApiError::bad_request("Failed to read the file"))?;
            if bytes.len() > upload_max_size_bytes {
                return Err(ApiError::payload_too_large(upload_max_size_bytes));
            }
            file = Some((filename, bytes.to_vec()));
        }
    }
    let pad = authorized_pad(
        &state,
        &slug,
        password.as_deref(),
        resource_request_token(&headers, "pad", &slug, access_token.as_deref()),
        bearer_token(&headers),
        &headers,
    )
    .await?;
    let level = if verify_resource_password(
        &state,
        &headers,
        "pad",
        &pad.slug,
        pad.password_hash.as_deref(),
        password.as_deref(),
    )
    .await?
        || (pad.is_private == 0 && pad.password_hash.is_none())
    {
        AccessLevel::Write
    } else {
        request_access_level(
            &state,
            &headers,
            "pad",
            &slug,
            resource_request_token(&headers, "pad", &slug, access_token.as_deref()),
            bearer_token(&headers),
        )
        .await?
    };
    require_write(level)?;
    let (original, bytes) = file.ok_or_else(|| ApiError::bad_request("No file provided"))?;
    let file_token = db::pad_file_token(&state.db, pad.id).await?;
    store_upload(
        &state,
        &headers,
        db::FileResource::Pad(pad.id),
        file_token,
        &original,
        bytes,
    )
    .await
}

/// Stores a file the caller may add, within the limits of the document's owner.
pub(super) async fn store_upload(
    state: &SharedState,
    headers: &HeaderMap,
    resource: db::FileResource,
    file_token: String,
    original: &str,
    bytes: Vec<u8>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let user_id = session_user(state, headers).await?.map(|user| user.id);
    let owner = db::file_resource_owner(&state.db, resource).await?;
    let size = bytes.len() as u64;
    let guest_limit_key = if user_id.is_none() || owner == db::StorageOwner::Unowned {
        limit_guest_upload(state, headers, size).await?
    } else {
        None
    };
    let original = original.to_owned();
    let task_state = state.clone();
    // A separate task, so a client that disconnects does not leave a half-finished upload.
    let result = tokio::spawn(async move {
        write_upload(
            &task_state,
            user_id,
            owner,
            resource,
            &file_token,
            &original,
            bytes,
        )
        .await
    })
    .await
    .unwrap_or_else(|_| Err(ApiError::internal("Failed to save the file")));
    if result.is_err()
        && let Some(key) = guest_limit_key
    {
        state.return_rate_limit(&key, size).await;
    }
    result
}

/// Counts bytes sent from one address. Returns the key to give them back with.
async fn limit_guest_upload(
    state: &SharedState,
    headers: &HeaderMap,
    size: u64,
) -> Result<Option<String>, ApiError> {
    const ONE_DAY: std::time::Duration = std::time::Duration::from_secs(24 * 60 * 60);
    let limit = state.settings.guest_upload_bytes_per_day;
    if limit == 0 {
        return Ok(None);
    }
    let client_key = crate::security::client_key(headers);
    if size > limit && !crate::security::is_exempt(&client_key) {
        return Err(ApiError::payload_too_large(limit as usize));
    }
    let limit = limit.saturating_mul(crate::security::client_limit(&client_key, 1).into());
    let key = format!("guest-upload:{client_key}");
    state
        .use_rate_limit(key.clone(), size, limit, ONE_DAY)
        .await
        .map_err(|seconds| {
            ApiError::rate_limited(&format!(
                "Too many files were uploaded from this address. Try again in {seconds} seconds."
            ))
        })?;
    Ok(Some(key))
}

async fn write_upload(
    state: &SharedState,
    user_id: Option<i64>,
    owner: db::StorageOwner,
    resource: db::FileResource,
    file_token: &str,
    original: &str,
    bytes: Vec<u8>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let directory = match resource {
        db::FileResource::Note(_) => "notes",
        db::FileResource::Pad(_) => "pads",
    };
    let object_key =
        |filename: &str| crate::storage::object_key(directory, resource.id(), file_token, filename);
    let safe = sanitize_filename(original);
    let alternative = alternative_filename(&safe);
    let exists = state
        .storage
        .exists(&object_key(&safe))
        .await
        .map_err(|_| ApiError::internal("Failed to check file storage"))?;
    let size_bytes = bytes.len() as i64;
    let (reservation_id, stored) = match db::reserve_upload(
        &state.db,
        state.settings.storage,
        owner,
        resource,
        db::NewFile {
            filename: if exists { &alternative } else { &safe },
            alternative: &alternative,
            size_bytes,
        },
    )
    .await?
    {
        db::Reservation::Ready { id, filename } => (id, filename),
        db::Reservation::Full { used } => {
            return Err(storage_full(state, user_id, owner, used));
        }
    };

    let key = object_key(&stored);
    let stored_url = crate::file_urls::stored_file_path(file_token, &stored);
    let mime = mime_guess::from_path(&stored)
        .first_or_octet_stream()
        .to_string();
    let result = async {
        let cache_control = crate::cache::cache_control(state.file_cache_max_age_seconds);
        state
            .storage
            .put(&key, bytes.into(), &mime, &cache_control)
            .await
            .map_err(|error| {
                tracing::error!(%error, "could not store an attachment");
                ApiError::internal("Failed to save the file")
            })?;
        let registered = db::finish_upload(
            &state.db,
            &reservation_id,
            owner,
            resource,
            file_token,
            &db::StoredFile {
                filename: &stored,
                url: &stored_url,
                mime_type: &mime,
                size_bytes,
            },
        )
        .await?;
        if registered {
            Ok(())
        } else {
            Err(ApiError::conflict("This note was moved or deleted."))
        }
    }
    .await;
    if let Err(error) = result {
        if let Err(delete_error) = state.storage.delete(&key).await {
            tracing::warn!(error = %delete_error, "could not remove an unfinished attachment");
        }
        db::cancel_upload(&state.db, &reservation_id).await?;
        return Err(error);
    }
    let public_url =
        crate::file_urls::public_file_url(state.files_public_url.as_deref(), &stored_url);
    Ok(Json(
        serde_json::json!({"name": stored, "url": public_url, "mime_type": mime}),
    ))
}

/// Only the owner learns how much space is used.
fn storage_full(
    state: &SharedState,
    user_id: Option<i64>,
    owner: db::StorageOwner,
    used: i64,
) -> ApiError {
    let megabytes = |bytes: i64| format!("{:.1}", bytes as f64 / (1024.0 * 1024.0));
    match owner {
        db::StorageOwner::Account(owner_id) if user_id == Some(owner_id) => {
            ApiError::storage_full(&format!(
                "There is no room for this file. Your attachments use {} MB of {} MB.",
                megabytes(used),
                megabytes(owner.limit(state.settings.storage)),
            ))
        }
        db::StorageOwner::Account(_) => ApiError::storage_full(
            "There is no room for this file. Ask the owner to delete some attachments.",
        ),
        db::StorageOwner::Unowned => ApiError::storage_full(
            "There is no room for attachments in notes created without an account.",
        ),
    }
}

fn alternative_filename(filename: &str) -> String {
    let path = std::path::Path::new(filename);
    let stem = path
        .file_stem()
        .and_then(|value| value.to_str())
        .unwrap_or("plik");
    let extension = path
        .extension()
        .and_then(|value| value.to_str())
        .map(|value| format!(".{value}"))
        .unwrap_or_default();
    format!("{stem}-{}{extension}", db::random_suffix(6))
}

pub(super) fn content_references_file(content: &str, filename: &str, url: &str) -> bool {
    if content.contains(url) {
        return true;
    }
    for marker in ["[file=", "[image=", "[img=", "[video="] {
        let mut remaining = content;
        while let Some(index) = remaining.find(marker) {
            let after = &remaining[index + marker.len()..];
            let end = after.find([',', ']']).unwrap_or(after.len());
            if after[..end].trim() == filename {
                return true;
            }
            if end >= after.len() {
                break;
            }
            remaining = &after[end + 1..];
        }
    }
    false
}

pub(super) fn content_references_stored_file(
    content: &str,
    filename: &str,
    stored_url: &str,
    public_base: Option<&str>,
) -> bool {
    if content_references_file(content, filename, stored_url) {
        return true;
    }
    let canonical = crate::file_urls::canonical_file_path(stored_url);
    if canonical
        .as_deref()
        .is_some_and(|url| url != stored_url && content.contains(url))
    {
        return true;
    }
    let public_url = crate::file_urls::public_file_url(public_base, stored_url);
    public_url != stored_url && content.contains(&public_url)
}

pub async fn pad_files(
    State(state): State<SharedState>,
    headers: HeaderMap,
    Path(slug): Path<String>,
    Json(payload): Json<PasswordRequest>,
) -> Result<Json<Vec<db::NoteFile>>, ApiError> {
    let pad = authorized_pad(
        &state,
        &slug,
        payload.password.as_deref(),
        resource_request_token(&headers, "pad", &slug, payload.access_token.as_deref()),
        bearer_token(&headers),
        &headers,
    )
    .await?;
    let mut files = db::list_pad_files(&state.db, pad.id).await?;
    for file in &mut files {
        let attached = content_references_stored_file(
            &pad.content,
            &file.filename,
            &file.url,
            state.files_public_url.as_deref(),
        );
        if attached != file.is_attached {
            db::set_pad_file_attached(&state.db, file.id, attached).await?;
            file.is_attached = attached;
            file.detached_at = if attached {
                None
            } else {
                Some(chrono::Utc::now().to_rfc3339())
            };
        }
        file.created_at = db::normalize_timestamp(&file.created_at);
        file.url = crate::file_urls::public_file_url(state.files_public_url.as_deref(), &file.url);
    }
    Ok(Json(files))
}

pub async fn delete_pad_file(
    State(state): State<SharedState>,
    headers: HeaderMap,
    Path((slug, file_id)): Path<(String, i64)>,
    Json(payload): Json<PasswordRequest>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let pad = authorized_pad(
        &state,
        &slug,
        payload.password.as_deref(),
        resource_request_token(&headers, "pad", &slug, payload.access_token.as_deref()),
        bearer_token(&headers),
        &headers,
    )
    .await?;
    let account_owner =
        crate::auth::is_resource_owner(&state, "pad", &pad.slug, bearer_token(&headers))
            .await
            .unwrap_or(false);
    let guest_owner = pad_creator_is_requester(&headers, &pad);
    let password_write_access =
        has_password_write_access(&state, &headers, "pad", &pad.slug).await?;
    if !account_owner && !guest_owner && !password_write_access {
        return Err(ApiError::forbidden("Only the note owner can delete files"));
    }
    let file = db::find_pad_file(&state.db, pad.id, file_id)
        .await?
        .ok_or_else(ApiError::not_found_file)?;
    crate::storage::delete_url_file(&state.storage, "pads", pad.id, &file.url)
        .await
        .map_err(|_| ApiError::internal("Failed to delete the file"))?;
    db::delete_pad_file(&state.db, pad.id, file_id).await?;
    Ok(Json(serde_json::json!({"ok": true})))
}

pub async fn upload_note_file(
    State(state): State<SharedState>,
    headers: HeaderMap,
    Path((workspace_slug, note_slug)): Path<(String, String)>,
    mut multipart: Multipart,
) -> Result<Json<serde_json::Value>, ApiError> {
    let upload_max_size_bytes = require_upload_permission(&state, &headers).await?;
    let mut password: Option<String> = None;
    let mut access_token: Option<String> = None;
    let mut file: Option<(String, Vec<u8>)> = None;
    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|_| ApiError::bad_request("Invalid form data"))?
    {
        let name = field.name().unwrap_or_default().to_owned();
        if name == "password" {
            password = Some(
                field
                    .text()
                    .await
                    .map_err(|_| ApiError::bad_request("Invalid password"))?,
            );
        } else if name == "access_token" {
            access_token = Some(
                field
                    .text()
                    .await
                    .map_err(|_| ApiError::bad_request("Invalid access token"))?,
            );
        } else if name == "file" {
            let filename = field.file_name().unwrap_or("plik").to_owned();
            let bytes = field
                .bytes()
                .await
                .map_err(|_| ApiError::bad_request("Failed to read the file"))?;
            if bytes.len() > upload_max_size_bytes {
                return Err(ApiError::payload_too_large(upload_max_size_bytes));
            }
            file = Some((filename, bytes.to_vec()));
        }
    }
    let (workspace, note) = authorized_note(
        &state,
        &workspace_slug,
        &note_slug,
        password.as_deref(),
        resource_request_token(
            &headers,
            "workspace",
            &workspace_slug,
            access_token.as_deref(),
        ),
        bearer_token(&headers),
        &headers,
    )
    .await?;

    let level = if verify_resource_password(
        &state,
        &headers,
        "workspace",
        &workspace.slug,
        workspace.password_hash.as_deref(),
        password.as_deref(),
    )
    .await?
        || (workspace.is_private == 0 && workspace.password_hash.is_none())
    {
        AccessLevel::Write
    } else {
        request_access_level(
            &state,
            &headers,
            "workspace",
            &workspace_slug,
            resource_request_token(
                &headers,
                "workspace",
                &workspace_slug,
                access_token.as_deref(),
            ),
            bearer_token(&headers),
        )
        .await?
    };
    require_write(level)?;
    let (original, bytes) = file.ok_or_else(|| ApiError::bad_request("No file provided"))?;
    let file_token = db::note_file_token(&state.db, note.id).await?;
    store_upload(
        &state,
        &headers,
        db::FileResource::Note(note.id),
        file_token,
        &original,
        bytes,
    )
    .await
}

pub async fn delete_note(
    State(state): State<SharedState>,
    headers: HeaderMap,
    Path((workspace_slug, note_slug)): Path<(String, String)>,
    Json(payload): Json<PasswordRequest>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let (workspace, note) = authorized_note(
        &state,
        &workspace_slug,
        &note_slug,
        payload.password.as_deref(),
        resource_request_token(
            &headers,
            "workspace",
            &workspace_slug,
            payload.access_token.as_deref(),
        ),
        bearer_token(&headers),
        &headers,
    )
    .await?;

    let level = if verify_resource_password(
        &state,
        &headers,
        "workspace",
        &workspace.slug,
        workspace.password_hash.as_deref(),
        payload.password.as_deref(),
    )
    .await?
        || (workspace.is_private == 0 && workspace.password_hash.is_none())
    {
        AccessLevel::Write
    } else {
        request_access_level(
            &state,
            &headers,
            "workspace",
            &workspace_slug,
            resource_request_token(
                &headers,
                "workspace",
                &workspace_slug,
                payload.access_token.as_deref(),
            ),
            bearer_token(&headers),
        )
        .await?
    };
    require_write(level)?;
    if note.protected && !requester_owns_note(&state, &headers, &workspace, &note).await? {
        return Err(ApiError::forbidden(
            "This note is protected. Only its owner can delete it.",
        ));
    }
    if workspace.archive_deleted_notes != 0 {
        db::archive_note(&state.db, note.id).await?;
        state.close_note_room(&workspace_slug, &note_slug).await;
        return Ok(Json(serde_json::json!({"ok": true, "archived": true})));
    }

    for file in db::list_note_files(&state.db, note.id).await? {
        crate::storage::delete_url_file(&state.storage, "notes", note.id, &file.url)
            .await
            .map_err(|_| ApiError::internal("Failed to delete note files"))?;
    }
    db::delete_resource_editor_state(&state.db, "note", &format!("{workspace_slug}/{note_slug}"))
        .await?;
    db::delete_note(&state.db, note.id).await?;
    state.close_note_room(&workspace_slug, &note_slug).await;
    Ok(Json(serde_json::json!({"ok": true, "archived": false})))
}

/// Permanently remove an archived note, its files and editor state.
pub async fn purge_archived_note(
    State(state): State<SharedState>,
    headers: HeaderMap,
    Path((workspace_slug, note_slug)): Path<(String, String)>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let workspace = db::find_workspace(&state.db, &workspace_slug)
        .await?
        .ok_or_else(ApiError::not_found_workspace)?;
    if !can_manage_workspace_settings(&state, &headers, &workspace).await {
        return Err(ApiError::forbidden(
            "Only the workspace owner can permanently delete archived notes.",
        ));
    }
    let note_id = db::find_archived_note_id(&state.db, workspace.id, &note_slug)
        .await?
        .ok_or_else(ApiError::not_found_note)?;

    for file in db::list_note_files(&state.db, note_id).await? {
        crate::storage::delete_url_file(&state.storage, "notes", note_id, &file.url)
            .await
            .map_err(|_| ApiError::internal("Failed to delete note files"))?;
    }
    db::delete_resource_editor_state(&state.db, "note", &format!("{workspace_slug}/{note_slug}"))
        .await?;
    db::delete_note(&state.db, note_id).await?;
    Ok(Json(serde_json::json!({"ok": true, "slug": note_slug})))
}

pub async fn note_files(
    State(state): State<SharedState>,
    headers: HeaderMap,
    Path((workspace_slug, note_slug)): Path<(String, String)>,
    Json(payload): Json<PasswordRequest>,
) -> Result<Json<Vec<db::NoteFile>>, ApiError> {
    let (_workspace, note) = authorized_note(
        &state,
        &workspace_slug,
        &note_slug,
        payload.password.as_deref(),
        resource_request_token(
            &headers,
            "workspace",
            &workspace_slug,
            payload.access_token.as_deref(),
        ),
        bearer_token(&headers),
        &headers,
    )
    .await?;
    let mut files = db::list_note_files(&state.db, note.id).await?;
    for file in &mut files {
        let attached = content_references_stored_file(
            &note.content,
            &file.filename,
            &file.url,
            state.files_public_url.as_deref(),
        );
        if attached != file.is_attached {
            db::set_note_file_attached(&state.db, file.id, attached).await?;
            file.is_attached = attached;
            file.detached_at = if attached {
                None
            } else {
                Some(chrono::Utc::now().to_rfc3339())
            };
        }
        file.created_at = db::normalize_timestamp(&file.created_at);
        file.url = crate::file_urls::public_file_url(state.files_public_url.as_deref(), &file.url);
    }
    Ok(Json(files))
}

pub async fn delete_note_file(
    State(state): State<SharedState>,
    headers: HeaderMap,
    Path((workspace_slug, note_slug, file_id)): Path<(String, String, i64)>,
    Json(payload): Json<PasswordRequest>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let (workspace, note) = authorized_note(
        &state,
        &workspace_slug,
        &note_slug,
        payload.password.as_deref(),
        resource_request_token(
            &headers,
            "workspace",
            &workspace_slug,
            payload.access_token.as_deref(),
        ),
        bearer_token(&headers),
        &headers,
    )
    .await?;
    let level = if verify_resource_password(
        &state,
        &headers,
        "workspace",
        &workspace.slug,
        workspace.password_hash.as_deref(),
        payload.password.as_deref(),
    )
    .await?
        || (workspace.is_private == 0 && workspace.password_hash.is_none())
    {
        AccessLevel::Write
    } else {
        request_access_level(
            &state,
            &headers,
            "workspace",
            &workspace_slug,
            resource_request_token(
                &headers,
                "workspace",
                &workspace_slug,
                payload.access_token.as_deref(),
            ),
            bearer_token(&headers),
        )
        .await?
    };
    require_write(level)?;
    if note.protected && !requester_owns_note(&state, &headers, &workspace, &note).await? {
        return Err(ApiError::forbidden(
            "This note is protected. Only its owner can delete files.",
        ));
    }
    let file = db::find_note_file(&state.db, note.id, file_id)
        .await?
        .ok_or_else(ApiError::not_found_file)?;
    crate::storage::delete_url_file(&state.storage, "notes", note.id, &file.url)
        .await
        .map_err(|_| ApiError::internal("Failed to delete the file"))?;
    db::delete_note_file(&state.db, note.id, file_id).await?;
    Ok(Json(serde_json::json!({"ok": true})))
}

async fn require_upload_permission(
    state: &SharedState,
    headers: &HeaderMap,
) -> Result<usize, ApiError> {
    upload_limit_for_request(state, headers)
        .await?
        .ok_or_else(|| ApiError::forbidden("File uploads are disabled for guests."))
}

#[derive(Debug, Default, Deserialize)]
pub struct FileDownloadQuery {
    #[serde(default)]
    download: Option<String>,
}

impl FileDownloadQuery {
    fn force_download(&self) -> bool {
        self.download.as_deref().is_some_and(|value| {
            matches!(
                value.trim().to_ascii_lowercase().as_str(),
                "1" | "true" | "yes" | "download"
            )
        })
    }
}

pub async fn download_file(
    State(state): State<SharedState>,
    headers: HeaderMap,
    Path((token, filename)): Path<(String, String)>,
    Query(query): Query<FileDownloadQuery>,
) -> Result<Response, ApiError> {
    serve_token_file(&state, &headers, &token, &filename, query.force_download()).await
}

async fn serve_token_file(
    state: &SharedState,
    headers: &HeaderMap,
    token: &str,
    filename: &str,
    force_download: bool,
) -> Result<Response, ApiError> {
    let safe = sanitize_filename(filename);
    if safe != filename {
        return Err(ApiError::not_found_file());
    }
    let owner = db::find_file_owner(&state.db, token)
        .await?
        .ok_or_else(ApiError::not_found_file)?;
    let kind = match owner.kind {
        db::FileOwnerKind::Pad => "pads",
        db::FileOwnerKind::Note => "notes",
    };
    let key = crate::storage::object_key(kind, owner.id, token, &safe);
    let legacy_key = crate::storage::legacy_key(owner.id, token, &safe);
    let bytes = state
        .storage
        .get_local_with_legacy(&key, &legacy_key)
        .await
        .map_err(|_| ApiError::not_found_file())?;
    let total_len = bytes.len();
    let guessed_mime = mime_guess::from_path(&safe).first_or_octet_stream();
    let safe_inline = is_safe_inline_image_mime(guessed_mime.essence_str())
        || is_safe_inline_video_mime(guessed_mime.essence_str());
    let served_mime = if safe_inline {
        guessed_mime.as_ref()
    } else {
        "application/octet-stream"
    };
    let disposition = if safe_inline && !force_download {
        "inline"
    } else {
        "attachment"
    };

    let requested_range = headers
        .get(header::RANGE)
        .and_then(|value| value.to_str().ok());
    let range = match requested_range {
        Some(value) => match parse_byte_range(value, total_len) {
            Ok(range) => range,
            Err(()) => return Ok(range_not_satisfiable(total_len)),
        },
        None => None,
    };

    let (body, status, content_range) = if let Some((start, end)) = range {
        (
            bytes.slice(start..end),
            StatusCode::PARTIAL_CONTENT,
            Some(format!("bytes {start}-{}/{}", end - 1, total_len)),
        )
    } else {
        (bytes, StatusCode::OK, None)
    };
    let body_len = body.len();
    let mut response = body.into_response();
    *response.status_mut() = status;
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_str(served_mime)
            .unwrap_or_else(|_| HeaderValue::from_static("application/octet-stream")),
    );
    response.headers_mut().insert(
        header::CONTENT_DISPOSITION,
        HeaderValue::from_str(&format!("{disposition}; filename=\"{safe}\""))
            .expect("sanitized attachment filename"),
    );
    response
        .headers_mut()
        .insert(header::ACCEPT_RANGES, HeaderValue::from_static("bytes"));
    response.headers_mut().insert(
        header::CONTENT_LENGTH,
        HeaderValue::from_str(&body_len.to_string()).expect("valid content length"),
    );
    if let Some(content_range) = content_range {
        response.headers_mut().insert(
            header::CONTENT_RANGE,
            HeaderValue::from_str(&content_range).expect("valid content range"),
        );
    }
    response.headers_mut().insert(
        HeaderName::from_static("content-security-policy"),
        HeaderValue::from_static("default-src 'none'; sandbox"),
    );
    response.headers_mut().insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    response.headers_mut().insert(
        HeaderName::from_static("x-robots-tag"),
        HeaderValue::from_static("noindex, nofollow, noarchive, nosnippet"),
    );
    response.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_str(&crate::cache::cache_control(
            state.file_cache_max_age_seconds,
        ))
        .expect("valid file cache-control header"),
    );
    Ok(response)
}

fn range_not_satisfiable(total_len: usize) -> Response {
    let mut response = StatusCode::RANGE_NOT_SATISFIABLE.into_response();
    response.headers_mut().insert(
        header::CONTENT_RANGE,
        HeaderValue::from_str(&format!("bytes */{total_len}")).expect("valid content range"),
    );
    response
        .headers_mut()
        .insert(header::ACCEPT_RANGES, HeaderValue::from_static("bytes"));
    response
}

fn parse_byte_range(value: &str, total_len: usize) -> Result<Option<(usize, usize)>, ()> {
    if total_len == 0 {
        return Err(());
    }
    let range = value.trim().strip_prefix("bytes=").ok_or(())?;
    if range.contains(',') {
        return Err(());
    }
    let (start, end) = range.split_once('-').ok_or(())?;
    if start.is_empty() {
        let suffix_len = end.parse::<usize>().map_err(|_| ())?;
        if suffix_len == 0 {
            return Err(());
        }
        let start = total_len.saturating_sub(suffix_len);
        return Ok(Some((start, total_len)));
    }

    let start = start.parse::<usize>().map_err(|_| ())?;
    if start >= total_len {
        return Err(());
    }
    let end_inclusive = if end.is_empty() {
        total_len - 1
    } else {
        end.parse::<usize>().map_err(|_| ())?.min(total_len - 1)
    };
    if end_inclusive < start {
        return Err(());
    }
    Ok(Some((start, end_inclusive + 1)))
}

fn is_safe_inline_image_mime(value: &str) -> bool {
    matches!(
        value,
        "image/png"
            | "image/jpeg"
            | "image/gif"
            | "image/webp"
            | "image/avif"
            | "image/bmp"
            | "image/x-icon"
    )
}

fn is_safe_inline_video_mime(value: &str) -> bool {
    matches!(
        value,
        "video/mp4" | "video/webm" | "video/ogg" | "video/quicktime" | "video/x-m4v"
    )
}

fn sanitize_filename(value: &str) -> String {
    let name = std::path::Path::new(value)
        .file_name()
        .and_then(|v| v.to_str())
        .unwrap_or("plik");
    let clean: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') {
                c
            } else {
                '_'
            }
        })
        .collect();
    if clean.is_empty() || clean == "." || clean == ".." {
        "plik".into()
    } else {
        clean.chars().take(160).collect()
    }
}

#[cfg(test)]
#[path = "../tests/api_files.rs"]
mod tests;
