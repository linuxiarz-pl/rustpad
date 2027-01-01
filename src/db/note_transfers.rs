/*
 * Copyright (C) 2026 Mateusz Gruszczyński @linuxiarz.pl
 * Source-Available Code / Dual-Licensed.
 *
 * Free for non-commercial and evaluation use under terms of BSL/GPLv3.
 * Commercial or production use requires a valid paid license.
 * See LICENSE file in repository root for details.
 */

//! Pending hand-overs of workspace notes to another account.

use super::*;
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize)]
pub struct IncomingNoteTransfer {
    pub id: i64,
    pub note_title: String,
    pub workspace_slug: String,
    pub workspace_title: String,
    pub sender: String,
    pub created_at: String,
}

#[derive(Debug, Clone)]
pub struct NoteTransferRecord {
    pub id: i64,
    pub note_slug: String,
    pub workspace_id: i64,
    pub workspace_slug: String,
    pub sender_id: i64,
    /// Rights the sender had besides account permissions; see `api::note_transfers`.
    pub access_basis: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct TransferDestination {
    pub slug: String,
    pub title: String,
    pub owned: bool,
}

/// Creates (or replaces) the single pending transfer of a note.
pub async fn upsert_note_transfer(
    pool: &Database,
    note_id: i64,
    sender_id: i64,
    recipient_id: i64,
    access_basis: Option<&str>,
) -> Result<(), sqlx::Error> {
    let kind = pool.kind();
    let mut tx = pool.pool().begin().await?;
    sqlx::query(&sql(kind, "DELETE FROM note_transfers WHERE note_id = ?"))
        .bind(note_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query(&sql(
        kind,
        "INSERT INTO note_transfers (note_id, sender_id, recipient_id, access_basis) VALUES (?, ?, ?, ?)",
    ))
    .bind(note_id)
    .bind(sender_id)
    .bind(recipient_id)
    .bind(access_basis)
    .execute(&mut *tx)
    .await?;
    tx.commit().await
}

/// Removes the pending transfer of a note. Returns false when none existed.
pub async fn delete_note_transfer_for_note(
    pool: &Database,
    note_id: i64,
) -> Result<bool, sqlx::Error> {
    let result = sqlx::query(&sql(
        pool.kind(),
        "DELETE FROM note_transfers WHERE note_id = ?",
    ))
    .bind(note_id)
    .execute(pool.pool())
    .await?;
    Ok(result.rows_affected() > 0)
}

/// Removes a pending transfer addressed to the given recipient.
pub async fn delete_incoming_note_transfer(
    pool: &Database,
    transfer_id: i64,
    recipient_id: i64,
) -> Result<bool, sqlx::Error> {
    let result = sqlx::query(&sql(
        pool.kind(),
        "DELETE FROM note_transfers WHERE id = ? AND recipient_id = ?",
    ))
    .bind(transfer_id)
    .bind(recipient_id)
    .execute(pool.pool())
    .await?;
    Ok(result.rows_affected() > 0)
}

/// Maps note ids of a workspace to the nickname of the pending transfer recipient.
pub async fn pending_note_transfers_for_workspace(
    pool: &Database,
    workspace_id: i64,
    ttl_days: i64,
) -> Result<HashMap<i64, String>, sqlx::Error> {
    let rows = sqlx::query(&sql(
        pool.kind(),
        "SELECT t.note_id AS note_id, u.nickname AS nickname
         FROM note_transfers t
         JOIN notes n ON n.id = t.note_id
         JOIN users u ON u.id = t.recipient_id
         WHERE n.workspace_id = ? AND n.deleted_at IS NULL AND t.created_at >= ?",
    ))
    .bind(workspace_id)
    .bind(timestamp_cutoff(ttl_days))
    .fetch_all(pool.pool())
    .await?;
    rows.into_iter()
        .map(|row| {
            Ok((
                row.try_get::<i64, _>("note_id")?,
                crate::row_decode::text(&row, "nickname")?,
            ))
        })
        .collect()
}

pub async fn list_incoming_note_transfers(
    pool: &Database,
    recipient_id: i64,
    ttl_days: i64,
) -> Result<Vec<IncomingNoteTransfer>, sqlx::Error> {
    let rows = sqlx::query(&sql(
        pool.kind(),
        "SELECT t.id AS id, n.title AS note_title, w.slug AS workspace_slug,
                w.title AS workspace_title, u.nickname AS sender, t.created_at AS created_at
         FROM note_transfers t
         JOIN notes n ON n.id = t.note_id
         JOIN workspaces w ON w.id = n.workspace_id
         JOIN users u ON u.id = t.sender_id
         WHERE t.recipient_id = ? AND n.deleted_at IS NULL AND t.created_at >= ?
         ORDER BY t.id DESC",
    ))
    .bind(recipient_id)
    .bind(timestamp_cutoff(ttl_days))
    .fetch_all(pool.pool())
    .await?;
    rows.into_iter()
        .map(|row| {
            Ok(IncomingNoteTransfer {
                id: row.try_get("id")?,
                note_title: crate::row_decode::text(&row, "note_title")?,
                workspace_slug: crate::row_decode::text(&row, "workspace_slug")?,
                workspace_title: crate::row_decode::text(&row, "workspace_title")?,
                sender: crate::row_decode::text(&row, "sender")?,
                created_at: normalize_timestamp(&crate::row_decode::text(&row, "created_at")?),
            })
        })
        .collect()
}

pub async fn find_incoming_note_transfer(
    pool: &Database,
    transfer_id: i64,
    recipient_id: i64,
    ttl_days: i64,
) -> Result<Option<NoteTransferRecord>, sqlx::Error> {
    let row = sqlx::query(&sql(
        pool.kind(),
        "SELECT t.id AS id, n.slug AS note_slug, w.id AS workspace_id, w.slug AS workspace_slug,
                t.sender_id AS sender_id, t.access_basis AS access_basis
         FROM note_transfers t
         JOIN notes n ON n.id = t.note_id
         JOIN workspaces w ON w.id = n.workspace_id
         WHERE t.id = ? AND t.recipient_id = ? AND n.deleted_at IS NULL AND t.created_at >= ?",
    ))
    .bind(transfer_id)
    .bind(recipient_id)
    .bind(timestamp_cutoff(ttl_days))
    .fetch_optional(pool.pool())
    .await?;
    row.map(|row| {
        Ok(NoteTransferRecord {
            id: row.try_get("id")?,
            note_slug: crate::row_decode::text(&row, "note_slug")?,
            workspace_id: row.try_get("workspace_id")?,
            workspace_slug: crate::row_decode::text(&row, "workspace_slug")?,
            sender_id: row.try_get("sender_id")?,
            access_basis: crate::row_decode::optional_text(&row, "access_basis")?,
        })
    })
    .transpose()
}

/// Workspaces the user owns or may write to through an explicit share.
pub async fn list_transfer_destinations(
    pool: &Database,
    user_id: i64,
) -> Result<Vec<TransferDestination>, sqlx::Error> {
    let (owned, shared, shared_slug) = match pool.kind() {
        DatabaseKind::Postgres => ("CAST(1 AS BIGINT)", "CAST(0 AS BIGINT)", "rp.resource_slug"),
        // The two tables have different default collations on MySQL 8.
        DatabaseKind::MySql => (
            "CAST(1 AS SIGNED)",
            "CAST(0 AS SIGNED)",
            "CONVERT(rp.resource_slug USING utf8mb4) COLLATE utf8mb4_unicode_ci",
        ),
        DatabaseKind::Sqlite => ("1", "0", "rp.resource_slug"),
    };
    let rows = sqlx::query(&sql(
        pool.kind(),
        &format!(
            "SELECT w.slug AS slug, w.title AS title, {owned} AS owned
             FROM user_workspaces uw JOIN workspaces w ON w.id = uw.workspace_id
             WHERE uw.user_id = ?
             UNION
             SELECT w.slug AS slug, w.title AS title, {shared} AS owned
             FROM resource_permissions rp JOIN workspaces w ON w.slug = {shared_slug}
             WHERE rp.resource_kind = 'workspace' AND rp.permission = 'rw' AND rp.user_id = ?"
        ),
    ))
    .bind(user_id)
    .bind(user_id)
    .fetch_all(pool.pool())
    .await?;
    let mut destinations: Vec<TransferDestination> = Vec::with_capacity(rows.len());
    for row in rows {
        let destination = TransferDestination {
            slug: crate::row_decode::text(&row, "slug")?,
            title: crate::row_decode::text(&row, "title")?,
            owned: row.try_get::<i64, _>("owned")? != 0,
        };
        match destinations
            .iter_mut()
            .find(|existing| existing.slug == destination.slug)
        {
            Some(existing) => existing.owned |= destination.owned,
            None => destinations.push(destination),
        }
    }
    destinations.sort_by(|left, right| {
        right
            .owned
            .cmp(&left.owned)
            .then_with(|| left.title.to_lowercase().cmp(&right.title.to_lowercase()))
    });
    Ok(destinations)
}

/// Deletes transfers nobody answered in time.
pub async fn delete_expired_note_transfers(
    pool: &Database,
    ttl_days: i64,
) -> Result<u64, sqlx::Error> {
    sqlx::query(&sql(
        pool.kind(),
        "DELETE FROM note_transfers WHERE created_at < ?",
    ))
    .bind(timestamp_cutoff(ttl_days))
    .execute(pool.pool())
    .await
    .map(|result| result.rows_affected())
}

/// Whether an active account may still write to a workspace, and whether it owns it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct AccountWorkspaceRights {
    pub owner: bool,
    pub write: bool,
}

pub async fn account_workspace_rights(
    pool: &Database,
    user_id: i64,
    workspace: &Workspace,
) -> Result<Option<AccountWorkspaceRights>, sqlx::Error> {
    let count = async |query: &str, slug: Option<&str>| -> Result<bool, sqlx::Error> {
        let query = sql(pool.kind(), query);
        let mut query = sqlx::query_scalar::<_, i64>(&query).bind(user_id);
        query = match slug {
            Some(slug) => query.bind(slug),
            None => query.bind(workspace.id),
        };
        Ok(query.fetch_one(pool.pool()).await? > 0)
    };
    let active: i64 = sqlx::query_scalar(&sql(
        pool.kind(),
        "SELECT COUNT(*) FROM users WHERE id = ? AND is_active = TRUE",
    ))
    .bind(user_id)
    .fetch_one(pool.pool())
    .await?;
    if active == 0 {
        return Ok(None);
    }
    let owner = count(
        "SELECT COUNT(*) FROM user_workspaces WHERE user_id = ? AND workspace_id = ?",
        None,
    )
    .await?;
    let shared = count(
        "SELECT COUNT(*) FROM resource_permissions
         WHERE user_id = ? AND resource_slug = ? AND resource_kind = 'workspace' AND permission = 'rw'",
        Some(&workspace.slug),
    )
    .await?;
    Ok(Some(AccountWorkspaceRights {
        owner,
        write: owner || shared,
    }))
}

/// Whether the note still exists in the workspace (and is not archived).
pub async fn note_is_at(
    pool: &Database,
    note_id: i64,
    workspace_id: i64,
) -> Result<bool, sqlx::Error> {
    let count: i64 = sqlx::query_scalar(&sql(
        pool.kind(),
        "SELECT COUNT(*) FROM notes WHERE id = ? AND workspace_id = ? AND deleted_at IS NULL",
    ))
    .bind(note_id)
    .bind(workspace_id)
    .fetch_one(pool.pool())
    .await?;
    Ok(count > 0)
}

pub async fn existing_note_file_token(
    pool: &Database,
    note_id: i64,
) -> Result<Option<String>, sqlx::Error> {
    sqlx::query_scalar::<_, Option<String>>(queries::get(pool.kind(), queries::Q024))
        .bind(note_id)
        .fetch_optional(pool.pool())
        .await
        .map(Option::flatten)
}

/// Reserves the address of a note that is about to be copied into a workspace.
/// It stays archived, so invisible, until `relocate_note` fills it.
pub async fn reserve_note(
    pool: &Database,
    workspace_id: i64,
    slug: &str,
    title: &str,
    protected: bool,
) -> Result<i64, sqlx::Error> {
    let now = now_expression(pool.kind());
    sqlx::query(&sql(
        pool.kind(),
        &format!(
            "INSERT INTO notes (workspace_id, slug, title, protected, public_page_disabled, deleted_at)
             VALUES (?, ?, ?, ?, TRUE, {now})"
        ),
    ))
    .bind(workspace_id)
    .bind(slug)
    .bind(title)
    .bind(protected)
    .execute(pool.pool())
    .await?;
    find_archived_note_id(pool, workspace_id, slug)
        .await?
        .ok_or(sqlx::Error::RowNotFound)
}

#[derive(Debug, Clone, Copy)]
pub enum RelocationTarget<'a> {
    /// The note itself moves, with its identity and history.
    Move { workspace_id: i64, slug: &'a str },
    /// The note is copied into a reserved note; the original leaves its workspace.
    Copy { workspace_id: i64, note_id: i64 },
    /// The content becomes a reserved standalone note.
    Pad { pad_id: i64 },
}

/// Everything that changes when a note gets a new place.
#[derive(Debug)]
pub struct Relocation<'a> {
    pub note_id: i64,
    pub source_workspace_id: i64,
    pub target: RelocationTarget<'a>,
    /// The accepted transfer. It is consumed, so it can be accepted only once.
    pub transfer_id: Option<i64>,
    pub user_id: i64,
    /// Name of the user who becomes the note's owner, when it changes hands.
    pub new_owner: Option<&'a str>,
    /// New file address for an audience change: previous links and the public page
    /// stop working. `files` were already copied there.
    pub new_file_token: Option<&'a str>,
    pub old_file_token: Option<&'a str>,
    pub files: &'a [NoteFile],
    /// Leave the original in the archive of the source workspace.
    pub keep_archived: bool,
    pub source_owner: StorageOwner,
    pub target_owner: StorageOwner,
    pub storage_limits: StorageLimits,
}

impl Relocation<'_> {
    /// Whether the attachments take up space the target owner did not use before.
    fn needs_space(&self) -> bool {
        !self.files.is_empty() && (self.source_owner != self.target_owner || self.keep_archived)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RelocationOutcome {
    Moved,
    /// The transfer was already used or the note changed its place or files meanwhile.
    Unavailable,
    /// The attachments do not fit in the target owner's space.
    StorageFull,
}

/// Applies a relocation in one transaction. Nothing changes unless it was moved.
pub async fn relocate_note(
    pool: &Database,
    relocation: &Relocation<'_>,
) -> Result<RelocationOutcome, sqlx::Error> {
    let kind = pool.kind();
    let owner = relocation.target_owner;
    let mut tx = pool.pool().begin().await?;
    if relocation.needs_space() {
        lock_storage(kind, &mut tx, owner).await?;
    }
    if !apply_relocation(kind, &mut tx, relocation).await? {
        tx.rollback().await?;
        return Ok(RelocationOutcome::Unavailable);
    }
    if relocation.needs_space() {
        let used = used_bytes(kind, &mut tx, owner).await?;
        if !owner.fits(relocation.storage_limits, used) {
            tx.rollback().await?;
            return Ok(RelocationOutcome::StorageFull);
        }
    }
    tx.commit().await?;
    Ok(RelocationOutcome::Moved)
}

async fn apply_relocation(
    kind: DatabaseKind,
    tx: &mut Transaction<'_, Any>,
    relocation: &Relocation<'_>,
) -> Result<bool, sqlx::Error> {
    let now = now_expression(kind);
    let note_id = relocation.note_id;
    if let Some(transfer_id) = relocation.transfer_id {
        let claimed = sqlx::query(&sql(
            kind,
            "DELETE FROM note_transfers WHERE id = ? AND note_id = ? AND recipient_id = ?",
        ))
        .bind(transfer_id)
        .bind(note_id)
        .bind(relocation.user_id)
        .execute(&mut **tx)
        .await?;
        if claimed.rows_affected() != 1 {
            return Ok(false);
        }
    } else {
        // An offer made by the previous workspace's users must not follow the note.
        sqlx::query(&sql(kind, "DELETE FROM note_transfers WHERE note_id = ?"))
            .bind(note_id)
            .execute(&mut **tx)
            .await?;
    }

    let source_condition = "WHERE id = ? AND workspace_id = ? AND deleted_at IS NULL";
    let taken = match relocation.target {
        RelocationTarget::Move { workspace_id, slug } => sqlx::query(&sql(
            kind,
            &format!(
                "UPDATE notes SET workspace_id = ?, slug = ?, updated_at = {now} {source_condition}"
            ),
        ))
        .bind(workspace_id)
        .bind(slug)
        .bind(note_id)
        .bind(relocation.source_workspace_id)
        .execute(&mut **tx)
        .await?,
        RelocationTarget::Copy { .. } | RelocationTarget::Pad { .. } => {
            sqlx::query(&sql(
                kind,
                &format!("UPDATE notes SET deleted_at = {now} {source_condition}"),
            ))
            .bind(note_id)
            .bind(relocation.source_workspace_id)
            .execute(&mut **tx)
            .await?
        }
    };
    if taken.rows_affected() != 1 {
        return Ok(false);
    }
    let files: i64 = sqlx::query_scalar(&sql(
        kind,
        "SELECT COUNT(*) FROM note_files WHERE note_id = ?",
    ))
    .bind(note_id)
    .fetch_one(&mut **tx)
    .await?;
    if files != relocation.files.len() as i64 {
        return Ok(false);
    }

    match relocation.target {
        RelocationTarget::Move { .. } => move_contents(kind, tx, relocation).await?,
        RelocationTarget::Copy {
            note_id: copy_id, ..
        } => copy_to_note(kind, tx, relocation, copy_id).await?,
        RelocationTarget::Pad { pad_id } => copy_to_pad(kind, tx, relocation, pad_id).await?,
    }

    if !matches!(relocation.target, RelocationTarget::Move { .. }) {
        unpublish(kind, tx, note_id).await?;
        if !relocation.keep_archived {
            sqlx::query(queries::get(kind, queries::Q031))
                .bind(note_id)
                .execute(&mut **tx)
                .await?;
        }
    }
    let target_workspace = match relocation.target {
        RelocationTarget::Move { workspace_id, .. }
        | RelocationTarget::Copy { workspace_id, .. } => Some(workspace_id),
        RelocationTarget::Pad { .. } => None,
    };
    for workspace_id in [Some(relocation.source_workspace_id), target_workspace]
        .into_iter()
        .flatten()
    {
        sqlx::query(queries::get(kind, queries::Q007))
            .bind(workspace_id)
            .execute(&mut **tx)
            .await?;
    }
    Ok(true)
}

/// Updates a note that keeps its identity after moving.
async fn move_contents(
    kind: DatabaseKind,
    tx: &mut Transaction<'_, Any>,
    relocation: &Relocation<'_>,
) -> Result<(), sqlx::Error> {
    let note_id = relocation.note_id;
    if let Some(nickname) = relocation.new_owner {
        set_note_owner(kind, tx, note_id, relocation.user_id, nickname).await?;
    }
    let Some(new_token) = relocation.new_file_token else {
        return Ok(());
    };
    unpublish(kind, tx, note_id).await?;
    sqlx::query(&sql(
        kind,
        "UPDATE notes SET file_token = ?, public_page_disabled = TRUE WHERE id = ?",
    ))
    .bind(new_token)
    .bind(note_id)
    .execute(&mut **tx)
    .await?;
    if let Some(old_token) = relocation.old_file_token {
        for statement in [
            "UPDATE notes SET content = REPLACE(content, ?, ?) WHERE id = ?",
            "UPDATE note_revisions SET content = REPLACE(content, ?, ?) WHERE note_id = ?",
            "UPDATE note_files SET url = REPLACE(url, ?, ?) WHERE note_id = ?",
        ] {
            sqlx::query(&sql(kind, statement))
                .bind(file_prefix(old_token))
                .bind(file_prefix(new_token))
                .bind(note_id)
                .execute(&mut **tx)
                .await?;
        }
    }
    // Other people's favorites would point into a workspace they may not be able to open.
    sqlx::query(&sql(
        kind,
        "DELETE FROM user_note_favorites WHERE note_id = ? AND user_id <> ?",
    ))
    .bind(note_id)
    .bind(relocation.user_id)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

async fn copy_to_note(
    kind: DatabaseKind,
    tx: &mut Transaction<'_, Any>,
    relocation: &Relocation<'_>,
    copy_id: i64,
) -> Result<(), sqlx::Error> {
    let source = sqlx::query(&sql(
        kind,
        "SELECT content, owner_map, created_by, created_by_guest_id, created_by_user_id
         FROM notes WHERE id = ?",
    ))
    .bind(relocation.note_id)
    .fetch_one(&mut **tx)
    .await?;
    let now = now_expression(kind);
    let filled = sqlx::query(&sql(
        kind,
        &format!(
            "UPDATE notes SET content = ?, owner_map = ?, created_by = ?, created_by_guest_id = ?,
                    created_by_user_id = ?, file_token = ?, deleted_at = NULL, updated_at = {now}
             WHERE id = ?"
        ),
    ))
    .bind(relocated_content(
        relocation,
        crate::row_decode::text(&source, "content")?,
    ))
    .bind(crate::row_decode::text(&source, "owner_map")?)
    .bind(crate::row_decode::optional_text(&source, "created_by")?)
    .bind(crate::row_decode::optional_text(
        &source,
        "created_by_guest_id",
    )?)
    .bind(source.try_get::<Option<i64>, _>("created_by_user_id")?)
    .bind(relocation.new_file_token)
    .bind(copy_id)
    .execute(&mut **tx)
    .await?;
    if filled.rows_affected() != 1 {
        return Err(sqlx::Error::RowNotFound);
    }
    if let Some(nickname) = relocation.new_owner {
        set_note_owner(kind, tx, copy_id, relocation.user_id, nickname).await?;
    }
    let old_prefix = relocation.old_file_token.map(file_prefix);
    let new_prefix = relocation.new_file_token.map(file_prefix);
    // Nothing is replaced when the note has no file address yet.
    let old_prefix = old_prefix.unwrap_or_else(|| "/f//".into());
    let new_prefix = new_prefix.unwrap_or_else(|| old_prefix.clone());
    sqlx::query(&sql(
        kind,
        &format!(
            "INSERT INTO note_revisions (note_id, content, created_at, author, owner_map)
             SELECT {copy_id}, REPLACE(content, ?, ?), created_at, author, owner_map
             FROM note_revisions WHERE note_id = ? ORDER BY id"
        ),
    ))
    .bind(old_prefix)
    .bind(new_prefix)
    .bind(relocation.note_id)
    .execute(&mut **tx)
    .await?;
    insert_files(kind, tx, queries::Q032, copy_id, relocation).await
}

async fn copy_to_pad(
    kind: DatabaseKind,
    tx: &mut Transaction<'_, Any>,
    relocation: &Relocation<'_>,
    pad_id: i64,
) -> Result<(), sqlx::Error> {
    let source = sqlx::query(&sql(
        kind,
        "SELECT content, owner_map FROM notes WHERE id = ?",
    ))
    .bind(relocation.note_id)
    .fetch_one(&mut **tx)
    .await?;
    let content = relocated_content(relocation, crate::row_decode::text(&source, "content")?);
    let owner_map = crate::row_decode::text(&source, "owner_map")?;
    // A handed-over note starts private; its new owner can publish it later.
    let filled = sqlx::query(&sql(
        kind,
        "UPDATE pads SET content = ?, owner_map = ?, file_token = ?, is_private = TRUE WHERE id = ?",
    ))
    .bind(&content)
    .bind(&owner_map)
    .bind(relocation.new_file_token)
    .bind(pad_id)
    .execute(&mut **tx)
    .await?;
    if filled.rows_affected() != 1 {
        return Err(sqlx::Error::RowNotFound);
    }
    sqlx::query(&sql(
        kind,
        "INSERT INTO user_pads (user_id, pad_id) VALUES (?, ?)",
    ))
    .bind(relocation.user_id)
    .bind(pad_id)
    .execute(&mut **tx)
    .await?;
    if !content.is_empty() {
        sqlx::query(queries::get(kind, queries::Q014))
            .bind(pad_id)
            .bind(&content)
            .bind(relocation.new_owner)
            .bind(&owner_map)
            .execute(&mut **tx)
            .await?;
    }
    insert_files(kind, tx, queries::Q035, pad_id, relocation).await
}

async fn insert_files(
    kind: DatabaseKind,
    tx: &mut Transaction<'_, Any>,
    insert: queries::Query,
    owner_id: i64,
    relocation: &Relocation<'_>,
) -> Result<(), sqlx::Error> {
    for file in relocation.files {
        sqlx::query(queries::get(kind, insert))
            .bind(owner_id)
            .bind(&file.filename)
            .bind(relocated_content(relocation, file.url.clone()))
            .bind(&file.mime_type)
            .bind(file.size_bytes)
            .execute(&mut **tx)
            .await?;
    }
    Ok(())
}

async fn set_note_owner(
    kind: DatabaseKind,
    tx: &mut Transaction<'_, Any>,
    note_id: i64,
    user_id: i64,
    nickname: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query(&sql(
        kind,
        "UPDATE notes SET created_by = ?, created_by_user_id = ?, created_by_guest_id = NULL WHERE id = ?",
    ))
    .bind(nickname)
    .bind(user_id)
    .bind(note_id)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

async fn unpublish(
    kind: DatabaseKind,
    tx: &mut Transaction<'_, Any>,
    note_id: i64,
) -> Result<(), sqlx::Error> {
    sqlx::query(&sql(kind, "DELETE FROM published_pages WHERE note_id = ?"))
        .bind(note_id)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

fn file_prefix(token: &str) -> String {
    format!("/f/{token}/")
}

fn relocated_content(relocation: &Relocation<'_>, content: String) -> String {
    match (relocation.old_file_token, relocation.new_file_token) {
        (Some(old), Some(new)) => content.replace(&file_prefix(old), &file_prefix(new)),
        _ => content,
    }
}

/// Deletes a pad row created for an accepted transfer that could not be completed.
pub async fn delete_pad_by_id(pool: &Database, pad_id: i64) -> Result<(), sqlx::Error> {
    sqlx::query(&sql(pool.kind(), "DELETE FROM pads WHERE id = ?"))
        .bind(pad_id)
        .execute(pool.pool())
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn postgres_placeholders_are_numbered() {
        assert_eq!(
            sql(DatabaseKind::Postgres, "SELECT ? WHERE a = ? AND b = ?"),
            "SELECT $1 WHERE a = $2 AND b = $3"
        );
        assert_eq!(sql(DatabaseKind::Sqlite, "SELECT ?"), "SELECT ?");
        assert_eq!(sql(DatabaseKind::MySql, "SELECT ?"), "SELECT ?");
    }
}
