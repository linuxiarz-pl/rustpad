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

/// Rewrites `?` placeholders into `$1..$n` for PostgreSQL.
fn sql(kind: DatabaseKind, query: &str) -> String {
    if kind != DatabaseKind::Postgres {
        return query.to_owned();
    }
    let mut output = String::with_capacity(query.len() + 8);
    let mut index = 0;
    for character in query.chars() {
        if character == '?' {
            index += 1;
            output.push('$');
            output.push_str(&index.to_string());
        } else {
            output.push(character);
        }
    }
    output
}

fn now_expression(kind: DatabaseKind) -> &'static str {
    match kind {
        DatabaseKind::Postgres => "(CURRENT_TIMESTAMP::text)",
        DatabaseKind::Sqlite | DatabaseKind::MySql => "CURRENT_TIMESTAMP",
    }
}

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
) -> Result<(), sqlx::Error> {
    let kind = pool.kind();
    let mut tx = pool.pool().begin().await?;
    sqlx::query(&sql(kind, "DELETE FROM note_transfers WHERE note_id = ?"))
        .bind(note_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query(&sql(
        kind,
        "INSERT INTO note_transfers (note_id, sender_id, recipient_id) VALUES (?, ?, ?)",
    ))
    .bind(note_id)
    .bind(sender_id)
    .bind(recipient_id)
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
) -> Result<HashMap<i64, String>, sqlx::Error> {
    let rows = sqlx::query(&sql(
        pool.kind(),
        "SELECT t.note_id AS note_id, u.nickname AS nickname
         FROM note_transfers t
         JOIN notes n ON n.id = t.note_id
         JOIN users u ON u.id = t.recipient_id
         WHERE n.workspace_id = ? AND n.deleted_at IS NULL",
    ))
    .bind(workspace_id)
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
) -> Result<Vec<IncomingNoteTransfer>, sqlx::Error> {
    let rows = sqlx::query(&sql(
        pool.kind(),
        "SELECT t.id AS id, n.title AS note_title, w.slug AS workspace_slug,
                w.title AS workspace_title, u.nickname AS sender, t.created_at AS created_at
         FROM note_transfers t
         JOIN notes n ON n.id = t.note_id
         JOIN workspaces w ON w.id = n.workspace_id
         JOIN users u ON u.id = t.sender_id
         WHERE t.recipient_id = ? AND n.deleted_at IS NULL
         ORDER BY t.id DESC",
    ))
    .bind(recipient_id)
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
) -> Result<Option<NoteTransferRecord>, sqlx::Error> {
    let row = sqlx::query(&sql(
        pool.kind(),
        "SELECT t.id AS id, n.slug AS note_slug, w.id AS workspace_id, w.slug AS workspace_slug
         FROM note_transfers t
         JOIN notes n ON n.id = t.note_id
         JOIN workspaces w ON w.id = n.workspace_id
         WHERE t.id = ? AND t.recipient_id = ? AND n.deleted_at IS NULL",
    ))
    .bind(transfer_id)
    .bind(recipient_id)
    .fetch_optional(pool.pool())
    .await?;
    row.map(|row| {
        Ok(NoteTransferRecord {
            id: row.try_get("id")?,
            note_slug: crate::row_decode::text(&row, "note_slug")?,
            workspace_id: row.try_get("workspace_id")?,
            workspace_slug: crate::row_decode::text(&row, "workspace_slug")?,
        })
    })
    .transpose()
}

/// Workspaces the user owns or may write to through an explicit share.
pub async fn list_transfer_destinations(
    pool: &Database,
    user_id: i64,
) -> Result<Vec<TransferDestination>, sqlx::Error> {
    let (owned, shared) = match pool.kind() {
        DatabaseKind::Postgres => ("CAST(1 AS BIGINT)", "CAST(0 AS BIGINT)"),
        DatabaseKind::MySql => ("CAST(1 AS SIGNED)", "CAST(0 AS SIGNED)"),
        DatabaseKind::Sqlite => ("1", "0"),
    };
    let rows = sqlx::query(&sql(
        pool.kind(),
        &format!(
            "SELECT w.slug AS slug, w.title AS title, {owned} AS owned
             FROM user_workspaces uw JOIN workspaces w ON w.id = uw.workspace_id
             WHERE uw.user_id = ?
             UNION
             SELECT w.slug AS slug, w.title AS title, {shared} AS owned
             FROM resource_permissions rp JOIN workspaces w ON w.slug = rp.resource_slug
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

/// Moves the note (with its history, files and public page) into another workspace,
/// hands its ownership to the recipient and closes the transfer.
#[allow(clippy::too_many_arguments)]
pub async fn move_note_to_workspace(
    pool: &Database,
    transfer_id: i64,
    note_id: i64,
    source_workspace_id: i64,
    target_workspace_id: i64,
    new_slug: &str,
    recipient_id: i64,
    recipient_nickname: &str,
) -> Result<bool, sqlx::Error> {
    let kind = pool.kind();
    let now = now_expression(kind);
    let mut tx = pool.pool().begin().await?;
    let moved = sqlx::query(&sql(
        kind,
        &format!(
            "UPDATE notes SET workspace_id = ?, slug = ?, created_by = ?, created_by_guest_id = NULL,
                    updated_at = {now}
             WHERE id = ? AND workspace_id = ? AND deleted_at IS NULL"
        ),
    ))
    .bind(target_workspace_id)
    .bind(new_slug)
    .bind(recipient_nickname)
    .bind(note_id)
    .bind(source_workspace_id)
    .execute(&mut *tx)
    .await?;
    if moved.rows_affected() == 0 {
        tx.rollback().await?;
        return Ok(false);
    }
    // Other people's favorites would point into a workspace they may not be able to open.
    sqlx::query(&sql(
        kind,
        "DELETE FROM user_note_favorites WHERE note_id = ? AND user_id <> ?",
    ))
    .bind(note_id)
    .bind(recipient_id)
    .execute(&mut *tx)
    .await?;
    sqlx::query(&sql(kind, "DELETE FROM note_transfers WHERE id = ?"))
        .bind(transfer_id)
        .execute(&mut *tx)
        .await?;
    for workspace_id in [source_workspace_id, target_workspace_id] {
        sqlx::query(&sql(
            kind,
            &format!("UPDATE workspaces SET updated_at = {now} WHERE id = ?"),
        ))
        .bind(workspace_id)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(true)
}

/// Moves a note (with its history, files, favorites and public page) into another workspace.
pub async fn move_note_between_workspaces(
    pool: &Database,
    note_id: i64,
    source_workspace_id: i64,
    target_workspace_id: i64,
    new_slug: &str,
) -> Result<bool, sqlx::Error> {
    let kind = pool.kind();
    let now = now_expression(kind);
    let mut tx = pool.pool().begin().await?;
    let moved = sqlx::query(&sql(
        kind,
        &format!(
            "UPDATE notes SET workspace_id = ?, slug = ?, updated_at = {now}
             WHERE id = ? AND workspace_id = ? AND deleted_at IS NULL"
        ),
    ))
    .bind(target_workspace_id)
    .bind(new_slug)
    .bind(note_id)
    .bind(source_workspace_id)
    .execute(&mut *tx)
    .await?;
    if moved.rows_affected() == 0 {
        tx.rollback().await?;
        return Ok(false);
    }
    for workspace_id in [source_workspace_id, target_workspace_id] {
        sqlx::query(&sql(
            kind,
            &format!("UPDATE workspaces SET updated_at = {now} WHERE id = ?"),
        ))
        .bind(workspace_id)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(true)
}

/// Deletes a pad row created for an accepted transfer that could not be completed.
pub async fn delete_pad_by_id(pool: &Database, pad_id: i64) -> Result<(), sqlx::Error> {
    sqlx::query(&sql(pool.kind(), "DELETE FROM pads WHERE id = ?"))
        .bind(pad_id)
        .execute(pool.pool())
        .await?;
    Ok(())
}

/// Assigns an existing file token to a pad so links copied from a note keep working.
pub async fn set_pad_file_token(
    pool: &Database,
    pad_id: i64,
    token: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query(&sql(
        pool.kind(),
        "UPDATE pads SET file_token = ? WHERE id = ? AND file_token IS NULL",
    ))
    .bind(token)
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
