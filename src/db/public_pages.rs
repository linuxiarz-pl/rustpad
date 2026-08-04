/*
 * Copyright (C) 2026 Mateusz Gruszczyński @linuxiarz.pl
 * Source-Available Code / Dual-Licensed.
 *
 * Free for non-commercial and evaluation use under terms of BSL/GPLv3.
 * Commercial or production use requires a valid paid license.
 * See LICENSE file in repository root for details.
 */

use super::*;

#[derive(Debug, Clone, Serialize)]
pub struct PublishedPage {
    pub token: String,
    pub pad_id: Option<i64>,
    pub note_id: Option<i64>,
    pub allow_task_updates: bool,
    pub resource_slug: String,
    pub workspace_id: Option<i64>,
    pub workspace_slug: Option<String>,
    pub owner_map: String,
    pub title: String,
    pub content: String,
    pub updated_at: String,
}

#[derive(Debug, Clone)]
struct PublishedPageRow {
    token: String,
    pad_id: Option<i64>,
    note_id: Option<i64>,
    allow_task_updates: i64,
    resource_slug: String,
    workspace_id: Option<i64>,
    workspace_slug: Option<String>,
    owner_map: String,
    title: String,
    content: String,
    updated_at: String,
}

#[derive(Debug, Clone)]
struct PostgresPublishedPageRow {
    token: String,
    pad_id: Option<i64>,
    note_id: Option<i64>,
    allow_task_updates: bool,
    resource_slug: String,
    workspace_id: Option<i64>,
    workspace_slug: Option<String>,
    owner_map: String,
    title: String,
    content: String,
    updated_at: String,
}

impl From<PostgresPublishedPageRow> for PublishedPage {
    fn from(value: PostgresPublishedPageRow) -> Self {
        Self {
            token: value.token,
            pad_id: value.pad_id,
            note_id: value.note_id,
            allow_task_updates: value.allow_task_updates,
            resource_slug: value.resource_slug,
            workspace_id: value.workspace_id,
            workspace_slug: value.workspace_slug,
            owner_map: value.owner_map,
            title: value.title,
            content: value.content,
            updated_at: value.updated_at,
        }
    }
}
impl From<PublishedPageRow> for PublishedPage {
    fn from(value: PublishedPageRow) -> Self {
        Self {
            token: value.token,
            pad_id: value.pad_id,
            note_id: value.note_id,
            allow_task_updates: value.allow_task_updates != 0,
            resource_slug: value.resource_slug,
            workspace_id: value.workspace_id,
            workspace_slug: value.workspace_slug,
            owner_map: value.owner_map,
            title: value.title,
            content: value.content,
            updated_at: value.updated_at,
        }
    }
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

pub async fn pad_public_page_enabled(pool: &Database, pad_id: i64) -> Result<bool, sqlx::Error> {
    Ok(
        sqlx::query_scalar::<_, String>(queries::get(pool.kind(), queries::Q017))
            .bind(pad_id)
            .fetch_optional(pool.pool())
            .await?
            .is_some(),
    )
}

pub async fn note_public_page_enabled(pool: &Database, note_id: i64) -> Result<bool, sqlx::Error> {
    Ok(
        sqlx::query_scalar::<_, String>(queries::get(pool.kind(), queries::Q019))
            .bind(note_id)
            .fetch_optional(pool.pool())
            .await?
            .is_some(),
    )
}

pub async fn unpublish_pad(pool: &Database, pad_id: i64) -> Result<(), sqlx::Error> {
    let sql = match pool.kind() {
        DatabaseKind::Postgres => "DELETE FROM published_pages WHERE pad_id = $1",
        _ => "DELETE FROM published_pages WHERE pad_id = ?",
    };
    sqlx::query(sql).bind(pad_id).execute(pool.pool()).await?;
    Ok(())
}

pub async fn unpublish_note(pool: &Database, note_id: i64) -> Result<(), sqlx::Error> {
    let sql = match pool.kind() {
        DatabaseKind::Postgres => "DELETE FROM published_pages WHERE note_id = $1",
        _ => "DELETE FROM published_pages WHERE note_id = ?",
    };
    sqlx::query(sql).bind(note_id).execute(pool.pool()).await?;
    Ok(())
}

pub async fn find_published_page(
    pool: &Database,
    token: &str,
) -> Result<Option<PublishedPage>, sqlx::Error> {
    if pool.kind() == DatabaseKind::Postgres {
        return Ok(sqlx::query_as::<_, PostgresPublishedPageRow>(queries::get(
            pool.kind(),
            queries::Q021,
        ))
        .bind(token)
        .fetch_optional(pool.pool())
        .await?
        .map(Into::into));
    }
    Ok(
        sqlx::query_as::<_, PublishedPageRow>(queries::get(pool.kind(), queries::Q021))
            .bind(token)
            .fetch_optional(pool.pool())
            .await?
            .map(Into::into),
    )
}

pub async fn pad_public_task_updates(pool: &Database, pad_id: i64) -> Result<bool, sqlx::Error> {
    if pool.kind() == DatabaseKind::Postgres {
        return Ok(
            sqlx::query_scalar::<_, bool>(queries::get(pool.kind(), queries::Q044))
                .bind(pad_id)
                .fetch_optional(pool.pool())
                .await?
                .unwrap_or(false),
        );
    }
    let value = sqlx::query_scalar::<_, i64>(queries::get(pool.kind(), queries::Q044))
        .bind(pad_id)
        .fetch_optional(pool.pool())
        .await?
        .unwrap_or(0);
    Ok(value != 0)
}

pub async fn note_public_task_updates(pool: &Database, note_id: i64) -> Result<bool, sqlx::Error> {
    if pool.kind() == DatabaseKind::Postgres {
        return Ok(
            sqlx::query_scalar::<_, bool>(queries::get(pool.kind(), queries::Q045))
                .bind(note_id)
                .fetch_optional(pool.pool())
                .await?
                .unwrap_or(false),
        );
    }
    let value = sqlx::query_scalar::<_, i64>(queries::get(pool.kind(), queries::Q045))
        .bind(note_id)
        .fetch_optional(pool.pool())
        .await?
        .unwrap_or(0);
    Ok(value != 0)
}

pub async fn set_pad_public_task_updates(
    pool: &Database,
    pad_id: i64,
    allow: bool,
) -> Result<(), sqlx::Error> {
    publish_pad(pool, pad_id).await?;
    let mut query = sqlx::query(queries::get(pool.kind(), queries::Q040));
    query = if pool.kind() == DatabaseKind::Postgres {
        query.bind(allow)
    } else {
        query.bind(if allow { 1i64 } else { 0i64 })
    };
    query.bind(pad_id).execute(pool.pool()).await?;
    Ok(())
}

pub async fn set_note_public_task_updates(
    pool: &Database,
    note_id: i64,
    allow: bool,
) -> Result<(), sqlx::Error> {
    publish_note(pool, note_id).await?;
    let mut query = sqlx::query(queries::get(pool.kind(), queries::Q041));
    query = if pool.kind() == DatabaseKind::Postgres {
        query.bind(allow)
    } else {
        query.bind(if allow { 1i64 } else { 0i64 })
    };
    query.bind(note_id).execute(pool.pool()).await?;
    Ok(())
}

pub async fn pad_public_page_unprotected(
    pool: &Database,
    pad_id: i64,
) -> Result<bool, sqlx::Error> {
    if pool.kind() == DatabaseKind::Postgres {
        return Ok(
            sqlx::query_scalar::<_, bool>(queries::get(pool.kind(), queries::Q048))
                .bind(pad_id)
                .fetch_optional(pool.pool())
                .await?
                .unwrap_or(false),
        );
    }
    Ok(
        sqlx::query_scalar::<_, i64>(queries::get(pool.kind(), queries::Q048))
            .bind(pad_id)
            .fetch_optional(pool.pool())
            .await?
            .unwrap_or(0)
            != 0,
    )
}

pub async fn note_public_page_unprotected(
    pool: &Database,
    note_id: i64,
) -> Result<bool, sqlx::Error> {
    if pool.kind() == DatabaseKind::Postgres {
        return Ok(
            sqlx::query_scalar::<_, bool>(queries::get(pool.kind(), queries::Q049))
                .bind(note_id)
                .fetch_optional(pool.pool())
                .await?
                .unwrap_or(false),
        );
    }
    Ok(
        sqlx::query_scalar::<_, i64>(queries::get(pool.kind(), queries::Q049))
            .bind(note_id)
            .fetch_optional(pool.pool())
            .await?
            .unwrap_or(0)
            != 0,
    )
}

pub async fn set_pad_public_page_unprotected(
    pool: &Database,
    pad_id: i64,
    value: bool,
) -> Result<(), sqlx::Error> {
    publish_pad(pool, pad_id).await?;
    let mut query = sqlx::query(queries::get(pool.kind(), queries::Q050));
    query = if pool.kind() == DatabaseKind::Postgres {
        query.bind(value)
    } else {
        query.bind(if value { 1i64 } else { 0i64 })
    };
    query.bind(pad_id).execute(pool.pool()).await?;
    Ok(())
}

pub async fn set_note_public_page_unprotected(
    pool: &Database,
    note_id: i64,
    value: bool,
) -> Result<(), sqlx::Error> {
    publish_note(pool, note_id).await?;
    let mut query = sqlx::query(queries::get(pool.kind(), queries::Q051));
    query = if pool.kind() == DatabaseKind::Postgres {
        query.bind(value)
    } else {
        query.bind(if value { 1i64 } else { 0i64 })
    };
    query.bind(note_id).execute(pool.pool()).await?;
    Ok(())
}

pub fn updated_public_task_content(
    content: &str,
    source_line: usize,
    checked: bool,
) -> Option<String> {
    if source_line == 0 {
        return None;
    }
    let mut lines: Vec<String> = content.split('\n').map(str::to_owned).collect();
    let line = lines.get_mut(source_line - 1)?;
    let bytes = line.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() && bytes[i].is_ascii_whitespace() {
        i += 1;
    }
    if i >= bytes.len() || !matches!(bytes[i], b'-' | b'*' | b'+') {
        return None;
    }
    i += 1;
    while i < bytes.len() && bytes[i].is_ascii_whitespace() {
        i += 1;
    }
    if i + 2 >= bytes.len()
        || bytes[i] != b'['
        || !matches!(bytes[i + 1], b' ' | b'x' | b'X')
        || bytes[i + 2] != b']'
    {
        return None;
    }
    line.replace_range(i + 1..i + 2, if checked { "x" } else { " " });
    Some(lines.join("\n"))
}

pub async fn pad_file_token(pool: &Database, pad_id: i64) -> Result<String, sqlx::Error> {
    if let Some(token) =
        sqlx::query_scalar::<_, Option<String>>(queries::get(pool.kind(), queries::Q022))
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
    if let Some(token) =
        sqlx::query_scalar::<_, Option<String>>(queries::get(pool.kind(), queries::Q024))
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

impl<'r> sqlx::FromRow<'r, AnyRow> for PublishedPageRow {
    fn from_row(row: &'r AnyRow) -> Result<Self, sqlx::Error> {
        Ok(Self {
            token: crate::row_decode::text(row, "token")?,
            pad_id: row.try_get("pad_id")?,
            note_id: row.try_get("note_id")?,
            allow_task_updates: row.try_get("allow_task_updates")?,
            resource_slug: crate::row_decode::text(row, "resource_slug")?,
            workspace_id: row.try_get("workspace_id")?,
            workspace_slug: crate::row_decode::optional_text(row, "workspace_slug")?,
            owner_map: crate::row_decode::text(row, "owner_map")?,
            title: crate::row_decode::text(row, "title")?,
            content: crate::row_decode::text(row, "content")?,
            updated_at: crate::row_decode::text(row, "updated_at")?,
        })
    }
}
impl<'r> sqlx::FromRow<'r, AnyRow> for PostgresPublishedPageRow {
    fn from_row(row: &'r AnyRow) -> Result<Self, sqlx::Error> {
        Ok(Self {
            token: crate::row_decode::text(row, "token")?,
            pad_id: row.try_get("pad_id")?,
            note_id: row.try_get("note_id")?,
            allow_task_updates: row.try_get("allow_task_updates")?,
            resource_slug: crate::row_decode::text(row, "resource_slug")?,
            workspace_id: row.try_get("workspace_id")?,
            workspace_slug: crate::row_decode::optional_text(row, "workspace_slug")?,
            owner_map: crate::row_decode::text(row, "owner_map")?,
            title: crate::row_decode::text(row, "title")?,
            content: crate::row_decode::text(row, "content")?,
            updated_at: crate::row_decode::text(row, "updated_at")?,
        })
    }
}

pub async fn pad_public_page_disabled(pool: &Database, pad_id: i64) -> Result<bool, sqlx::Error> {
    let query = queries::get(pool.kind(), queries::PAD_PUBLIC_PAGE_DISABLED);
    if pool.kind() == DatabaseKind::Postgres {
        return Ok(sqlx::query_scalar::<_, bool>(query)
            .bind(pad_id)
            .fetch_one(pool.pool())
            .await?);
    }
    Ok(sqlx::query_scalar::<_, i64>(query)
        .bind(pad_id)
        .fetch_one(pool.pool())
        .await?
        != 0)
}

pub async fn note_public_page_disabled(pool: &Database, note_id: i64) -> Result<bool, sqlx::Error> {
    let query = queries::get(pool.kind(), queries::NOTE_PUBLIC_PAGE_DISABLED);
    if pool.kind() == DatabaseKind::Postgres {
        return Ok(sqlx::query_scalar::<_, bool>(query)
            .bind(note_id)
            .fetch_one(pool.pool())
            .await?);
    }
    Ok(sqlx::query_scalar::<_, i64>(query)
        .bind(note_id)
        .fetch_one(pool.pool())
        .await?
        != 0)
}

pub async fn set_pad_public_page_disabled(
    pool: &Database,
    pad_id: i64,
    disabled: bool,
) -> Result<(), sqlx::Error> {
    let sql = match pool.kind() {
        DatabaseKind::Postgres => "UPDATE pads SET public_page_disabled = $1 WHERE id = $2",
        _ => "UPDATE pads SET public_page_disabled = ? WHERE id = ?",
    };
    let mut query = sqlx::query(sql);
    query = if pool.kind() == DatabaseKind::Postgres {
        query.bind(disabled)
    } else {
        query.bind(if disabled { 1i64 } else { 0i64 })
    };
    query.bind(pad_id).execute(pool.pool()).await?;
    Ok(())
}

pub async fn set_note_public_page_disabled(
    pool: &Database,
    note_id: i64,
    disabled: bool,
) -> Result<(), sqlx::Error> {
    let sql = match pool.kind() {
        DatabaseKind::Postgres => "UPDATE notes SET public_page_disabled = $1 WHERE id = $2",
        _ => "UPDATE notes SET public_page_disabled = ? WHERE id = ?",
    };
    let mut query = sqlx::query(sql);
    query = if pool.kind() == DatabaseKind::Postgres {
        query.bind(disabled)
    } else {
        query.bind(if disabled { 1i64 } else { 0i64 })
    };
    query.bind(note_id).execute(pool.pool()).await?;
    Ok(())
}
