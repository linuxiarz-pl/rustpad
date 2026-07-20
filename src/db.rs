use argon2::{
    password_hash::SaltString, Argon2, PasswordHash, PasswordHasher, PasswordVerifier,
};
use chrono::{DateTime, NaiveDateTime, Utc};
use rand_core::{OsRng, RngCore};
use serde::Serialize;
use sqlx::FromRow;
use crate::{database::{Database, DatabaseKind}, queries};
use sqlx::{Any, Transaction};


async fn inserted_id(kind: DatabaseKind, tx: &mut Transaction<'_, Any>, table: &str) -> Result<i64, sqlx::Error> {
    let query = match kind {
        DatabaseKind::Sqlite => "SELECT last_insert_rowid()",
        DatabaseKind::MySql => "SELECT LAST_INSERT_ID()",
        DatabaseKind::Postgres => match table {
            "note_revisions" => "SELECT currval(pg_get_serial_sequence('note_revisions', 'id'))",
            "revisions" => "SELECT currval(pg_get_serial_sequence('revisions', 'id'))",
            _ => unreachable!("unsupported identity table"),
        },
    };
    sqlx::query_scalar(query).fetch_one(&mut **tx).await
}

#[derive(Debug, Clone, FromRow)]
pub struct Workspace {
    pub id: i64,
    pub slug: String,
    pub title: String,
    pub password_hash: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct Note {
    pub id: i64,
    #[serde(skip_serializing)]
    pub workspace_id: i64,
    pub slug: String,
    pub title: String,
    #[serde(skip_serializing)]
    pub content: String,
    pub created_at: String,
    pub updated_at: String,
    pub owner_map: String,
}

#[derive(Debug, Serialize, FromRow)]
pub struct Revision {
    pub id: i64,
    pub content: String,
    pub created_at: String,
    pub author: Option<String>,
    pub owner_map: String,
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
    password: Option<&str>,
) -> Result<Workspace, sqlx::Error> {
    let password_hash = password.filter(|value| !value.is_empty()).map(hash_password);
    sqlx::query(queries::get(pool.kind(), queries::Q002))
    .bind(slug)
    .bind(title)
    .bind(password_hash)
    .execute(pool.pool())
    .await?;

    sqlx::query_as::<_, Workspace>(queries::get(pool.kind(), queries::Q001))
    .bind(slug)
    .fetch_one(pool.pool())
    .await
}

pub fn verify_workspace_password(workspace: &Workspace, password: Option<&str>) -> bool {
    match (&workspace.password_hash, password.filter(|value| !value.is_empty())) {
        (None, _) => true,
        (Some(hash), Some(password)) => PasswordHash::new(hash)
            .ok()
            .and_then(|parsed| {
                Argon2::default()
                    .verify_password(password.as_bytes(), &parsed)
                    .ok()
            })
            .is_some(),
        (Some(_), None) => false,
    }
}

pub async fn list_notes(pool: &Database, workspace_id: i64) -> Result<Vec<Note>, sqlx::Error> {
    sqlx::query_as::<_, Note>(queries::get(pool.kind(), queries::Q003))
    .bind(workspace_id)
    .fetch_all(pool.pool())
    .await
}

pub async fn find_note(
    pool: &Database,
    workspace_id: i64,
    slug: &str,
) -> Result<Option<Note>, sqlx::Error> {
    sqlx::query_as::<_, Note>(queries::get(pool.kind(), queries::Q004))
    .bind(workspace_id)
    .bind(slug)
    .fetch_optional(pool.pool())
    .await
}

pub async fn create_note(
    pool: &Database,
    workspace_id: i64,
    slug: &str,
    title: &str,
) -> Result<Note, sqlx::Error> {
    sqlx::query(queries::get(pool.kind(), queries::Q005))
    .bind(workspace_id)
    .bind(slug)
    .bind(title)
    .execute(pool.pool())
    .await?;

    sqlx::query_as::<_, Note>(queries::get(pool.kind(), queries::Q004))
    .bind(workspace_id)
    .bind(slug)
    .fetch_one(pool.pool())
    .await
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
    sqlx::query(queries::get(pool.kind(), queries::Q006))
        .bind(content)
        .bind(owner_map)
        .bind(note_id)
        .execute(&mut *tx)
        .await?;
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

fn hash_password(password: &str) -> String {
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .expect("Argon2 hashing should succeed")
        .to_string()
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
            && offset[1..].chars().all(|character| character.is_ascii_digit())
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

#[derive(Debug, Clone, FromRow)]
pub struct Pad {
    pub id: i64,
    pub slug: String,
    pub title: String,
    pub content: String,
    pub password_hash: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    pub owner_map: String,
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
    password: Option<&str>,
) -> Result<Pad, sqlx::Error> {
    let password_hash = password.filter(|value| !value.is_empty()).map(hash_password);
    sqlx::query(queries::get(pool.kind(), queries::Q012))
    .bind(slug)
    .bind(title)
    .bind(password_hash)
    .execute(pool.pool())
    .await?;

    sqlx::query_as::<_, Pad>(queries::get(pool.kind(), queries::Q011))
    .bind(slug)
    .fetch_one(pool.pool())
    .await
}

pub fn verify_pad_password(pad: &Pad, password: Option<&str>) -> bool {
    match (&pad.password_hash, password.filter(|value| !value.is_empty())) {
        (None, _) => true,
        (Some(hash), Some(password)) => PasswordHash::new(hash)
            .ok()
            .and_then(|parsed| {
                Argon2::default()
                    .verify_password(password.as_bytes(), &parsed)
                    .ok()
            })
            .is_some(),
        (Some(_), None) => false,
    }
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

pub async fn list_pad_revisions(
    pool: &Database,
    pad_id: i64,
) -> Result<Vec<Revision>, sqlx::Error> {
    sqlx::query_as::<_, Revision>(queries::get(pool.kind(), queries::Q016))
    .bind(pad_id)
    .fetch_all(pool.pool())
    .await
}

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct PublishedPage {
    pub token: String,
    pub title: String,
    pub content: String,
    pub updated_at: String,
}

pub async fn publish_pad(pool: &Database, pad_id: i64) -> Result<String, sqlx::Error> {
    if let Some(token) = sqlx::query_scalar::<_, String>(queries::get(pool.kind(), queries::Q017))
        .bind(pad_id)
        .fetch_optional(pool.pool())
        .await?
    {
        return Ok(token);
    }
    let token = random_suffix(18);
    sqlx::query(queries::get(pool.kind(), queries::Q018))
        .bind(&token)
        .bind(pad_id)
        .execute(pool.pool())
        .await?;
    Ok(token)
}

pub async fn publish_note(pool: &Database, note_id: i64) -> Result<String, sqlx::Error> {
    if let Some(token) = sqlx::query_scalar::<_, String>(queries::get(pool.kind(), queries::Q019))
        .bind(note_id)
        .fetch_optional(pool.pool())
        .await?
    {
        return Ok(token);
    }
    let token = random_suffix(18);
    sqlx::query(queries::get(pool.kind(), queries::Q020))
        .bind(&token)
        .bind(note_id)
        .execute(pool.pool())
        .await?;
    Ok(token)
}

pub async fn find_published_page(pool: &Database, token: &str) -> Result<Option<PublishedPage>, sqlx::Error> {
    sqlx::query_as::<_, PublishedPage>(queries::get(pool.kind(), queries::Q021))
    .bind(token)
    .fetch_optional(pool.pool())
    .await
}

pub async fn pad_file_token(pool: &Database, pad_id: i64) -> Result<String, sqlx::Error> {
    if let Some(token) = sqlx::query_scalar::<_, Option<String>>(queries::get(pool.kind(), queries::Q022))
        .bind(pad_id)
        .fetch_one(pool.pool())
        .await?
    {
        return Ok(token);
    }

    let token = format!("p_{}", random_suffix(24));
    sqlx::query(queries::get(pool.kind(), queries::Q023))
        .bind(&token)
        .bind(pad_id)
        .execute(pool.pool())
        .await?;

    sqlx::query_scalar::<_, String>(queries::get(pool.kind(), queries::Q022))
        .bind(pad_id)
        .fetch_one(pool.pool())
        .await
}

pub async fn note_file_token(pool: &Database, note_id: i64) -> Result<String, sqlx::Error> {
    if let Some(token) = sqlx::query_scalar::<_, Option<String>>(queries::get(pool.kind(), queries::Q024))
        .bind(note_id)
        .fetch_one(pool.pool())
        .await?
    {
        return Ok(token);
    }

    let token = format!("n_{}", random_suffix(24));
    sqlx::query(queries::get(pool.kind(), queries::Q025))
        .bind(&token)
        .bind(note_id)
        .execute(pool.pool())
        .await?;

    sqlx::query_scalar::<_, String>(queries::get(pool.kind(), queries::Q024))
        .bind(note_id)
        .fetch_one(pool.pool())
        .await
}


#[derive(Debug, Clone, Copy)]
pub enum FileOwnerKind {
    Pad,
    Note,
}

#[derive(Debug, Clone, Copy)]
pub struct FileOwner {
    pub kind: FileOwnerKind,
    pub id: i64,
}

pub async fn find_file_owner(pool: &Database, token: &str) -> Result<Option<FileOwner>, sqlx::Error> {
    if let Some(id) = sqlx::query_scalar::<_, i64>(queries::get(pool.kind(), queries::Q026))
        .bind(token)
        .fetch_optional(pool.pool())
        .await?
    {
        return Ok(Some(FileOwner { kind: FileOwnerKind::Pad, id }));
    }
    if let Some(id) = sqlx::query_scalar::<_, i64>(queries::get(pool.kind(), queries::Q027))
        .bind(token)
        .fetch_optional(pool.pool())
        .await?
    {
        return Ok(Some(FileOwner { kind: FileOwnerKind::Note, id }));
    }
    Ok(None)
}
