/*
 * Copyright (C) 2026 Mateusz Gruszczyński @linuxiarz.pl
 * Source-Available Code / Dual-Licensed.
 *
 * Free for non-commercial and evaluation use under terms of BSL/GPLv3.
 * Commercial or production use requires a valid paid license.
 * See LICENSE file in repository root for details.
 */

use chrono::{DateTime, Duration, Utc};
use tracing::{debug, info};

use super::{AuthError, User, hash_token};
use crate::{queries, state::SharedState};

/// Marks hashed rows. A value read from the database is hashed again when it is
/// presented as a cookie, so it never matches a session.
const HASHED_PREFIX: &str = "sha256:";

/// The form in which a session token is stored in the database.
pub(crate) fn session_token_key(token: &str) -> String {
    format!("{HASHED_PREFIX}{}", hash_token(token))
}

/// Converts sessions stored by older versions, so nobody is logged out.
pub async fn hash_stored_session_tokens(state: &SharedState) -> Result<(), sqlx::Error> {
    let mut tx = state.db.pool().begin().await?;
    let tokens: Vec<String> = sqlx::query_scalar(queries::get(
        state.db.kind(),
        queries::AUTH_PLAIN_SESSION_TOKENS,
    ))
    .fetch_all(&mut *tx)
    .await?;
    for token in &tokens {
        sqlx::query(queries::get(
            state.db.kind(),
            queries::AUTH_REPLACE_SESSION_TOKEN,
        ))
        .bind(session_token_key(token))
        .bind(token)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    if !tokens.is_empty() {
        info!(converted = tokens.len(), "stored session tokens hashed");
    }
    Ok(())
}

pub(crate) async fn delete_expired_sessions(state: &SharedState) -> Result<u64, sqlx::Error> {
    sqlx::query(queries::get(
        state.db.kind(),
        queries::AUTH_DELETE_EXPIRED_SESSIONS,
    ))
    .bind(Utc::now().to_rfc3339())
    .execute(state.db.pool())
    .await
    .map(|result| result.rows_affected())
}

pub(super) async fn find_user(state: &SharedState, token: &str) -> Result<Option<User>, AuthError> {
    let token_key = session_token_key(token);
    let now = Utc::now();
    let now_text = now.to_rfc3339();
    let user =
        sqlx::query_as::<_, User>(queries::get(state.db.kind(), queries::AUTH_USER_BY_SESSION))
            .bind(&token_key)
            .bind(&now_text)
            .fetch_optional(state.db.pool())
            .await
            .map_err(AuthError::database)?;
    let Some(user) = user else {
        sqlx::query(queries::get(
            state.db.kind(),
            queries::AUTH_DELETE_SESSION_BY_TOKEN,
        ))
        .bind(&token_key)
        .execute(state.db.pool())
        .await
        .map_err(AuthError::database)?;
        return Ok(None);
    };

    let created_at: Option<String> = sqlx::query_scalar(queries::get(
        state.db.kind(),
        queries::AUTH_SESSION_CREATED_AT,
    ))
    .bind(&token_key)
    .fetch_optional(state.db.pool())
    .await
    .map_err(AuthError::database)?;
    let Some(created_at) = created_at else {
        return Ok(None);
    };
    let Some(expires_at) = extended_expiry(
        &created_at,
        now,
        state.user_session_ttl_days,
        state.settings.user_session_max_days,
    ) else {
        debug!(user_id = user.id, "session reached its maximum age");
        return Ok(Some(user));
    };
    let refreshed = sqlx::query(queries::get(state.db.kind(), queries::AUTH_REFRESH_SESSION))
        .bind(expires_at.to_rfc3339())
        .bind(&token_key)
        .bind(&now_text)
        .execute(state.db.pool())
        .await
        .map_err(AuthError::database)?;
    // No row means the session was revoked in the meantime.
    Ok((refreshed.rows_affected() == 1).then_some(user))
}

/// A session past its maximum age is no longer extended and ends at the expiry
/// it already has.
fn extended_expiry(
    created_at: &str,
    now: DateTime<Utc>,
    ttl_days: i64,
    max_days: i64,
) -> Option<DateTime<Utc>> {
    let extended = now + Duration::days(ttl_days);
    let Ok(created) = DateTime::parse_from_rfc3339(&crate::db::normalize_timestamp(created_at))
    else {
        return Some(extended);
    };
    let last = created.with_timezone(&Utc) + Duration::days(max_days.max(ttl_days));
    (last > now).then(|| extended.min(last))
}

#[cfg(test)]
#[path = "../tests/auth_sessions.rs"]
mod tests;
