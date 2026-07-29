/*
 * Copyright (C) 2026 Mateusz Gruszczyński @linuxiarz.pl
 * Source-Available Code / Dual-Licensed.
 *
 * Free for non-commercial and evaluation use under terms of BSL/GPLv3.
 * Commercial or production use requires a valid paid license.
 * See LICENSE file in repository root for details.
 */

use super::*;

#[derive(Debug, Deserialize)]
pub struct AccessTokenRequest {
    kind: String,
    slug: String,
    password: String,
}

#[derive(Debug, Serialize)]
pub struct AccessTokenResponse {
    access_token: String,
    expires_at: String,
}

pub async fn create_resource_access_token(
    State(state): State<SharedState>,
    Json(payload): Json<AccessTokenRequest>,
) -> Result<Json<AccessTokenResponse>, ApiError> {
    let kind = payload.kind.trim();
    let slug = payload.slug.trim();
    match kind {
        "workspace" => {
            let workspace = db::find_workspace(&state.db, slug)
                .await?
                .ok_or_else(ApiError::not_found_workspace)?;
            if !db::verify_workspace_password(&workspace, Some(payload.password.as_str())) {
                return Err(ApiError::unauthorized());
            }
        }
        "pad" => {
            let pad = db::find_pad(&state.db, slug)
                .await?
                .ok_or_else(ApiError::not_found_note)?;
            if !db::verify_pad_password(&pad, Some(payload.password.as_str())) {
                return Err(ApiError::unauthorized());
            }
        }
        _ => return Err(ApiError::bad_request("Invalid resource kind")),
    }

    let mut bytes = [0u8; 32];
    OsRng.fill_bytes(&mut bytes);
    let token = hex::encode(bytes);
    let expires_at =
        (Utc::now() + Duration::days(state.anonymous_access_token_ttl_days)).to_rfc3339();
    sqlx::query(queries::get(
        state.db.kind(),
        queries::RESOURCE_ACCESS_TOKENS_INSERT,
    ))
    .bind(hash_access_token(&token))
    .bind(kind)
    .bind(slug)
    .bind(&expires_at)
    .execute(state.db.pool())
    .await?;
    Ok(Json(AccessTokenResponse {
        access_token: token,
        expires_at,
    }))
}

pub async fn verify_resource_access_token(
    state: &SharedState,
    kind: &str,
    slug: &str,
    token: Option<&str>,
) -> Result<bool, ApiError> {
    let Some(token) = token.map(str::trim).filter(|value| !value.is_empty()) else {
        return Ok(false);
    };
    if crate::auth::resource_permission(state, kind, slug, Some(token))
        .await
        .map_err(|error| ApiError::forbidden(&error.message))?
        .is_some()
    {
        return Ok(true);
    }
    let count: i64 = sqlx::query_scalar(queries::get(
        state.db.kind(),
        queries::RESOURCE_ACCESS_TOKENS_VALID_COUNT,
    ))
    .bind(hash_access_token(token))
    .bind(kind)
    .bind(slug)
    .bind(Utc::now().to_rfc3339())
    .fetch_one(state.db.pool())
    .await?;
    Ok(count > 0)
}

pub(super) fn hash_access_token(token: &str) -> String {
    hex::encode(Sha256::digest(token.as_bytes()))
}
