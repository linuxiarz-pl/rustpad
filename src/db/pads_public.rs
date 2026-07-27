#[derive(Debug, Clone)]
pub struct Pad {
    pub id: i64,
    pub slug: String,
    pub title: String,
    pub content: String,
    pub password_hash: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    pub owner_map: String,
    pub is_private: i64,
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
    let password_hash = password
        .filter(|value| !value.is_empty())
        .map(hash_password);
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
    match (
        &pad.password_hash,
        password.filter(|value| !value.is_empty()),
    ) {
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

#[derive(Debug, Clone, Serialize)]
pub struct PublishedPage {
    pub token: String,
    pub pad_id: Option<i64>,
    pub note_id: Option<i64>,
    pub allow_task_updates: bool,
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

pub async fn find_published_page(
    pool: &Database,
    token: &str,
) -> Result<Option<PublishedPage>, sqlx::Error> {
    if pool.kind() == DatabaseKind::Postgres {
        return Ok(
            sqlx::query_as::<_, PostgresPublishedPageRow>(queries::get(pool.kind(), queries::Q021))
                .bind(token)
                .fetch_optional(pool.pool())
                .await?
                .map(Into::into),
        );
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
        return Ok(sqlx::query_scalar::<_, bool>(queries::get(pool.kind(), queries::Q044))
            .bind(pad_id)
            .fetch_optional(pool.pool())
            .await?
            .unwrap_or(false));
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
        return Ok(sqlx::query_scalar::<_, bool>(queries::get(pool.kind(), queries::Q045))
            .bind(note_id)
            .fetch_optional(pool.pool())
            .await?
            .unwrap_or(false));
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

pub async fn update_public_task(
    pool: &Database,
    token: &str,
    source_line: usize,
    checked: bool,
) -> Result<Option<PublishedPage>, sqlx::Error> {
    let Some(mut page) = find_published_page(pool, token).await? else {
        return Ok(None);
    };
    if !page.allow_task_updates || source_line == 0 {
        return Ok(Some(page));
    }
    let mut lines: Vec<String> = page.content.split('\n').map(str::to_owned).collect();
    let Some(line) = lines.get_mut(source_line - 1) else {
        return Ok(Some(page));
    };
    let bytes = line.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() && bytes[i].is_ascii_whitespace() {
        i += 1;
    }
    if i >= bytes.len() || !matches!(bytes[i], b'-' | b'*' | b'+') {
        return Ok(Some(page));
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
        return Ok(Some(page));
    }
    line.replace_range(i + 1..i + 2, if checked { "x" } else { " " });
    page.content = lines.join("\n");
    if let Some(id) = page.pad_id {
        sqlx::query(queries::get(pool.kind(), queries::Q042))
            .bind(&page.content)
            .bind(id)
            .execute(pool.pool())
            .await?;
    } else if let Some(id) = page.note_id {
        sqlx::query(queries::get(pool.kind(), queries::Q043))
            .bind(&page.content)
            .bind(id)
            .execute(pool.pool())
            .await?;
    }
    find_published_page(pool, token).await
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

