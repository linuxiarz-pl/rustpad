/*
 * Copyright (C) 2026 Mateusz Gruszczyński @linuxiarz.pl
 * Source-Available Code / Dual-Licensed.
 *
 * Free for non-commercial and evaluation use under terms of BSL/GPLv3.
 * Commercial or production use requires a valid paid license.
 * See LICENSE file in repository root for details.
 */

use super::*;
use crate::{database::Database, state::AppState, storage::Storage};
use std::sync::Arc;

async fn logout_test_state() -> SharedState {
    let db = Database::connect("sqlite::memory:", 1)
        .await
        .expect("test database");
    crate::run_migrations(&db).await.expect("test migrations");
    Arc::new(AppState::new(
        db,
        "test".into(),
        Storage::Local {
            root: std::env::temp_dir().join("rustpad-logout-tests"),
        },
        1_000_000,
        true,
        1_000_000,
        0,
        None,
        None,
        true,
        false,
        false,
        "error".into(),
        7,
        7,
        7,
        None,
    ))
}

#[tokio::test]
async fn logout_only_revokes_current_browser_session_and_password_access() {
    let state = logout_test_state().await;
    sqlx::query(
        "INSERT INTO users (nickname, nickname_key, email, email_key, password_hash) VALUES (?, ?, ?, ?, ?)",
    )
    .bind("Logout Test")
    .bind("logout test")
    .bind("logout@example.test")
    .bind("logout@example.test")
    .bind("password-hash")
    .execute(state.db.pool())
    .await
    .unwrap();

    let expires_at = (Utc::now() + Duration::days(7)).to_rfc3339();
    for session in ["current-session", "other-device-session"] {
        sqlx::query("INSERT INTO user_sessions (token, user_id, expires_at) VALUES (?, 1, ?)")
            .bind(session)
            .bind(&expires_at)
            .execute(state.db.pool())
            .await
            .unwrap();
    }

    let current_access_token = "a".repeat(64);
    let other_access_token = "b".repeat(64);
    for (token, slug) in [
        (current_access_token.as_str(), "current-pad"),
        (other_access_token.as_str(), "other-pad"),
    ] {
        sqlx::query(
            "INSERT INTO resource_access_tokens (token_hash, resource_kind, resource_slug, expires_at) VALUES (?, 'pad', ?, ?)",
        )
        .bind(hash_token(token))
        .bind(slug)
        .bind(&expires_at)
        .execute(state.db.pool())
        .await
        .unwrap();
    }

    let access_cookie =
        crate::security::resource_cookie("pad", "current-pad", &current_access_token, 7);
    let access_cookie_name = access_cookie
        .to_str()
        .unwrap()
        .split_once('=')
        .unwrap()
        .0
        .to_string();
    let share_cookie_name = "__Host-rustpad_share_0123456789abcdef01234567";
    let mut headers = HeaderMap::new();
    headers.insert(
        header::COOKIE,
        axum::http::HeaderValue::from_str(&format!(
            "{}=current-session; {}={}; {}=share-token",
            crate::security::SESSION_COOKIE,
            access_cookie_name,
            current_access_token,
            share_cookie_name,
        ))
        .unwrap(),
    );

    let response = match logout(State(state.clone()), headers).await {
        Ok(response) => response,
        Err(error) => panic!("logout failed: {}", error.message),
    };

    let current_session_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM user_sessions WHERE token = ?")
            .bind("current-session")
            .fetch_one(state.db.pool())
            .await
            .unwrap();
    let other_session_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM user_sessions WHERE token = ?")
            .bind("other-device-session")
            .fetch_one(state.db.pool())
            .await
            .unwrap();
    let current_access_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM resource_access_tokens WHERE token_hash = ?")
            .bind(hash_token(&current_access_token))
            .fetch_one(state.db.pool())
            .await
            .unwrap();
    let other_access_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM resource_access_tokens WHERE token_hash = ?")
            .bind(hash_token(&other_access_token))
            .fetch_one(state.db.pool())
            .await
            .unwrap();
    let user_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM users WHERE id = 1")
        .fetch_one(state.db.pool())
        .await
        .unwrap();

    assert_eq!(current_session_count, 0);
    assert_eq!(other_session_count, 1);
    assert_eq!(current_access_count, 0);
    assert_eq!(other_access_count, 1);
    assert_eq!(user_count, 1);

    let set_cookies = response
        .headers()
        .get_all(header::SET_COOKIE)
        .iter()
        .map(|value| value.to_str().unwrap())
        .collect::<Vec<_>>();
    assert!(
        set_cookies
            .iter()
            .any(|value| { value.starts_with(&format!("{}=;", crate::security::SESSION_COOKIE)) })
    );
    assert!(
        set_cookies
            .iter()
            .any(|value| { value.starts_with(&format!("{access_cookie_name}=;")) })
    );
    assert!(
        !set_cookies
            .iter()
            .any(|value| value.starts_with(share_cookie_name))
    );
}

fn account_cookie_headers(token: &str) -> HeaderMap {
    let mut headers = HeaderMap::new();
    headers.insert(
        header::COOKIE,
        axum::http::HeaderValue::from_str(&format!("{}={token}", crate::security::SESSION_COOKIE))
            .unwrap(),
    );
    headers
}

async fn auth_response_body(response: Response) -> serde_json::Value {
    let bytes = axum::body::to_bytes(response.into_body(), 64 * 1024)
        .await
        .unwrap();
    serde_json::from_slice(&bytes).unwrap()
}

#[tokio::test]
async fn anonymous_session_status_is_ok_without_creating_a_cookie() {
    let state = logout_test_state().await;
    let response = session(State(state.clone()), HeaderMap::new())
        .await
        .unwrap_or_else(|error| panic!("session failed: {}", error.message));
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.headers()[header::CACHE_CONTROL], "no-store");
    assert!(!response.headers().contains_key(header::SET_COOKIE));
    assert_eq!(
        auth_response_body(response).await,
        serde_json::json!({"authenticated": false, "session": null})
    );

    // The older `/api/auth/me` contract remains protected.
    let error = me(State(state), HeaderMap::new()).await.err().unwrap();
    assert_eq!(error.status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn valid_session_status_returns_profile_and_refreshes_cookie() {
    let state = logout_test_state().await;
    sqlx::query(
        "INSERT INTO users (nickname, nickname_key, email, email_key, password_hash) VALUES (?, ?, ?, ?, ?)",
    )
    .bind("Session Test")
    .bind("session test")
    .bind("session@example.test")
    .bind("session@example.test")
    .bind("password-hash")
    .execute(state.db.pool())
    .await
    .unwrap();
    sqlx::query("INSERT INTO user_sessions (token, user_id, expires_at) VALUES (?, 1, ?)")
        .bind("valid-session")
        .bind((Utc::now() + Duration::days(7)).to_rfc3339())
        .execute(state.db.pool())
        .await
        .unwrap();

    let headers = account_cookie_headers("valid-session");
    let response = session(State(state.clone()), headers.clone())
        .await
        .unwrap_or_else(|error| panic!("session failed: {}", error.message));
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.headers()[header::CACHE_CONTROL], "no-store");
    assert!(
        response.headers()[header::SET_COOKIE]
            .to_str()
            .unwrap()
            .starts_with("__Host-rustpad_session=valid-session;")
    );
    let body = auth_response_body(response).await;
    assert_eq!(body["authenticated"], true);
    assert_eq!(body["session"]["nickname"], "Session Test");
    assert_eq!(body["session"]["email"], "session@example.test");
    assert!(body["session"].get("token").is_none());

    let me_response = me(State(state), headers)
        .await
        .unwrap_or_else(|error| panic!("me failed: {}", error.message));
    assert_eq!(me_response.status(), StatusCode::OK);
    let body = auth_response_body(me_response).await;
    assert_eq!(body["nickname"], "Session Test");
    assert!(body.get("authenticated").is_none());
}

#[tokio::test]
async fn missing_or_expired_session_returns_guest_and_clears_stale_cookie() {
    let state = logout_test_state().await;
    sqlx::query(
        "INSERT INTO users (nickname, nickname_key, email, email_key, password_hash) VALUES (?, ?, ?, ?, ?)",
    )
    .bind("Expired Test")
    .bind("expired test")
    .bind("expired@example.test")
    .bind("expired@example.test")
    .bind("password-hash")
    .execute(state.db.pool())
    .await
    .unwrap();
    sqlx::query("INSERT INTO user_sessions (token, user_id, expires_at) VALUES (?, 1, ?)")
        .bind("expired-session")
        .bind((Utc::now() - Duration::days(1)).to_rfc3339())
        .execute(state.db.pool())
        .await
        .unwrap();

    for token in ["expired-session", "unknown-session"] {
        let response = session(State(state.clone()), account_cookie_headers(token))
            .await
            .unwrap_or_else(|error| panic!("session failed: {}", error.message));
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(response.headers()[header::CACHE_CONTROL], "no-store");
        assert!(
            response.headers()[header::SET_COOKIE]
                .to_str()
                .unwrap()
                .starts_with("__Host-rustpad_session=;")
        );
        assert_eq!(
            auth_response_body(response).await,
            serde_json::json!({"authenticated": false, "session": null})
        );
    }
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM user_sessions")
        .fetch_one(state.db.pool())
        .await
        .unwrap();
    assert_eq!(count, 0);
}

#[tokio::test]
async fn session_check_propagates_database_errors_instead_of_reporting_guest() {
    let state = logout_test_state().await;
    state.db.pool().close().await;
    let error = session(State(state), account_cookie_headers("valid-session"))
        .await
        .err()
        .unwrap();
    assert_eq!(error.status, StatusCode::INTERNAL_SERVER_ERROR);
}
