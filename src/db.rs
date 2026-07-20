use argon2::{
    password_hash::SaltString, Argon2, PasswordHash, PasswordHasher, PasswordVerifier,
};
use chrono::{DateTime, Utc};
use rand_core::{OsRng, RngCore};
use serde::Serialize;
use sqlx::{FromRow, SqlitePool};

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

pub async fn find_workspace(pool: &SqlitePool, slug: &str) -> Result<Option<Workspace>, sqlx::Error> {
    sqlx::query_as::<_, Workspace>(
        "SELECT id, slug, title, password_hash, created_at, updated_at FROM workspaces WHERE slug = ?",
    )
    .bind(slug)
    .fetch_optional(pool)
    .await
}

pub async fn create_workspace(
    pool: &SqlitePool,
    slug: &str,
    title: &str,
    password: Option<&str>,
) -> Result<Workspace, sqlx::Error> {
    let password_hash = password.filter(|value| !value.is_empty()).map(hash_password);
    let result = sqlx::query(
        "INSERT INTO workspaces (slug, title, password_hash) VALUES (?, ?, ?)",
    )
    .bind(slug)
    .bind(title)
    .bind(password_hash)
    .execute(pool)
    .await?;

    sqlx::query_as::<_, Workspace>(
        "SELECT id, slug, title, password_hash, created_at, updated_at FROM workspaces WHERE id = ?",
    )
    .bind(result.last_insert_rowid())
    .fetch_one(pool)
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

pub async fn list_notes(pool: &SqlitePool, workspace_id: i64) -> Result<Vec<Note>, sqlx::Error> {
    sqlx::query_as::<_, Note>(
        "SELECT id, workspace_id, slug, title, content, created_at, updated_at, owner_map FROM notes WHERE workspace_id = ? ORDER BY updated_at DESC, id DESC",
    )
    .bind(workspace_id)
    .fetch_all(pool)
    .await
}

pub async fn find_note(
    pool: &SqlitePool,
    workspace_id: i64,
    slug: &str,
) -> Result<Option<Note>, sqlx::Error> {
    sqlx::query_as::<_, Note>(
        "SELECT id, workspace_id, slug, title, content, created_at, updated_at, owner_map FROM notes WHERE workspace_id = ? AND slug = ?",
    )
    .bind(workspace_id)
    .bind(slug)
    .fetch_optional(pool)
    .await
}

pub async fn create_note(
    pool: &SqlitePool,
    workspace_id: i64,
    slug: &str,
    title: &str,
) -> Result<Note, sqlx::Error> {
    let result = sqlx::query(
        "INSERT INTO notes (workspace_id, slug, title) VALUES (?, ?, ?)",
    )
    .bind(workspace_id)
    .bind(slug)
    .bind(title)
    .execute(pool)
    .await?;

    sqlx::query_as::<_, Note>(
        "SELECT id, workspace_id, slug, title, content, created_at, updated_at, owner_map FROM notes WHERE id = ?",
    )
    .bind(result.last_insert_rowid())
    .fetch_one(pool)
    .await
}

pub async fn save_revision(
    pool: &SqlitePool,
    note_id: i64,
    workspace_id: i64,
    content: &str,
    author: Option<&str>,
    owner_map: &str,
) -> Result<(i64, String), sqlx::Error> {
    let mut tx = pool.begin().await?;
    sqlx::query("UPDATE notes SET content = ?, owner_map = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
        .bind(content)
        .bind(owner_map)
        .bind(note_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("UPDATE workspaces SET updated_at = CURRENT_TIMESTAMP WHERE id = ?")
        .bind(workspace_id)
        .execute(&mut *tx)
        .await?;
    let result = sqlx::query("INSERT INTO note_revisions (note_id, content, author, owner_map) VALUES (?, ?, ?, ?)")
        .bind(note_id)
        .bind(content)
        .bind(author)
        .bind(owner_map)
        .execute(&mut *tx)
        .await?;
    let updated_at: String = sqlx::query_scalar("SELECT updated_at FROM notes WHERE id = ?")
        .bind(note_id)
        .fetch_one(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok((result.last_insert_rowid(), updated_at))
}

pub async fn list_revisions(pool: &SqlitePool, note_id: i64) -> Result<Vec<Revision>, sqlx::Error> {
    sqlx::query_as::<_, Revision>(
        "SELECT id, content, created_at, author, owner_map FROM note_revisions WHERE note_id = ? ORDER BY id DESC LIMIT 100",
    )
    .bind(note_id)
    .fetch_all(pool)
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
    DateTime::parse_from_rfc3339(value)
        .map(|dt| dt.with_timezone(&Utc).to_rfc3339())
        .unwrap_or_else(|_| value.replace(' ', "T") + "Z")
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

pub async fn find_pad(pool: &SqlitePool, slug: &str) -> Result<Option<Pad>, sqlx::Error> {
    sqlx::query_as::<_, Pad>(
        "SELECT id, slug, title, content, password_hash, created_at, updated_at, owner_map FROM pads WHERE slug = ?",
    )
    .bind(slug)
    .fetch_optional(pool)
    .await
}

pub async fn create_pad(
    pool: &SqlitePool,
    slug: &str,
    title: &str,
    password: Option<&str>,
) -> Result<Pad, sqlx::Error> {
    let password_hash = password.filter(|value| !value.is_empty()).map(hash_password);
    let result = sqlx::query(
        "INSERT INTO pads (slug, title, password_hash) VALUES (?, ?, ?)",
    )
    .bind(slug)
    .bind(title)
    .bind(password_hash)
    .execute(pool)
    .await?;

    sqlx::query_as::<_, Pad>(
        "SELECT id, slug, title, content, password_hash, created_at, updated_at, owner_map FROM pads WHERE id = ?",
    )
    .bind(result.last_insert_rowid())
    .fetch_one(pool)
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
    pool: &SqlitePool,
    pad_id: i64,
    content: &str,
    author: Option<&str>,
    owner_map: &str,
) -> Result<(i64, String), sqlx::Error> {
    let mut tx = pool.begin().await?;
    sqlx::query("UPDATE pads SET content = ?, owner_map = ?, updated_at = CURRENT_TIMESTAMP WHERE id = ?")
        .bind(content)
        .bind(owner_map)
        .bind(pad_id)
        .execute(&mut *tx)
        .await?;
    let result = sqlx::query("INSERT INTO revisions (pad_id, content, author, owner_map) VALUES (?, ?, ?, ?)")
        .bind(pad_id)
        .bind(content)
        .bind(author)
        .bind(owner_map)
        .execute(&mut *tx)
        .await?;
    let updated_at: String = sqlx::query_scalar("SELECT updated_at FROM pads WHERE id = ?")
        .bind(pad_id)
        .fetch_one(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok((result.last_insert_rowid(), updated_at))
}

pub async fn list_pad_revisions(
    pool: &SqlitePool,
    pad_id: i64,
) -> Result<Vec<Revision>, sqlx::Error> {
    sqlx::query_as::<_, Revision>(
        "SELECT id, content, created_at, author, owner_map FROM revisions WHERE pad_id = ? ORDER BY id DESC LIMIT 100",
    )
    .bind(pad_id)
    .fetch_all(pool)
    .await
}

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct PublishedPage {
    pub token: String,
    pub title: String,
    pub content: String,
    pub updated_at: String,
}

pub async fn publish_pad(pool: &SqlitePool, pad_id: i64) -> Result<String, sqlx::Error> {
    if let Some(token) = sqlx::query_scalar::<_, String>("SELECT token FROM published_pages WHERE pad_id = ?")
        .bind(pad_id)
        .fetch_optional(pool)
        .await?
    {
        return Ok(token);
    }
    let token = random_suffix(18);
    sqlx::query("INSERT INTO published_pages (token, pad_id) VALUES (?, ?)")
        .bind(&token)
        .bind(pad_id)
        .execute(pool)
        .await?;
    Ok(token)
}

pub async fn publish_note(pool: &SqlitePool, note_id: i64) -> Result<String, sqlx::Error> {
    if let Some(token) = sqlx::query_scalar::<_, String>("SELECT token FROM published_pages WHERE note_id = ?")
        .bind(note_id)
        .fetch_optional(pool)
        .await?
    {
        return Ok(token);
    }
    let token = random_suffix(18);
    sqlx::query("INSERT INTO published_pages (token, note_id) VALUES (?, ?)")
        .bind(&token)
        .bind(note_id)
        .execute(pool)
        .await?;
    Ok(token)
}

pub async fn find_published_page(pool: &SqlitePool, token: &str) -> Result<Option<PublishedPage>, sqlx::Error> {
    sqlx::query_as::<_, PublishedPage>(
        "SELECT pp.token, COALESCE(p.title, n.title) AS title, COALESCE(p.content, n.content) AS content, COALESCE(p.updated_at, n.updated_at) AS updated_at FROM published_pages pp LEFT JOIN pads p ON p.id = pp.pad_id LEFT JOIN notes n ON n.id = pp.note_id WHERE pp.token = ?",
    )
    .bind(token)
    .fetch_optional(pool)
    .await
}

pub async fn pad_file_token(pool: &SqlitePool, pad_id: i64) -> Result<String, sqlx::Error> {
    if let Some(token) = sqlx::query_scalar::<_, Option<String>>("SELECT file_token FROM pads WHERE id = ?")
        .bind(pad_id)
        .fetch_one(pool)
        .await?
    {
        return Ok(token);
    }

    let token = format!("p_{}", random_suffix(24));
    sqlx::query("UPDATE pads SET file_token = ? WHERE id = ? AND file_token IS NULL")
        .bind(&token)
        .bind(pad_id)
        .execute(pool)
        .await?;

    sqlx::query_scalar::<_, String>("SELECT file_token FROM pads WHERE id = ?")
        .bind(pad_id)
        .fetch_one(pool)
        .await
}

pub async fn note_file_token(pool: &SqlitePool, note_id: i64) -> Result<String, sqlx::Error> {
    if let Some(token) = sqlx::query_scalar::<_, Option<String>>("SELECT file_token FROM notes WHERE id = ?")
        .bind(note_id)
        .fetch_one(pool)
        .await?
    {
        return Ok(token);
    }

    let token = format!("n_{}", random_suffix(24));
    sqlx::query("UPDATE notes SET file_token = ? WHERE id = ? AND file_token IS NULL")
        .bind(&token)
        .bind(note_id)
        .execute(pool)
        .await?;

    sqlx::query_scalar::<_, String>("SELECT file_token FROM notes WHERE id = ?")
        .bind(note_id)
        .fetch_one(pool)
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

pub async fn find_file_owner(pool: &SqlitePool, token: &str) -> Result<Option<FileOwner>, sqlx::Error> {
    if let Some(id) = sqlx::query_scalar::<_, i64>("SELECT id FROM pads WHERE file_token = ?")
        .bind(token)
        .fetch_optional(pool)
        .await?
    {
        return Ok(Some(FileOwner { kind: FileOwnerKind::Pad, id }));
    }
    if let Some(id) = sqlx::query_scalar::<_, i64>("SELECT id FROM notes WHERE file_token = ?")
        .bind(token)
        .fetch_optional(pool)
        .await?
    {
        return Ok(Some(FileOwner { kind: FileOwnerKind::Note, id }));
    }
    Ok(None)
}
