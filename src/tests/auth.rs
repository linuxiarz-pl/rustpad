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
            .bind(session_token_key(session))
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
            .bind(session_token_key("current-session"))
            .fetch_one(state.db.pool())
            .await
            .unwrap();
    let other_session_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM user_sessions WHERE token = ?")
            .bind(session_token_key("other-device-session"))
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
        .bind(session_token_key("valid-session"))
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
        .bind(session_token_key("expired-session"))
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

async fn grant_all_access(state: &SharedState, kind: &str, slug: &str, guest_id: i64) {
    let expires_at = (Utc::now() + Duration::days(7)).to_rfc3339();
    let link = hash_token(&format!("link-{kind}-{slug}"));
    for (statement, token) in [
        (
            "INSERT INTO resource_share_links (token_hash, resource_kind, resource_slug, permission, expires_at, created_by) VALUES (?, ?, ?, 'rw', ?, 1)",
            link.clone(),
        ),
        (
            "INSERT INTO resource_access_tokens (token_hash, resource_kind, resource_slug, expires_at) VALUES (?, ?, ?, ?)",
            hash_token(&format!("access-{kind}-{slug}")),
        ),
        (
            "INSERT INTO resource_share_invitations (token_hash, resource_kind, resource_slug, user_id, permission, created_by, expires_at) VALUES (?, ?, ?, 2, 'rw', 1, ?)",
            hash_token(&format!("invitation-{kind}-{slug}")),
        ),
    ] {
        sqlx::query(statement)
            .bind(token)
            .bind(kind)
            .bind(slug)
            .bind(&expires_at)
            .execute(state.db.pool())
            .await
            .unwrap();
    }
    sqlx::query("INSERT INTO resource_share_sessions (session_token_hash, share_token_hash, resource_kind, resource_slug, expires_at) VALUES (?, ?, ?, ?, ?)")
        .bind(hash_token(&format!("share-session-{kind}-{slug}")))
        .bind(&link)
        .bind(kind)
        .bind(slug)
        .bind(&expires_at)
        .execute(state.db.pool())
        .await
        .unwrap();
    sqlx::query("INSERT INTO resource_permissions (resource_kind, resource_slug, user_id, permission) VALUES (?, ?, ?, 'rw')")
        .bind(kind)
        .bind(slug)
        .bind(guest_id)
        .execute(state.db.pool())
        .await
        .unwrap();
}

/// Number of access records per table, in a fixed order.
async fn access_records(state: &SharedState, kind: &str, slug: &str) -> Vec<i64> {
    let mut counts = Vec::new();
    for table in [
        "resource_permissions",
        "resource_share_links",
        "resource_share_invitations",
        "resource_share_sessions",
        "resource_access_tokens",
    ] {
        counts.push(
            sqlx::query_scalar(&format!(
                "SELECT COUNT(*) FROM {table} WHERE resource_kind = ? AND resource_slug = ?"
            ))
            .bind(kind)
            .bind(slug)
            .fetch_one(state.db.pool())
            .await
            .unwrap(),
        );
    }
    counts
}

/// Accounts 1 (owner) and 2 (collaborator), each with a session.
async fn sharing_test_state() -> SharedState {
    let state = logout_test_state().await;
    for nickname in ["owner", "collaborator"] {
        sqlx::query("INSERT INTO users (nickname, nickname_key, email, email_key, password_hash, confirmed_at) VALUES (?, ?, ?, ?, 'hash', CURRENT_TIMESTAMP)")
            .bind(nickname)
            .bind(nickname)
            .bind(format!("{nickname}@example.test"))
            .bind(format!("{nickname}@example.test"))
            .execute(state.db.pool())
            .await
            .unwrap();
    }
    for (token, user_id) in [("owner-session", 1_i64), ("collaborator-session", 2)] {
        sqlx::query("INSERT INTO user_sessions (token, user_id, expires_at) VALUES (?, ?, ?)")
            .bind(session_token_key(token))
            .bind(user_id)
            .bind((Utc::now() + Duration::days(7)).to_rfc3339())
            .execute(state.db.pool())
            .await
            .unwrap();
    }
    state
}

async fn owned_resource(state: &SharedState, kind: &str, slug: &str) {
    let (link, id) = if kind == "workspace" {
        (
            "INSERT INTO user_workspaces (user_id, workspace_id) VALUES (1, ?)",
            crate::db::create_workspace(&state.db, slug, slug, None, None)
                .await
                .unwrap()
                .id,
        )
    } else {
        (
            "INSERT INTO user_pads (user_id, pad_id) VALUES (1, ?)",
            crate::db::create_pad(&state.db, slug, slug, None, None)
                .await
                .unwrap()
                .id,
        )
    };
    sqlx::query(link)
        .bind(id)
        .execute(state.db.pool())
        .await
        .unwrap();
}

#[tokio::test]
async fn deleting_a_resource_removes_every_access_record() {
    let state = sharing_test_state().await;
    for (kind, other_kind) in [("workspace", "pad"), ("pad", "workspace")] {
        owned_resource(&state, kind, "shared-address").await;
        owned_resource(&state, kind, "kept-address").await;
        grant_all_access(&state, kind, "shared-address", 2).await;
        grant_all_access(&state, kind, "kept-address", 2).await;
        // The same address of the other kind is a separate resource.
        grant_all_access(&state, other_kind, "shared-address", 2).await;

        let deleted = delete_resource(
            State(state.clone()),
            account_cookie_headers("owner-session"),
            Json(ResourceActionRequest {
                kind: kind.into(),
                slug: "shared-address".into(),
                password: None,
            }),
        )
        .await;
        assert!(deleted.is_ok());
        assert_eq!(
            access_records(&state, kind, "shared-address").await,
            [0; 5],
            "{kind}"
        );
        assert_eq!(access_records(&state, kind, "kept-address").await, [1; 5]);
        assert_eq!(
            access_records(&state, other_kind, "shared-address").await,
            [1; 5]
        );

        // A new resource under the released address starts without collaborators.
        owned_resource(&state, kind, "shared-address").await;
        let permission = account_resource_permission(
            &state,
            kind,
            "shared-address",
            Some("collaborator-session"),
        )
        .await;
        assert!(matches!(permission, Ok(None)));
        for table in [
            "resource_permissions",
            "resource_share_invitations",
            "resource_access_tokens",
            "resource_share_sessions",
            "resource_share_links",
        ] {
            sqlx::query(&format!("DELETE FROM {table}"))
                .execute(state.db.pool())
                .await
                .unwrap();
        }
    }
}

#[tokio::test]
async fn cleanup_migration_keeps_access_to_existing_resources() {
    let state = sharing_test_state().await;
    for kind in ["workspace", "pad"] {
        owned_resource(&state, kind, &format!("existing-{kind}")).await;
        grant_all_access(&state, kind, &format!("existing-{kind}"), 2).await;
        grant_all_access(&state, kind, "missing-address", 2).await;
    }
    // An address used only by the other kind does not count as existing.
    grant_all_access(&state, "pad", "existing-workspace", 2).await;

    sqlx::raw_sql(include_str!(
        "../../migrations/sqlite/0038_orphaned_resource_access.sql"
    ))
    .execute(state.db.pool())
    .await
    .unwrap();

    for kind in ["workspace", "pad"] {
        assert_eq!(
            access_records(&state, kind, &format!("existing-{kind}")).await,
            [1; 5]
        );
        assert_eq!(
            access_records(&state, kind, "missing-address").await,
            [0; 5]
        );
    }
    assert_eq!(
        access_records(&state, "pad", "existing-workspace").await,
        [0; 5]
    );
}

fn request_from(address: &str) -> HeaderMap {
    let mut headers = HeaderMap::new();
    crate::security::resolve_client_address(
        &Default::default(),
        Some(address.parse().unwrap()),
        &mut headers,
    );
    headers
}

#[tokio::test]
async fn password_change_ends_other_sessions_and_pending_links() {
    let state = sharing_test_state().await;
    let old_hash = hash_password(&state, "first password").await.unwrap();
    sqlx::query("UPDATE users SET password_hash = ? WHERE id = 1")
        .bind(old_hash)
        .execute(state.db.pool())
        .await
        .unwrap();
    for statement in [
        format!(
            "INSERT INTO user_sessions (token, user_id, expires_at) VALUES ('{}', 1, '2999-01-01T00:00:00+00:00')",
            session_token_key("other-device")
        ),
        "INSERT INTO password_reset_tokens (token, user_id, expires_at) VALUES ('reset', 1, '2999-01-01T00:00:00+00:00')".into(),
    ] {
        sqlx::query(&statement)
            .execute(state.db.pool())
            .await
            .unwrap();
    }

    let mut headers = HeaderMap::new();
    headers.insert(
        header::COOKIE,
        axum::http::HeaderValue::from_str(&format!(
            "{}=owner-session",
            crate::security::SESSION_COOKIE
        ))
        .unwrap(),
    );
    let request = serde_json::json!({
        "password": "first password",
        "new_password": "second password",
    });
    let _ = update_profile(
        State(state.clone()),
        headers,
        Json(serde_json::from_value(request).unwrap()),
    )
    .await
    .unwrap();

    let signed_in = async |token: &str| user_from_token(&state, token).await.unwrap().is_some();
    assert!(signed_in("owner-session").await);
    assert!(!signed_in("other-device").await);
    assert!(signed_in("collaborator-session").await);
    let resets: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM password_reset_tokens")
        .fetch_one(state.db.pool())
        .await
        .unwrap();
    assert_eq!(resets, 0);
}

#[tokio::test]
async fn attackers_cannot_lock_an_account_for_its_owner() {
    let state = sharing_test_state().await;
    let hash = hash_password(&state, "right password").await.unwrap();
    sqlx::query("UPDATE users SET password_hash = ? WHERE id = 1")
        .bind(hash)
        .execute(state.db.pool())
        .await
        .unwrap();
    let attempt = async |address: &str, password: &str| {
        let request = LoginRequest {
            email: "owner@example.test".into(),
            password: password.into(),
        };
        login(State(state.clone()), request_from(address), Json(request))
            .await
            .map_or_else(|error| error.status, |response| response.status())
    };

    assert_eq!(
        attempt("203.0.113.1", "right password").await,
        StatusCode::OK
    );
    for _ in 0..5 {
        assert_eq!(
            attempt("198.51.100.1", "wrong").await,
            StatusCode::UNAUTHORIZED
        );
    }
    assert_eq!(
        attempt("198.51.100.1", "wrong").await,
        StatusCode::TOO_MANY_REQUESTS
    );
    // Guesses spread over many addresses are limited for the account as a whole.
    for _ in 0..60 {
        let _ = state
            .check_rate_limit(
                "login-account:owner@example.test".into(),
                60,
                FIFTEEN_MINUTES,
            )
            .await;
    }
    assert_eq!(
        attempt("198.51.100.2", "wrong").await,
        StatusCode::TOO_MANY_REQUESTS
    );
    assert_eq!(
        attempt("203.0.113.1", "right password").await,
        StatusCode::OK
    );
}

#[tokio::test]
async fn guests_share_a_creation_limit_per_address() {
    let mut state = Arc::into_inner(logout_test_state().await).unwrap();
    state.settings.create_limit_per_hour = 2;
    state.settings.mail_limit_per_hour = 2;
    let state = Arc::new(state);
    let first = request_from("203.0.113.1");
    assert!(limit_creation(&state, &first, None).await.is_ok());
    assert!(limit_creation(&state, &first, None).await.is_ok());
    let error = limit_creation(&state, &first, None).await.unwrap_err();
    assert_eq!(error.status, StatusCode::TOO_MANY_REQUESTS);
    assert!(
        limit_creation(&state, &request_from("203.0.113.2"), None)
            .await
            .is_ok()
    );
    assert!(limit_mail(&state, 1, 2).await.is_ok());
    assert!(limit_mail(&state, 1, 1).await.is_err());
    assert!(limit_mail(&state, 2, 1).await.is_ok());
}

#[test]
fn confirmation_cooldown_reads_every_database_timestamp() {
    let now = chrono::DateTime::parse_from_rfc3339("2027-01-01T12:05:00Z")
        .unwrap()
        .with_timezone(&Utc);
    for recent in [
        "2027-01-01 12:00:00",
        "2027-01-01 12:00:00.123456+00",
        "2027-01-01T12:00:00+00:00",
    ] {
        assert!(confirmation_sent_recently(recent, now), "{recent}");
    }
    assert!(!confirmation_sent_recently("2027-01-01 11:54:00", now));
}

/// Accepts one message and returns everything the client sent.
async fn receive_mail(listener: tokio::net::TcpListener) -> String {
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
    let (socket, _) = listener.accept().await.unwrap();
    let (reader, mut writer) = socket.into_split();
    let mut lines = BufReader::new(reader).lines();
    let mut received = String::new();
    let mut in_data = false;
    writer.write_all(b"220 test\r\n").await.unwrap();
    while let Some(line) = lines.next_line().await.unwrap() {
        received.push_str(&line);
        received.push('\n');
        let reply: &[u8] = match line.as_str() {
            "." if in_data => {
                in_data = false;
                b"250 ok\r\n"
            }
            _ if in_data => continue,
            "DATA" => {
                in_data = true;
                b"354 go\r\n"
            }
            "QUIT" => break,
            _ => b"250 ok\r\n",
        };
        writer.write_all(reply).await.unwrap();
    }
    received
}

#[tokio::test]
async fn mail_shows_names_as_text() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let smtp = SmtpConfig {
        host: "127.0.0.1".into(),
        port: listener.local_addr().unwrap().port(),
        security: SmtpSecurity::None,
        username: String::new(),
        password: String::new(),
        from: "RustPad <rustpad@example.test>".into(),
        public_url: "https://pad.example.test".into(),
    };
    let server = tokio::spawn(receive_mail(listener));
    let user = |nickname: &str| User {
        id: 1,
        nickname: nickname.into(),
        email: "user@example.test".into(),
        password_hash: String::new(),
        confirmed_at: None,
        is_active: 1,
        theme: "dark".into(),
        language: "en".into(),
    };
    send_share_invitation(
        &smtp,
        &user("<b>owner</b>"),
        &user("<i>reader</i>"),
        "workspace",
        "plan",
        "rw",
        "token",
    )
    .await
    .unwrap();
    // Joins lines wrapped by the quoted-printable encoding.
    let mail = server.await.unwrap().replace("=\n", "");
    let html = &mail[mail.find("text/html").expect("HTML part")..];
    assert!(!html.contains("<b>owner") && !html.contains("<i>reader"));
    assert!(html.contains("&lt;b&gt;owner"));
}

#[tokio::test]
async fn registration_and_nickname_lookups_are_limited_per_address() {
    let mut state = Arc::into_inner(sharing_test_state().await).unwrap();
    state.settings.registration_limit_per_hour = 2;
    let mut state = Arc::new(state);
    let lookup = async |state: &SharedState, address: &str, nickname: &str| {
        let request = IdentityRequest {
            nickname: nickname.into(),
        };
        identity(State(state.clone()), request_from(address), Json(request))
            .await
            .map_or_else(|error| error.status, |_| StatusCode::OK)
    };
    let sign_up = async |state: &SharedState, address: &str, nickname: &str, password: &str| {
        let request = RegisterRequest {
            nickname: nickname.into(),
            email: format!("{nickname}@example.test"),
            password: password.into(),
        };
        register(State(state.clone()), request_from(address), Json(request))
            .await
            .map_or_else(|error| error.status, |response| response.status())
    };

    // Free nicknames and mistakes in the form do not use up the limit.
    for number in 0..5 {
        let nickname = format!("guest{number}");
        assert_eq!(
            lookup(&state, "203.0.113.1", &nickname).await,
            StatusCode::OK
        );
        assert_eq!(
            sign_up(&state, "203.0.113.1", &nickname, "short").await,
            StatusCode::BAD_REQUEST
        );
    }
    assert_eq!(
        lookup(&state, "203.0.113.1", "owner").await,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        sign_up(&state, "203.0.113.1", "owner", "long password").await,
        StatusCode::CONFLICT
    );
    assert_eq!(
        sign_up(&state, "203.0.113.1", "newcomer", "long password").await,
        StatusCode::TOO_MANY_REQUESTS
    );
    assert_eq!(
        lookup(&state, "203.0.113.1", "owner").await,
        StatusCode::TOO_MANY_REQUESTS
    );
    assert_eq!(
        sign_up(&state, "203.0.113.2", "newcomer", "long password").await,
        StatusCode::CREATED
    );

    Arc::get_mut(&mut state)
        .unwrap()
        .settings
        .registration_limit_per_hour = 0;
    assert_eq!(
        lookup(&state, "203.0.113.1", "owner").await,
        StatusCode::UNAUTHORIZED
    );
}

#[tokio::test]
async fn exempt_addresses_keep_only_the_limits_of_accounts_and_resources() {
    let mut state = Arc::into_inner(sharing_test_state().await).unwrap();
    state.settings.create_limit_per_hour = 1;
    state.settings.registration_limit_per_hour = 1;
    state.settings.websocket_max_connections_per_client = 1;
    state.settings.websocket_max_connections = 3;
    let state = Arc::new(state);
    let proxies = crate::security::proxy::ProxySettings::default()
        .with_exempt("203.0.113.1")
        .unwrap();
    let from = |address: &str| {
        let mut headers = HeaderMap::new();
        let peer = Some(address.parse().unwrap());
        crate::security::resolve_client_address(&proxies, peer, &mut headers);
        headers
    };
    let attempt = async |address: &str, email: String| {
        let request = LoginRequest {
            email,
            password: "wrong".into(),
        };
        login(State(state.clone()), from(address), Json(request))
            .await
            .err()
            .unwrap()
            .status
    };

    // Different accounts: 30 wrong logins per address, unless it is exempt.
    for number in 0..31 {
        let email = format!("user{number}@example.test");
        assert_eq!(
            attempt("203.0.113.1", email.clone()).await,
            StatusCode::UNAUTHORIZED
        );
        let other = attempt("203.0.113.2", email).await;
        assert_eq!(other == StatusCode::TOO_MANY_REQUESTS, number == 30);
    }
    // One account.
    for number in 0..6 {
        let status = attempt("203.0.113.1", "owner@example.test".into()).await;
        assert_eq!(status == StatusCode::TOO_MANY_REQUESTS, number == 5);
    }

    let exempt = from("203.0.113.1");
    let key = crate::security::client_key(&exempt);
    for _ in 0..3 {
        assert!(limit_creation(&state, &exempt, None).await.is_ok());
        assert!(limit_registration(&state, &key).await.is_ok());
    }
    let slots: Vec<_> = (0..3).map(|_| state.open_connection(&key)).collect();
    assert!(slots.iter().all(Option::is_some));
    assert!(state.open_connection(&key).is_none(), "limit of the server");

    // One note: 100 wrong passwords, not forgiven by a correct one.
    let hash = hash_password(&state, "right").await.unwrap();
    for _ in 0..99 {
        let limit_key = format!("resource-password:{key}:pad:note");
        let _ = state
            .check_rate_limit(limit_key, 100, FIFTEEN_MINUTES)
            .await;
    }
    let check = async |slug: &str, value: &str| {
        state
            .verify_resource_password(&key, "pad", slug, &hash, value)
            .await
    };
    assert_eq!(check("note", "right").await, Ok(true));
    assert_eq!(check("note", "wrong").await, Ok(false));
    assert!(check("note", "right").await.is_err());
    assert_eq!(check("other", "right").await, Ok(true));
}
