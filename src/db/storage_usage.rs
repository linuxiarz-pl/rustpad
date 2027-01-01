/*
 * Copyright (C) 2026 Mateusz Gruszczyński @linuxiarz.pl
 * Source-Available Code / Dual-Licensed.
 *
 * Free for non-commercial and evaluation use under terms of BSL/GPLv3.
 * Commercial or production use requires a valid paid license.
 * See LICENSE file in repository root for details.
 */

//! Space used by attachments. Files count towards the owner of the note or of its
//! workspace, whoever uploaded them, including notes in the archive. Resources
//! without an owner share one pool.

use sqlx::AnyConnection;

use super::*;

/// Reservations older than this belong to uploads that were interrupted.
const RESERVATION_TTL_SECONDS: i64 = 60 * 60;

/// Limits in bytes; 0 switches a limit off.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StorageLimits {
    pub account: i64,
    pub unowned: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StorageOwner {
    Account(i64),
    Unowned,
}

impl StorageOwner {
    fn from_id(user_id: Option<i64>) -> Self {
        user_id.map_or(Self::Unowned, Self::Account)
    }

    fn id(self) -> i64 {
        match self {
            Self::Account(user_id) => user_id,
            Self::Unowned => 0,
        }
    }

    pub fn limit(self, limits: StorageLimits) -> i64 {
        match self {
            Self::Account(_) => limits.account,
            Self::Unowned => limits.unowned,
        }
    }

    pub fn fits(self, limits: StorageLimits, used: i64) -> bool {
        let limit = self.limit(limits);
        limit == 0 || used <= limit
    }
}

/// The document an attachment belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileResource {
    Note(i64),
    Pad(i64),
}

impl FileResource {
    pub fn id(self) -> i64 {
        match self {
            Self::Note(id) | Self::Pad(id) => id,
        }
    }

    fn kind(self) -> &'static str {
        match self {
            Self::Note(_) => "note",
            Self::Pad(_) => "pad",
        }
    }
}

#[derive(Debug)]
pub enum Reservation {
    /// Space is set aside for a file with this name.
    Ready { id: String, filename: String },
    /// The file does not fit; `used` bytes are taken.
    Full { used: i64 },
}

/// A file about to be stored. `alternative` is used when the name is taken.
#[derive(Debug, Clone, Copy)]
pub struct NewFile<'a> {
    pub filename: &'a str,
    pub alternative: &'a str,
    pub size_bytes: i64,
}

pub async fn file_resource_owner(
    pool: &Database,
    resource: FileResource,
) -> Result<StorageOwner, sqlx::Error> {
    let mut connection = pool.pool().acquire().await?;
    resource_owner(pool.kind(), &mut connection, resource).await
}

async fn resource_owner(
    kind: DatabaseKind,
    connection: &mut AnyConnection,
    resource: FileResource,
) -> Result<StorageOwner, sqlx::Error> {
    let query = match resource {
        FileResource::Note(_) => {
            "SELECT uw.user_id FROM notes n JOIN user_workspaces uw ON uw.workspace_id = n.workspace_id
             WHERE n.id = ? ORDER BY uw.user_id LIMIT 1"
        }
        FileResource::Pad(_) => {
            "SELECT user_id FROM user_pads WHERE pad_id = ? ORDER BY user_id LIMIT 1"
        }
    };
    sqlx::query_scalar(&sql(kind, query))
        .bind(resource.id())
        .fetch_optional(connection)
        .await
        .map(StorageOwner::from_id)
}

pub async fn workspace_storage_owner(
    pool: &Database,
    workspace_id: i64,
) -> Result<StorageOwner, sqlx::Error> {
    sqlx::query_scalar(&sql(
        pool.kind(),
        "SELECT user_id FROM user_workspaces WHERE workspace_id = ? ORDER BY user_id LIMIT 1",
    ))
    .bind(workspace_id)
    .fetch_optional(pool.pool())
    .await
    .map(StorageOwner::from_id)
}

pub async fn storage_used(pool: &Database, owner: StorageOwner) -> Result<i64, sqlx::Error> {
    let mut connection = pool.pool().acquire().await?;
    used_bytes(pool.kind(), &mut connection, owner).await
}

/// Makes other transactions that count the same owner's space wait. It has to come
/// before the transaction reads anything, or MySQL would count from an old snapshot.
pub(super) async fn lock_storage(
    kind: DatabaseKind,
    connection: &mut AnyConnection,
    owner: StorageOwner,
) -> Result<(), sqlx::Error> {
    let query = match owner {
        StorageOwner::Account(_) => "UPDATE users SET updated_at = updated_at WHERE id = ?",
        StorageOwner::Unowned => "UPDATE storage_unowned_lock SET id = id WHERE id = ?",
    };
    sqlx::query(&sql(kind, query))
        .bind(owner.id())
        .execute(connection)
        .await?;
    Ok(())
}

/// Stored files and reserved space of one owner.
pub(super) async fn used_bytes(
    kind: DatabaseKind,
    connection: &mut AnyConnection,
    owner: StorageOwner,
) -> Result<i64, sqlx::Error> {
    let sum = match kind {
        DatabaseKind::Postgres => "COALESCE(SUM(f.size_bytes), 0)::BIGINT",
        DatabaseKind::MySql => "CAST(COALESCE(SUM(f.size_bytes), 0) AS SIGNED)",
        DatabaseKind::Sqlite => "COALESCE(SUM(f.size_bytes), 0)",
    };
    let sources = match owner {
        StorageOwner::Account(_) => [
            "note_files f JOIN notes n ON n.id = f.note_id
             JOIN user_workspaces uw ON uw.workspace_id = n.workspace_id WHERE uw.user_id = ?",
            "pad_files f JOIN user_pads up ON up.pad_id = f.pad_id WHERE up.user_id = ?",
            "storage_reservations f WHERE f.owner_id = ?",
        ],
        StorageOwner::Unowned => [
            "note_files f JOIN notes n ON n.id = f.note_id
             WHERE NOT EXISTS (SELECT 1 FROM user_workspaces uw WHERE uw.workspace_id = n.workspace_id)",
            "pad_files f
             WHERE NOT EXISTS (SELECT 1 FROM user_pads up WHERE up.pad_id = f.pad_id)",
            "storage_reservations f WHERE f.owner_id = 0",
        ],
    };
    let mut used = 0;
    for source in sources {
        let query = sql(kind, &format!("SELECT {sum} FROM {source}"));
        let mut query = sqlx::query_scalar::<_, i64>(&query);
        if matches!(owner, StorageOwner::Account(_)) {
            query = query.bind(owner.id());
        }
        used += query.fetch_one(&mut *connection).await?;
    }
    Ok(used)
}

/// Checks the limit and sets space aside in one step. The reservation is replaced
/// by the file in `finish_upload` or removed by `cancel_upload`.
pub async fn reserve_upload(
    pool: &Database,
    limits: StorageLimits,
    owner: StorageOwner,
    resource: FileResource,
    file: NewFile<'_>,
) -> Result<Reservation, sqlx::Error> {
    let kind = pool.kind();
    let now = Utc::now().timestamp();
    let mut tx = pool.pool().begin().await?;
    lock_storage(kind, &mut tx, owner).await?;
    sqlx::query(&sql(
        kind,
        "DELETE FROM storage_reservations WHERE owner_id = ? AND created_at < ?",
    ))
    .bind(owner.id())
    .bind(now - RESERVATION_TTL_SECONDS)
    .execute(&mut *tx)
    .await?;
    let used = used_bytes(kind, &mut tx, owner).await?;
    if !owner.fits(limits, used.saturating_add(file.size_bytes)) {
        tx.rollback().await?;
        return Ok(Reservation::Full { used });
    }

    let files = match resource {
        FileResource::Note(_) => {
            "SELECT COUNT(*) FROM note_files WHERE note_id = ? AND filename = ?"
        }
        FileResource::Pad(_) => "SELECT COUNT(*) FROM pad_files WHERE pad_id = ? AND filename = ?",
    };
    let stored: i64 = sqlx::query_scalar(&sql(kind, files))
        .bind(resource.id())
        .bind(file.filename)
        .fetch_one(&mut *tx)
        .await?;
    let reserved: i64 = sqlx::query_scalar(&sql(
        kind,
        "SELECT COUNT(*) FROM storage_reservations
         WHERE resource_kind = ? AND resource_id = ? AND filename = ?",
    ))
    .bind(resource.kind())
    .bind(resource.id())
    .bind(file.filename)
    .fetch_one(&mut *tx)
    .await?;
    let filename = if stored + reserved == 0 {
        file.filename
    } else {
        file.alternative
    };
    let id = random_suffix(32);
    sqlx::query(&sql(
        kind,
        "INSERT INTO storage_reservations
         (id, owner_id, resource_kind, resource_id, filename, size_bytes, created_at)
         VALUES (?, ?, ?, ?, ?, ?, ?)",
    ))
    .bind(&id)
    .bind(owner.id())
    .bind(resource.kind())
    .bind(resource.id())
    .bind(filename)
    .bind(file.size_bytes)
    .bind(now)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Reservation::Ready {
        id,
        filename: filename.to_owned(),
    })
}

pub async fn cancel_upload(pool: &Database, reservation_id: &str) -> Result<(), sqlx::Error> {
    sqlx::query(&sql(
        pool.kind(),
        "DELETE FROM storage_reservations WHERE id = ?",
    ))
    .bind(reservation_id)
    .execute(pool.pool())
    .await?;
    Ok(())
}

/// Registers a written file in place of its reservation. Returns false, changing
/// nothing, when the document was removed or got a new owner or file token in the
/// meantime.
pub async fn finish_upload(
    pool: &Database,
    reservation_id: &str,
    owner: StorageOwner,
    resource: FileResource,
    file_token: &str,
    file: &StoredFile<'_>,
) -> Result<bool, sqlx::Error> {
    let kind = pool.kind();
    let (current, insert) = match resource {
        FileResource::Note(_) => (
            "UPDATE notes SET file_token = file_token WHERE id = ? AND file_token = ?",
            queries::Q032,
        ),
        FileResource::Pad(_) => (
            "UPDATE pads SET file_token = file_token WHERE id = ? AND file_token = ?",
            queries::Q035,
        ),
    };
    let mut tx = pool.pool().begin().await?;
    let current = sqlx::query(&sql(kind, current))
        .bind(resource.id())
        .bind(file_token)
        .execute(&mut *tx)
        .await?;
    let reserved = sqlx::query(&sql(kind, "DELETE FROM storage_reservations WHERE id = ?"))
        .bind(reservation_id)
        .execute(&mut *tx)
        .await?;
    if current.rows_affected() != 1
        || reserved.rows_affected() != 1
        || resource_owner(kind, &mut tx, resource).await? != owner
    {
        tx.rollback().await?;
        return Ok(false);
    }
    sqlx::query(queries::get(kind, insert))
        .bind(resource.id())
        .bind(file.filename)
        .bind(file.url)
        .bind(file.mime_type)
        .bind(file.size_bytes)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(true)
}

#[derive(Debug, Clone, Copy)]
pub struct StoredFile<'a> {
    pub filename: &'a str,
    pub url: &'a str,
    pub mime_type: &'a str,
    pub size_bytes: i64,
}

/// Identifiers and addresses of all notes in a workspace, including archived ones.
pub async fn list_all_note_ids(
    pool: &Database,
    workspace_id: i64,
) -> Result<Vec<(i64, String)>, sqlx::Error> {
    let rows = sqlx::query(&sql(
        pool.kind(),
        "SELECT id, slug FROM notes WHERE workspace_id = ?",
    ))
    .bind(workspace_id)
    .fetch_all(pool.pool())
    .await?;
    rows.iter()
        .map(|row| Ok((row.try_get("id")?, crate::row_decode::text(row, "slug")?)))
        .collect()
}
