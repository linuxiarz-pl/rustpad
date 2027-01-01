/*
 * Copyright (C) 2026 Mateusz Gruszczyński @linuxiarz.pl
 * Source-Available Code / Dual-Licensed.
 *
 * Free for non-commercial and evaluation use under terms of BSL/GPLv3.
 * Commercial or production use requires a valid paid license.
 * See LICENSE file in repository root for details.
 */

use crate::{
    database::{Database, DatabaseKind},
    queries,
};
use argon2::{Argon2, PasswordHash, PasswordHasher, PasswordVerifier, password_hash::SaltString};
use chrono::{DateTime, NaiveDateTime, Utc};
use rand_core::{OsRng, RngCore};
use serde::Serialize;
use sqlx::FromRow;
use sqlx::{Any, Row, Transaction, any::AnyRow};

mod editor_preferences;
mod files;
mod history;
mod note_transfers;
mod public_pages;
mod storage_usage;

pub use editor_preferences::*;
pub use files::*;
pub use history::*;
pub use note_transfers::*;
pub use public_pages::*;
pub use storage_usage::*;

/// Rewrites `?` placeholders into `$1..$n` for PostgreSQL.
pub(crate) fn sql(kind: DatabaseKind, query: &str) -> String {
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

async fn inserted_id(
    kind: DatabaseKind,
    tx: &mut Transaction<'_, Any>,
    table: &str,
) -> Result<i64, sqlx::Error> {
    let query = match kind {
        DatabaseKind::Sqlite => queries::get(kind, queries::SQLITE_LAST_INSERT_ID),
        DatabaseKind::MySql => queries::get(kind, queries::MYSQL_LAST_INSERT_ID),
        DatabaseKind::Postgres => match table {
            "note_revisions" => queries::get(kind, queries::POSTGRES_NOTE_REVISION_LAST_INSERT_ID),
            "revisions" => queries::get(kind, queries::POSTGRES_PAD_REVISION_LAST_INSERT_ID),
            _ => unreachable!("unsupported identity table"),
        },
    };
    sqlx::query_scalar(query).fetch_one(&mut **tx).await
}

#[derive(Debug, Clone)]
pub struct Workspace {
    pub id: i64,
    pub slug: String,
    pub title: String,
    pub password_hash: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    pub is_private: i64,
    pub archive_deleted_notes: i64,
    pub created_by_guest_id: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Note {
    pub id: i64,
    #[serde(skip_serializing)]
    pub _workspace_id: i64,
    pub slug: String,
    pub title: String,
    #[serde(skip_serializing)]
    pub content: String,
    pub created_at: String,
    pub updated_at: String,
    pub owner_map: String,
    pub protected: bool,
    pub created_by: Option<String>,
    #[serde(skip_serializing)]
    pub created_by_guest_id: Option<String>,
    #[serde(skip_serializing)]
    pub created_by_user_id: Option<i64>,
}

/// The displayed name, and the account or browser that owns the note.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoteCreator<'a> {
    pub name: Option<&'a str>,
    pub user_id: Option<i64>,
    pub guest_id: Option<&'a str>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ArchivedNote {
    pub slug: String,
    pub title: String,
    pub created_at: String,
    pub updated_at: String,
    pub deleted_at: String,
    pub protected: bool,
    pub created_by: Option<String>,
}

#[derive(Debug, Clone)]
pub struct CollaborationSnapshot {
    pub content: String,
    pub owner_map: String,
    pub revision_id: i64,
}

#[derive(Debug, Clone, FromRow)]
struct SqliteNote {
    id: i64,
    workspace_id: i64,
    slug: String,
    title: String,
    content: String,
    created_at: String,
    updated_at: String,
    owner_map: String,
    protected: i64,
    created_by: Option<String>,
    created_by_guest_id: Option<String>,
    created_by_user_id: Option<i64>,
}

impl From<SqliteNote> for Note {
    fn from(value: SqliteNote) -> Self {
        Self {
            id: value.id,
            _workspace_id: value.workspace_id,
            slug: value.slug,
            title: value.title,
            content: value.content,
            created_at: value.created_at,
            updated_at: value.updated_at,
            owner_map: value.owner_map,
            protected: value.protected != 0,
            created_by: value.created_by,
            created_by_guest_id: value.created_by_guest_id,
            created_by_user_id: value.created_by_user_id,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct Revision {
    pub id: i64,
    pub content: String,
    pub created_at: String,
    pub author: Option<String>,
    pub owner_map: String,
}

#[derive(Debug, Clone)]
pub struct NoteStats {
    pub note_id: i64,
    pub participant_count: i64,
    pub file_count: i64,
    pub file_size_bytes: i64,
    pub revision_count: i64,
}

pub async fn find_workspace(pool: &Database, slug: &str) -> Result<Option<Workspace>, sqlx::Error> {
    sqlx::query_as::<_, Workspace>(queries::get(pool.kind(), queries::Q001))
        .bind(slug)
        .fetch_optional(pool.pool())
        .await
}

pub async fn create_workspace(
    pool: &Database,
    slug: &str,
    title: &str,
    password_hash: Option<&str>,
    created_by_guest_id: Option<&str>,
) -> Result<Workspace, sqlx::Error> {
    sqlx::query(queries::get(pool.kind(), queries::Q002))
        .bind(slug)
        .bind(title)
        .bind(password_hash)
        .bind(created_by_guest_id)
        .execute(pool.pool())
        .await?;

    sqlx::query_as::<_, Workspace>(queries::get(pool.kind(), queries::Q001))
        .bind(slug)
        .fetch_one(pool.pool())
        .await
}

pub async fn set_workspace_password(
    pool: &Database,
    slug: &str,
    password_hash: Option<&str>,
) -> Result<(), sqlx::Error> {
    sqlx::query(queries::get(
        pool.kind(),
        queries::USER_SET_WORKSPACE_PASSWORD,
    ))
    .bind(password_hash)
    .bind(slug)
    .execute(pool.pool())
    .await?;
    Ok(())
}

pub async fn set_workspace_archive_deleted_notes(
    pool: &Database,
    workspace_id: i64,
    enabled: bool,
) -> Result<(), sqlx::Error> {
    sqlx::query(queries::get(
        pool.kind(),
        queries::WORKSPACE_SET_ARCHIVE_DELETED_NOTES,
    ))
    .bind(enabled)
    .bind(workspace_id)
    .execute(pool.pool())
    .await?;
    Ok(())
}

pub async fn list_notes(pool: &Database, workspace_id: i64) -> Result<Vec<Note>, sqlx::Error> {
    if pool.kind() == DatabaseKind::Sqlite {
        return Ok(
            sqlx::query_as::<_, SqliteNote>(queries::get(pool.kind(), queries::Q003))
                .bind(workspace_id)
                .fetch_all(pool.pool())
                .await?
                .into_iter()
                .map(Note::from)
                .collect(),
        );
    }
    sqlx::query_as::<_, Note>(queries::get(pool.kind(), queries::Q003))
        .bind(workspace_id)
        .fetch_all(pool.pool())
        .await
}

pub async fn list_note_stats(
    pool: &Database,
    workspace_id: i64,
) -> Result<Vec<NoteStats>, sqlx::Error> {
    let placeholder = match pool.kind() {
        DatabaseKind::Postgres => "$1",
        DatabaseKind::Sqlite | DatabaseKind::MySql => "?",
    };
    // PostgreSQL and MySQL promote SUM(BIGINT) to database-specific decimal
    // types. sqlx::Any cannot decode those types, so normalize the aggregate
    // to a signed 64-bit integer before reading it.
    let file_size_sum = match pool.kind() {
        DatabaseKind::Postgres => "COALESCE(SUM(f.size_bytes), 0)::BIGINT",
        DatabaseKind::MySql => "CAST(COALESCE(SUM(f.size_bytes), 0) AS SIGNED)",
        DatabaseKind::Sqlite => "COALESCE(SUM(f.size_bytes), 0)",
    };
    let query = format!(
        "SELECT n.id AS note_id, \
         ((SELECT COUNT(DISTINCT r.author) FROM note_revisions r \
          WHERE r.note_id = n.id AND r.author IS NOT NULL AND TRIM(r.author) <> '') + \
          CASE WHEN n.created_by IS NOT NULL AND TRIM(n.created_by) <> '' AND NOT EXISTS (\
            SELECT 1 FROM note_revisions r WHERE r.note_id = n.id AND r.author = n.created_by\
          ) THEN 1 ELSE 0 END) AS participant_count, \
         (SELECT COUNT(*) FROM note_files f WHERE f.note_id = n.id) AS file_count, \
         (SELECT {file_size_sum} FROM note_files f WHERE f.note_id = n.id) AS file_size_bytes, \
         (SELECT COUNT(*) FROM note_revisions r WHERE r.note_id = n.id) AS revision_count \
         FROM notes n WHERE n.workspace_id = {placeholder} AND n.deleted_at IS NULL"
    );

    let rows = sqlx::query(&query)
        .bind(workspace_id)
        .fetch_all(pool.pool())
        .await?;

    rows.into_iter()
        .map(|row| {
            Ok(NoteStats {
                note_id: row.try_get("note_id")?,
                participant_count: row.try_get("participant_count")?,
                file_count: row.try_get("file_count")?,
                file_size_bytes: row.try_get("file_size_bytes")?,
                revision_count: row.try_get("revision_count")?,
            })
        })
        .collect()
}

pub async fn find_note(
    pool: &Database,
    workspace_id: i64,
    slug: &str,
) -> Result<Option<Note>, sqlx::Error> {
    if pool.kind() == DatabaseKind::Sqlite {
        return Ok(
            sqlx::query_as::<_, SqliteNote>(queries::get(pool.kind(), queries::Q004))
                .bind(workspace_id)
                .bind(slug)
                .fetch_optional(pool.pool())
                .await?
                .map(Note::from),
        );
    }
    sqlx::query_as::<_, Note>(queries::get(pool.kind(), queries::Q004))
        .bind(workspace_id)
        .bind(slug)
        .fetch_optional(pool.pool())
        .await
}

pub async fn note_slug_exists_any(
    pool: &Database,
    workspace_id: i64,
    slug: &str,
) -> Result<bool, sqlx::Error> {
    let count: i64 = sqlx::query_scalar(queries::get(pool.kind(), queries::NOTE_SLUG_EXISTS_ANY))
        .bind(workspace_id)
        .bind(slug)
        .fetch_one(pool.pool())
        .await?;
    Ok(count > 0)
}

pub async fn archive_note(pool: &Database, note_id: i64) -> Result<(), sqlx::Error> {
    sqlx::query(queries::get(pool.kind(), queries::NOTE_ARCHIVE))
        .bind(note_id)
        .execute(pool.pool())
        .await?;
    Ok(())
}

/// Return notes that were soft-deleted from a workspace, newest first.
pub async fn list_archived_notes(
    pool: &Database,
    workspace_id: i64,
) -> Result<Vec<ArchivedNote>, sqlx::Error> {
    let query = match pool.kind() {
        DatabaseKind::Sqlite => {
            r#"SELECT slug, title, created_at, updated_at, deleted_at, protected, created_by
               FROM notes
               WHERE workspace_id = ? AND deleted_at IS NOT NULL
               ORDER BY deleted_at DESC, id DESC"#
        }
        DatabaseKind::Postgres => {
            r#"SELECT slug, title, created_at, updated_at, deleted_at,
                      CAST(CASE WHEN protected THEN 1 ELSE 0 END AS BIGINT) AS protected, created_by
               FROM notes
               WHERE workspace_id = $1 AND deleted_at IS NOT NULL
               ORDER BY deleted_at DESC, id DESC"#
        }
        DatabaseKind::MySql => {
            r#"SELECT CAST(slug AS CHAR CHARACTER SET utf8mb4) AS slug,
                      CAST(title AS CHAR CHARACTER SET utf8mb4) AS title, created_at, updated_at, deleted_at,
                      CAST(CASE WHEN protected THEN 1 ELSE 0 END AS SIGNED) AS protected,
                      CAST(created_by AS CHAR CHARACTER SET utf8mb4) AS created_by
               FROM notes
               WHERE workspace_id = ? AND deleted_at IS NOT NULL
               ORDER BY deleted_at DESC, id DESC"#
        }
    };
    let rows = sqlx::query(query)
        .bind(workspace_id)
        .fetch_all(pool.pool())
        .await?;
    rows.into_iter()
        .map(|row| {
            Ok(ArchivedNote {
                slug: crate::row_decode::text(&row, "slug")?,
                title: crate::row_decode::text(&row, "title")?,
                created_at: crate::row_decode::text(&row, "created_at")?,
                updated_at: crate::row_decode::text(&row, "updated_at")?,
                deleted_at: crate::row_decode::text(&row, "deleted_at")?,
                protected: row.try_get::<i64, _>("protected")? != 0,
                created_by: crate::row_decode::optional_text(&row, "created_by")?,
            })
        })
        .collect()
}

/// Return the id of a soft-deleted (archived) note, if it exists.
pub async fn find_archived_note_id(
    pool: &Database,
    workspace_id: i64,
    slug: &str,
) -> Result<Option<i64>, sqlx::Error> {
    let query = match pool.kind() {
        DatabaseKind::Postgres => {
            r#"SELECT id FROM notes WHERE workspace_id = $1 AND slug = $2 AND deleted_at IS NOT NULL"#
        }
        DatabaseKind::Sqlite | DatabaseKind::MySql => {
            r#"SELECT id FROM notes WHERE workspace_id = ? AND slug = ? AND deleted_at IS NOT NULL"#
        }
    };
    sqlx::query_scalar::<_, i64>(query)
        .bind(workspace_id)
        .bind(slug)
        .fetch_optional(pool.pool())
        .await
}

/// Restore a soft-deleted note. Returns false when the archived note no longer exists.
pub async fn restore_archived_note(
    pool: &Database,
    workspace_id: i64,
    slug: &str,
) -> Result<bool, sqlx::Error> {
    let query = match pool.kind() {
        DatabaseKind::Postgres => {
            r#"UPDATE notes SET deleted_at = NULL, updated_at = (CURRENT_TIMESTAMP::text)
               WHERE workspace_id = $1 AND slug = $2 AND deleted_at IS NOT NULL"#
        }
        DatabaseKind::Sqlite | DatabaseKind::MySql => {
            r#"UPDATE notes SET deleted_at = NULL, updated_at = CURRENT_TIMESTAMP
               WHERE workspace_id = ? AND slug = ? AND deleted_at IS NOT NULL"#
        }
    };
    let mut tx = pool.pool().begin().await?;
    let result = sqlx::query(query)
        .bind(workspace_id)
        .bind(slug)
        .execute(&mut *tx)
        .await?;
    if result.rows_affected() == 0 {
        tx.rollback().await?;
        return Ok(false);
    }
    sqlx::query(queries::get(pool.kind(), queries::Q007))
        .bind(workspace_id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(true)
}

pub async fn create_note(
    pool: &Database,
    workspace_id: i64,
    slug: &str,
    title: &str,
    protected: bool,
    creator: NoteCreator<'_>,
) -> Result<Note, sqlx::Error> {
    sqlx::query(queries::get(pool.kind(), queries::Q005))
        .bind(workspace_id)
        .bind(slug)
        .bind(title)
        .bind(protected)
        .bind(creator.name)
        .bind(creator.guest_id)
        .bind(creator.user_id)
        .execute(pool.pool())
        .await?;

    find_note(pool, workspace_id, slug)
        .await?
        .ok_or(sqlx::Error::RowNotFound)
}

pub async fn rename_note(
    pool: &Database,
    note_id: i64,
    workspace_id: i64,
    title: &str,
) -> Result<(), sqlx::Error> {
    let (note_query, workspace_query) = match pool.kind() {
        DatabaseKind::Postgres => (
            "UPDATE notes SET title = $1, updated_at = (CURRENT_TIMESTAMP::text) WHERE id = $2",
            "UPDATE workspaces SET updated_at = (CURRENT_TIMESTAMP::text) WHERE id = $1",
        ),
        DatabaseKind::Sqlite | DatabaseKind::MySql => (
            "UPDATE notes SET title = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?",
            "UPDATE workspaces SET updated_at = CURRENT_TIMESTAMP WHERE id = ?",
        ),
    };
    let mut tx = pool.pool().begin().await?;
    sqlx::query(note_query)
        .bind(title)
        .bind(note_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query(workspace_query)
        .bind(workspace_id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(())
}

pub async fn save_revision(
    pool: &Database,
    note_id: i64,
    workspace_id: i64,
    content: &str,
    author: Option<&str>,
    owner_map: &str,
) -> Result<(i64, String), sqlx::Error> {
    let mut tx = pool.pool().begin().await?;
    let updated = sqlx::query(queries::get(pool.kind(), queries::Q006))
        .bind(content)
        .bind(owner_map)
        .bind(note_id)
        .bind(workspace_id)
        .execute(&mut *tx)
        .await?;
    // The note was moved, archived or deleted since the caller loaded it.
    if updated.rows_affected() != 1 {
        return Err(sqlx::Error::RowNotFound);
    }
    sqlx::query(queries::get(pool.kind(), queries::Q007))
        .bind(workspace_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query(queries::get(pool.kind(), queries::Q008))
        .bind(note_id)
        .bind(content)
        .bind(author)
        .bind(owner_map)
        .execute(&mut *tx)
        .await?;
    let revision_id = inserted_id(pool.kind(), &mut tx, "note_revisions").await?;
    let updated_at: String = sqlx::query_scalar(queries::get(pool.kind(), queries::Q009))
        .bind(note_id)
        .fetch_one(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok((revision_id, updated_at))
}

#[allow(clippy::too_many_arguments)]
pub async fn save_collaborative_revision(
    pool: &Database,
    note_id: i64,
    workspace_id: i64,
    content: &str,
    author: Option<&str>,
    owner_map: &str,
    collaboration_client_id: &str,
    collaboration_update_id: i64,
) -> Result<(i64, String), sqlx::Error> {
    let mut tx = pool.pool().begin().await?;
    let updated = sqlx::query(queries::get(pool.kind(), queries::Q006))
        .bind(content)
        .bind(owner_map)
        .bind(note_id)
        .bind(workspace_id)
        .execute(&mut *tx)
        .await?;
    // The note was moved, archived or deleted since the caller loaded it.
    if updated.rows_affected() != 1 {
        return Err(sqlx::Error::RowNotFound);
    }
    sqlx::query(queries::get(pool.kind(), queries::Q007))
        .bind(workspace_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query(queries::get(pool.kind(), queries::Q054))
        .bind(note_id)
        .bind(content)
        .bind(author)
        .bind(owner_map)
        .bind(collaboration_client_id)
        .bind(collaboration_update_id)
        .execute(&mut *tx)
        .await?;
    let revision_id = inserted_id(pool.kind(), &mut tx, "note_revisions").await?;
    let updated_at: String = sqlx::query_scalar(queries::get(pool.kind(), queries::Q009))
        .bind(note_id)
        .fetch_one(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok((revision_id, updated_at))
}

pub async fn latest_note_collaboration_update_id(
    pool: &Database,
    note_id: i64,
    collaboration_client_id: &str,
) -> Result<Option<u64>, sqlx::Error> {
    let update_id = sqlx::query_scalar::<_, Option<i64>>(queries::get(pool.kind(), queries::Q056))
        .bind(note_id)
        .bind(collaboration_client_id)
        .fetch_one(pool.pool())
        .await?;
    Ok(update_id.and_then(|value| u64::try_from(value).ok()))
}

pub async fn note_collaboration_snapshot(
    pool: &Database,
    note_id: i64,
) -> Result<CollaborationSnapshot, sqlx::Error> {
    sqlx::query_as::<_, CollaborationSnapshot>(queries::get(pool.kind(), queries::Q058))
        .bind(note_id)
        .fetch_one(pool.pool())
        .await
}

pub async fn list_revisions(pool: &Database, note_id: i64) -> Result<Vec<Revision>, sqlx::Error> {
    sqlx::query_as::<_, Revision>(queries::get(pool.kind(), queries::Q010))
        .bind(note_id)
        .fetch_all(pool.pool())
        .await
}

pub fn random_suffix(length: usize) -> String {
    const ALPHABET: &[u8] = b"abcdefghjkmnpqrstuvwxyz23456789";
    let mut bytes = vec![0_u8; length];
    let mut rng = OsRng;
    rng.fill_bytes(&mut bytes);
    bytes
        .into_iter()
        .map(|value| ALPHABET[(value as usize) % ALPHABET.len()] as char)
        .collect()
}

/// Slow on purpose; call it through `AppState::password_work`.
pub fn hash_password(password: &str) -> String {
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .expect("Argon2 hashing should succeed")
        .to_string()
}

/// Slow on purpose; call it through `AppState::verify_password`.
pub fn password_matches(hash: &str, password: &str) -> bool {
    PasswordHash::new(hash).is_ok_and(|hash| {
        Argon2::default()
            .verify_password(password.as_bytes(), &hash)
            .is_ok()
    })
}

pub fn normalize_timestamp(value: &str) -> String {
    let value = value.trim();

    if let Ok(timestamp) = DateTime::parse_from_rfc3339(value) {
        return timestamp.with_timezone(&Utc).to_rfc3339();
    }

    // PostgreSQL renders TEXT timestamps as e.g. `2026-07-20 14:32:10.123456+00`.
    // RFC 3339 requires `T` and a colon in the numeric offset.
    let mut postgres = value.replacen(' ', "T", 1);
    if postgres.len() >= 3 {
        let offset_start = postgres.len() - 3;
        let offset = &postgres[offset_start..];
        if (offset.starts_with('+') || offset.starts_with('-'))
            && offset[1..]
                .chars()
                .all(|character| character.is_ascii_digit())
        {
            postgres.push_str(":00");
        }
    }
    if let Ok(timestamp) = DateTime::parse_from_rfc3339(&postgres) {
        return timestamp.with_timezone(&Utc).to_rfc3339();
    }

    for format in ["%Y-%m-%d %H:%M:%S%.f%:z", "%Y-%m-%dT%H:%M:%S%.f%:z"] {
        if let Ok(timestamp) = DateTime::parse_from_str(value, format) {
            return timestamp.with_timezone(&Utc).to_rfc3339();
        }
    }

    for format in ["%Y-%m-%d %H:%M:%S%.f", "%Y-%m-%dT%H:%M:%S%.f"] {
        if let Ok(timestamp) = NaiveDateTime::parse_from_str(value, format) {
            return timestamp.and_utc().to_rfc3339();
        }
    }

    // Existing rows should still be readable even if they were stored without a zone.
    value.to_string()
}

#[derive(Debug, Clone)]
pub struct Pad {
    pub id: i64,
    pub slug: String,
    pub title: String,
    pub content: String,
    pub password_hash: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    pub is_private: i64,
    pub created_by_guest_id: Option<String>,
}

pub async fn find_pad(pool: &Database, slug: &str) -> Result<Option<Pad>, sqlx::Error> {
    sqlx::query_as::<_, Pad>(queries::get(pool.kind(), queries::Q011))
        .bind(slug)
        .fetch_optional(pool.pool())
        .await
}

pub async fn create_pad(
    pool: &Database,
    slug: &str,
    title: &str,
    password_hash: Option<&str>,
    created_by_guest_id: Option<&str>,
) -> Result<Pad, sqlx::Error> {
    sqlx::query(queries::get(pool.kind(), queries::Q012))
        .bind(slug)
        .bind(title)
        .bind(password_hash)
        .bind(created_by_guest_id)
        .execute(pool.pool())
        .await?;

    sqlx::query_as::<_, Pad>(queries::get(pool.kind(), queries::Q011))
        .bind(slug)
        .fetch_one(pool.pool())
        .await
}

pub async fn rename_pad(pool: &Database, pad_id: i64, title: &str) -> Result<(), sqlx::Error> {
    let query = match pool.kind() {
        DatabaseKind::Postgres => {
            "UPDATE pads SET title = $1, updated_at = (CURRENT_TIMESTAMP::text) WHERE id = $2"
        }
        DatabaseKind::Sqlite | DatabaseKind::MySql => {
            "UPDATE pads SET title = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?"
        }
    };
    sqlx::query(query)
        .bind(title)
        .bind(pad_id)
        .execute(pool.pool())
        .await?;
    Ok(())
}

pub async fn set_pad_password(
    pool: &Database,
    slug: &str,
    password_hash: Option<&str>,
) -> Result<(), sqlx::Error> {
    sqlx::query(queries::get(pool.kind(), queries::USER_SET_PAD_PASSWORD))
        .bind(password_hash)
        .bind(slug)
        .execute(pool.pool())
        .await?;
    Ok(())
}

pub async fn save_pad_revision(
    pool: &Database,
    pad_id: i64,
    content: &str,
    author: Option<&str>,
    owner_map: &str,
) -> Result<(i64, String), sqlx::Error> {
    let mut tx = pool.pool().begin().await?;
    sqlx::query(queries::get(pool.kind(), queries::Q013))
        .bind(content)
        .bind(owner_map)
        .bind(pad_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query(queries::get(pool.kind(), queries::Q014))
        .bind(pad_id)
        .bind(content)
        .bind(author)
        .bind(owner_map)
        .execute(&mut *tx)
        .await?;
    let revision_id = inserted_id(pool.kind(), &mut tx, "revisions").await?;
    let updated_at: String = sqlx::query_scalar(queries::get(pool.kind(), queries::Q015))
        .bind(pad_id)
        .fetch_one(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok((revision_id, updated_at))
}

pub async fn save_collaborative_pad_revision(
    pool: &Database,
    pad_id: i64,
    content: &str,
    author: Option<&str>,
    owner_map: &str,
    collaboration_client_id: &str,
    collaboration_update_id: i64,
) -> Result<(i64, String), sqlx::Error> {
    let mut tx = pool.pool().begin().await?;
    sqlx::query(queries::get(pool.kind(), queries::Q013))
        .bind(content)
        .bind(owner_map)
        .bind(pad_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query(queries::get(pool.kind(), queries::Q055))
        .bind(pad_id)
        .bind(content)
        .bind(author)
        .bind(owner_map)
        .bind(collaboration_client_id)
        .bind(collaboration_update_id)
        .execute(&mut *tx)
        .await?;
    let revision_id = inserted_id(pool.kind(), &mut tx, "revisions").await?;
    let updated_at: String = sqlx::query_scalar(queries::get(pool.kind(), queries::Q015))
        .bind(pad_id)
        .fetch_one(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok((revision_id, updated_at))
}

pub async fn latest_pad_collaboration_update_id(
    pool: &Database,
    pad_id: i64,
    collaboration_client_id: &str,
) -> Result<Option<u64>, sqlx::Error> {
    let update_id = sqlx::query_scalar::<_, Option<i64>>(queries::get(pool.kind(), queries::Q057))
        .bind(pad_id)
        .bind(collaboration_client_id)
        .fetch_one(pool.pool())
        .await?;
    Ok(update_id.and_then(|value| u64::try_from(value).ok()))
}

pub async fn pad_collaboration_snapshot(
    pool: &Database,
    pad_id: i64,
) -> Result<CollaborationSnapshot, sqlx::Error> {
    sqlx::query_as::<_, CollaborationSnapshot>(queries::get(pool.kind(), queries::Q059))
        .bind(pad_id)
        .fetch_one(pool.pool())
        .await
}

pub async fn list_pad_revisions(
    pool: &Database,
    pad_id: i64,
) -> Result<Vec<Revision>, sqlx::Error> {
    sqlx::query_as::<_, Revision>(queries::get(pool.kind(), queries::Q016))
        .bind(pad_id)
        .fetch_all(pool.pool())
        .await
}

impl<'r> sqlx::FromRow<'r, AnyRow> for CollaborationSnapshot {
    fn from_row(row: &'r AnyRow) -> Result<Self, sqlx::Error> {
        Ok(Self {
            content: crate::row_decode::text(row, "content")?,
            owner_map: crate::row_decode::text(row, "owner_map")?,
            revision_id: row.try_get("revision_id")?,
        })
    }
}

impl<'r> sqlx::FromRow<'r, AnyRow> for Workspace {
    fn from_row(row: &'r AnyRow) -> Result<Self, sqlx::Error> {
        Ok(Self {
            id: row.try_get("id")?,
            slug: crate::row_decode::text(row, "slug")?,
            title: crate::row_decode::text(row, "title")?,
            password_hash: crate::row_decode::optional_text(row, "password_hash")?,
            created_at: crate::row_decode::text(row, "created_at")?,
            updated_at: crate::row_decode::text(row, "updated_at")?,
            is_private: row.try_get("is_private")?,
            archive_deleted_notes: row.try_get("archive_deleted_notes")?,
            created_by_guest_id: crate::row_decode::optional_text(row, "created_by_guest_id")?,
        })
    }
}
impl<'r> sqlx::FromRow<'r, AnyRow> for Note {
    fn from_row(row: &'r AnyRow) -> Result<Self, sqlx::Error> {
        let protected: i64 = row.try_get("protected")?;
        Ok(Self {
            id: row.try_get("id")?,
            _workspace_id: row.try_get("workspace_id")?,
            slug: crate::row_decode::text(row, "slug")?,
            title: crate::row_decode::text(row, "title")?,
            content: crate::row_decode::text(row, "content")?,
            created_at: crate::row_decode::text(row, "created_at")?,
            updated_at: crate::row_decode::text(row, "updated_at")?,
            owner_map: crate::row_decode::text(row, "owner_map")?,
            protected: protected != 0,
            created_by: crate::row_decode::optional_text(row, "created_by")?,
            created_by_guest_id: crate::row_decode::optional_text(row, "created_by_guest_id")?,
            created_by_user_id: row.try_get("created_by_user_id")?,
        })
    }
}
impl<'r> sqlx::FromRow<'r, AnyRow> for Revision {
    fn from_row(row: &'r AnyRow) -> Result<Self, sqlx::Error> {
        Ok(Self {
            id: row.try_get("id")?,
            content: crate::row_decode::text(row, "content")?,
            created_at: crate::row_decode::text(row, "created_at")?,
            author: crate::row_decode::optional_text(row, "author")?,
            owner_map: crate::row_decode::text(row, "owner_map")?,
        })
    }
}
impl<'r> sqlx::FromRow<'r, AnyRow> for Pad {
    fn from_row(row: &'r AnyRow) -> Result<Self, sqlx::Error> {
        Ok(Self {
            id: row.try_get("id")?,
            slug: crate::row_decode::text(row, "slug")?,
            title: crate::row_decode::text(row, "title")?,
            content: crate::row_decode::text(row, "content")?,
            password_hash: crate::row_decode::optional_text(row, "password_hash")?,
            created_at: crate::row_decode::text(row, "created_at")?,
            updated_at: crate::row_decode::text(row, "updated_at")?,
            is_private: row.try_get("is_private")?,
            created_by_guest_id: crate::row_decode::optional_text(row, "created_by_guest_id")?,
        })
    }
}

#[cfg(test)]
#[path = "../tests/db.rs"]
mod password_verification_tests;
