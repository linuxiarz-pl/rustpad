/*
 * Copyright (C) 2026 Mateusz Gruszczyński @linuxiarz.pl
 * Source-Available Code / Dual-Licensed.
 *
 * Free for non-commercial and evaluation use under terms of BSL/GPLv3.
 * Commercial or production use requires a valid paid license.
 * See LICENSE file in repository root for details.
 */

//! Keeps revision history from growing with every keystroke pause.

use super::*;

#[derive(Debug, Clone, Copy)]
pub enum RevisionTable {
    Note,
    Pad,
}

impl RevisionTable {
    fn names(self) -> (&'static str, &'static str) {
        match self {
            Self::Note => ("note_revisions", "note_id"),
            Self::Pad => ("revisions", "pad_id"),
        }
    }
}

/// Called after a live edit was saved as `revision_id`. Removes the revision just
/// before it when that one is an intermediate state of the same editing burst:
/// saved by the same browser session within `window_seconds`, and also within
/// `window_seconds` of the revision kept before it. Older history, restored
/// versions and revisions of other people are never removed.
pub async fn merge_recent_revision(
    pool: &Database,
    table: RevisionTable,
    document_id: i64,
    revision_id: i64,
    collaboration_client_id: &str,
    window_seconds: i64,
) -> Result<bool, sqlx::Error> {
    if window_seconds <= 0 {
        return Ok(false);
    }
    let (table, document_column) = table.names();
    let rows = sqlx::query(&sql(
        pool.kind(),
        &format!(
            "SELECT id, collaboration_client_id, created_at FROM {table}
             WHERE {document_column} = ? AND id <= ? ORDER BY id DESC LIMIT 3"
        ),
    ))
    .bind(document_id)
    .bind(revision_id)
    .fetch_all(pool.pool())
    .await?;
    let [current, previous, kept] = rows.as_slice() else {
        return Ok(false);
    };
    let created = |row: &AnyRow| -> Result<Option<DateTime<Utc>>, sqlx::Error> {
        let value = normalize_timestamp(&crate::row_decode::text(row, "created_at")?);
        Ok(DateTime::parse_from_rfc3339(&value)
            .ok()
            .map(|value| value.with_timezone(&Utc)))
    };
    let (Some(current_at), Some(previous_at), Some(kept_at)) =
        (created(current)?, created(previous)?, created(kept)?)
    else {
        return Ok(false);
    };
    let window = chrono::Duration::seconds(window_seconds);
    let same_session = crate::row_decode::optional_text(previous, "collaboration_client_id")?
        .is_some_and(|client_id| client_id == collaboration_client_id);
    if !same_session || current_at - previous_at >= window || previous_at - kept_at >= window {
        return Ok(false);
    }
    let removed = sqlx::query(&sql(
        pool.kind(),
        &format!("DELETE FROM {table} WHERE id = ?"),
    ))
    .bind(previous.try_get::<i64, _>("id")?)
    .execute(pool.pool())
    .await?;
    Ok(removed.rows_affected() == 1)
}

/// Deletes revisions older than `days`; the newest one of every document stays.
pub async fn delete_old_revisions(pool: &Database, days: i64) -> Result<u64, sqlx::Error> {
    let cutoff = timestamp_cutoff(days);
    let mut deleted = 0;
    for table in [RevisionTable::Note, RevisionTable::Pad] {
        let (table, document_column) = table.names();
        deleted += sqlx::query(&sql(
            pool.kind(),
            &format!(
                "DELETE FROM {table} WHERE created_at < ? AND id NOT IN (
                    SELECT id FROM (
                        SELECT MAX(id) AS id FROM {table} GROUP BY {document_column}
                    ) newest
                 )"
            ),
        ))
        .bind(&cutoff)
        .execute(pool.pool())
        .await?
        .rows_affected();
    }
    Ok(deleted)
}

/// A point in the past in the layout of the databases' CURRENT_TIMESTAMP text,
/// because these columns are compared as text.
pub fn timestamp_cutoff(days: i64) -> String {
    (Utc::now() - chrono::Duration::days(days))
        .format("%Y-%m-%d %H:%M:%S")
        .to_string()
}
