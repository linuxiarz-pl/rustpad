/*
 * Copyright (C) 2026 Mateusz Gruszczyński @linuxiarz.pl
 * Source-Available Code / Dual-Licensed.
 *
 * Free for non-commercial and evaluation use under terms of BSL/GPLv3.
 * Commercial or production use requires a valid paid license.
 * See LICENSE file in repository root for details.
 */

use std::sync::Arc;

use axum::{Json, extract::State, http::HeaderMap, http::StatusCode};

use super::*;
use crate::auth::{session_token_key, *};
use crate::state::{AppState, SmtpConfig, SmtpSecurity};

const FUTURE: &str = "2999-01-01T00:00:00+00:00";

fn directory() -> LdapConfig {
    LdapConfig {
        url: "ldap://127.0.0.1:1".into(),
        starttls: false,
        bind_dn: String::new(),
        bind_password: String::new(),
        base_dn: "dc=example".into(),
        user_filter: "(uid={username})".into(),
        username_attribute: "uid".into(),
        email_attribute: "mail".into(),
        display_name_attribute: "displayName".into(),
        external_id_attribute: "entryUUID".into(),
        organization: "example".into(),
        provider: "ldap".into(),
        email_required: true,
        link_existing_by_email: true,
        tls_verify: true,
        connect_timeout_seconds: 1,
        operation_timeout_seconds: 1,
    }
}

async fn test_state(ldap: Option<LdapConfig>) -> SharedState {
    let db = crate::database::Database::connect("sqlite::memory:", 1)
        .await
        .unwrap();
    crate::run_migrations(&db).await.unwrap();
    Arc::new(AppState::new(
        db,
        "test".into(),
        crate::storage::Storage::Local {
            root: std::env::temp_dir().join("rustpad-ldap-tests"),
        },
        1_000_000,
        false,
        1_000_000,
        0,
        None,
        Some(SmtpConfig {
            host: "127.0.0.1".into(),
            port: 1,
            security: SmtpSecurity::None,
            username: String::new(),
            password: String::new(),
            from: "rustpad@example.test".into(),
            public_url: "http://localhost".into(),
        }),
        true,
        true,
        false,
        "error".into(),
        7,
        7,
        7,
        ldap,
    ))
}

async fn run(state: &SharedState, statement: &str) {
    sqlx::query(statement)
        .execute(state.db.pool())
        .await
        .unwrap();
}

async fn count(state: &SharedState, rows: &str) -> i64 {
    sqlx::query_scalar(&format!("SELECT COUNT(*) FROM {rows}"))
        .fetch_one(state.db.pool())
        .await
        .unwrap()
}

/// An old account with everything that gives access to it.
async fn add_account(state: &SharedState, provider: &str, confirmed: bool) {
    let hash = hash_password(state, "known password").await.unwrap();
    let confirmed = if confirmed { "'2020-01-01'" } else { "NULL" };
    let external = if provider == "local" {
        "NULL"
    } else {
        "'id-1'"
    };
    run(
        state,
        &format!(
            "INSERT INTO users (id, nickname, nickname_key, email, email_key, password_hash, confirmed_at, created_at, auth_provider, external_id)
             VALUES (1, 'anna', 'anna', 'anna@example.test', 'anna@example.test', '{hash}', {confirmed}, '2020-01-01 00:00:00', '{provider}', {external})"
        ),
    )
    .await;
    for statement in [
        format!(
            "INSERT INTO user_sessions (token, user_id, expires_at) VALUES ('{}', 1, '{FUTURE}')",
            session_token_key("old-session")
        ),
        format!(
            "INSERT INTO password_reset_tokens (token, user_id, expires_at) VALUES ('{}', 1, '{FUTURE}')",
            hash_token("reset-link")
        ),
        format!(
            "INSERT INTO account_action_tokens (token, user_id, action, payload, expires_at) VALUES ('{}', 1, 'email', 'other@example.test', '{FUTURE}')",
            hash_token("action-link")
        ),
        format!(
            "INSERT INTO account_confirmation_tokens (token, user_id, expires_at) VALUES ('{}', 1, '{FUTURE}')",
            hash_token("confirmation-link")
        ),
    ] {
        run(state, &statement).await;
    }
}

/// A workspace and a pad of the account, shared in every way.
async fn add_shared_resources(state: &SharedState) {
    run(state, "INSERT INTO users (id, nickname, nickname_key, email, email_key, password_hash, confirmed_at) VALUES (2, 'eve', 'eve', 'eve@example.test', 'eve@example.test', 'x', '2020-01-01')").await;
    let workspace = crate::db::create_workspace(&state.db, "team", "Team", Some("hash"), None)
        .await
        .unwrap();
    crate::db::create_note(
        &state.db,
        workspace.id,
        "plan",
        "Plan",
        false,
        Default::default(),
    )
    .await
    .unwrap();
    let pad = crate::db::create_pad(&state.db, "pad", "Pad", None, None)
        .await
        .unwrap();
    run(
        state,
        &format!(
            "INSERT INTO user_workspaces (user_id, workspace_id) VALUES (1, {})",
            workspace.id
        ),
    )
    .await;
    run(
        state,
        &format!(
            "INSERT INTO user_pads (user_id, pad_id) VALUES (1, {})",
            pad.id
        ),
    )
    .await;
    for (kind, slug) in [("workspace", "team"), ("pad", "pad")] {
        for statement in [
            format!(
                "INSERT INTO resource_share_links (token_hash, resource_kind, resource_slug, permission, created_by) VALUES ('link-{kind}', '{kind}', '{slug}', 'rw', 1)"
            ),
            format!(
                "INSERT INTO resource_share_sessions (session_token_hash, share_token_hash, resource_kind, resource_slug, expires_at) VALUES ('open-{kind}', 'link-{kind}', '{kind}', '{slug}', '{FUTURE}')"
            ),
            format!(
                "INSERT INTO resource_permissions (resource_kind, resource_slug, user_id, permission) VALUES ('{kind}', '{slug}', 2, 'rw')"
            ),
            format!(
                "INSERT INTO resource_share_invitations (token_hash, resource_kind, resource_slug, user_id, permission, created_by, expires_at) VALUES ('invite-{kind}', '{kind}', '{slug}', 2, 'rw', 1, '{FUTURE}')"
            ),
            format!(
                "INSERT INTO resource_access_tokens (token_hash, resource_kind, resource_slug, expires_at) VALUES ('access-{kind}', '{kind}', '{slug}', '{FUTURE}')"
            ),
        ] {
            run(state, &statement).await;
        }
    }
}

const SHARING: [&str; 5] = [
    "resource_share_links",
    "resource_share_sessions",
    "resource_permissions",
    "resource_share_invitations",
    "resource_access_tokens",
];

fn identity() -> LdapIdentity {
    LdapIdentity {
        username: "anna".into(),
        email: "anna@example.test".into(),
        nickname: "a.nowak".into(),
        display_name: "Anna Nowak".into(),
        provider: "ldap".into(),
        external_id: "id-1".into(),
        external_dn: "uid=anna,dc=example".into(),
    }
}

async fn clean_up_unconfirmed(state: &SharedState) {
    sqlx::query(queries::get(
        state.db.kind(),
        queries::AUTH_DELETE_EXPIRED_UNCONFIRMED_USERS,
    ))
    .bind(crate::db::timestamp_cutoff(7))
    .execute(state.db.pool())
    .await
    .unwrap();
}

/// Nothing known from before the account was linked opens it.
async fn assert_old_access_is_gone(state: &SharedState) {
    let user = find_user_by_email(state, "anna@example.test")
        .await
        .unwrap()
        .unwrap();
    assert!(!verify_password(state, &user.password_hash, "known password").await);
    assert!(
        user_from_token(state, "old-session")
            .await
            .unwrap()
            .is_none()
    );
    for table in [
        "user_sessions",
        "password_reset_tokens",
        "account_action_tokens",
        "account_confirmation_tokens",
    ] {
        assert_eq!(count(state, table).await, 0, "{table}");
    }
}

#[tokio::test]
async fn linked_account_is_confirmed_and_survives_the_cleanup() {
    let state = test_state(Some(directory())).await;
    add_account(&state, "local", false).await;
    add_shared_resources(&state).await;
    let user = provision_ldap_user(&state, identity()).await.unwrap();
    assert_eq!(user.id, 1);
    assert!(user.confirmed_at.is_some());
    clean_up_unconfirmed(&state).await;
    assert_eq!(count(&state, "users WHERE id = 1").await, 1);
    assert_eq!(count(&state, "user_workspaces WHERE user_id = 1").await, 1);
    assert_eq!(count(&state, "notes").await, 1);
}

#[tokio::test]
async fn linking_an_unconfirmed_account_closes_every_other_way_in() {
    let state = test_state(Some(directory())).await;
    add_account(&state, "local", false).await;
    add_shared_resources(&state).await;
    provision_ldap_user(&state, identity()).await.unwrap();
    assert_old_access_is_gone(&state).await;
    for table in SHARING {
        assert_eq!(count(&state, table).await, 0, "{table}");
    }
    for table in ["workspaces", "pads"] {
        let open = format!("{table} WHERE is_private = 0 OR password_hash IS NOT NULL");
        assert_eq!(count(&state, &open).await, 0, "{table}");
    }
}

#[tokio::test]
async fn linking_a_confirmed_account_keeps_its_sharing() {
    let state = test_state(Some(directory())).await;
    add_account(&state, "local", true).await;
    add_shared_resources(&state).await;
    provision_ldap_user(&state, identity()).await.unwrap();
    assert_old_access_is_gone(&state).await;
    for table in SHARING {
        assert_eq!(count(&state, table).await, 2, "{table}");
    }
    assert_eq!(
        count(
            &state,
            "workspaces WHERE password_hash = 'hash' AND is_private = 0"
        )
        .await,
        1
    );
}

#[tokio::test]
async fn accounts_linked_earlier_are_kept_and_not_logged_out() {
    // Linked by an older version: still unconfirmed when the cleanup runs.
    let state = test_state(Some(directory())).await;
    add_account(&state, "ldap", false).await;
    add_shared_resources(&state).await;
    clean_up_unconfirmed(&state).await;
    assert_eq!(count(&state, "users WHERE id = 1").await, 1);
    let user = provision_ldap_user(&state, identity()).await.unwrap();
    assert!(user.confirmed_at.is_some());
    assert_old_access_is_gone(&state).await;
    // It has been in use, so its sharing stays.
    assert_eq!(count(&state, "resource_share_links").await, 2);

    // An ordinary login of a confirmed directory account ends no session.
    let state = test_state(Some(directory())).await;
    add_account(&state, "ldap", true).await;
    let user = provision_ldap_user(&state, identity()).await.unwrap();
    assert!(
        user_from_token(&state, "old-session")
            .await
            .unwrap()
            .is_some()
    );
    assert!(!verify_password(&state, &user.password_hash, "known password").await);

    // Abandoned local registrations are still removed.
    let state = test_state(None).await;
    add_account(&state, "local", false).await;
    clean_up_unconfirmed(&state).await;
    assert_eq!(count(&state, "users").await, 0);
}

async fn ask_for_reset(state: &SharedState, email: &str) -> (StatusCode, String) {
    let request = serde_json::from_value(serde_json::json!({"email": email})).unwrap();
    match request_reset(State(state.clone()), HeaderMap::new(), Json(request)).await {
        Ok(Json(body)) => (StatusCode::OK, body["message"].to_string()),
        Err(error) => (error.status, error.message),
    }
}

async fn use_reset_link(state: &SharedState) -> Result<(), StatusCode> {
    let request = serde_json::json!({"token": "reset-link", "password": "chosen password"});
    confirm_reset(
        State(state.clone()),
        HeaderMap::new(),
        Json(serde_json::from_value(request).unwrap()),
    )
    .await
    .map(|_| ())
    .map_err(|error| error.status)
}

async fn has_password(state: &SharedState, password: &str) -> bool {
    let user = find_user_by_email(state, "anna@example.test")
        .await
        .unwrap()
        .unwrap();
    verify_password(state, &user.password_hash, password).await
}

#[tokio::test]
async fn passwords_cannot_be_reset_with_a_directory_login() {
    for provider in ["local", "ldap"] {
        let state = test_state(Some(directory())).await;
        add_account(&state, provider, true).await;
        let existing = ask_for_reset(&state, "anna@example.test").await;
        assert_eq!(existing.0, StatusCode::FORBIDDEN);
        assert_eq!(existing, ask_for_reset(&state, "nobody@example.test").await);
        assert_eq!(use_reset_link(&state).await, Err(StatusCode::FORBIDDEN));
        assert!(has_password(&state, "known password").await);

        // Nor can an e-mail change be requested or finished.
        let request = serde_json::json!({"token": "action-link"});
        let action = confirm_account_action(
            State(state.clone()),
            Json(serde_json::from_value(request).unwrap()),
        )
        .await;
        assert_eq!(action.err().unwrap().status, StatusCode::FORBIDDEN);
        for change in [
            serde_json::json!({"new_password": "chosen password", "password": "known password"}),
            serde_json::json!({"new_email": "other@example.test", "password": "known password"}),
        ] {
            let mut headers = HeaderMap::new();
            let cookie = format!("{}=old-session", crate::security::SESSION_COOKIE);
            headers.insert(axum::http::header::COOKIE, cookie.parse().unwrap());
            let changed = update_profile(
                State(state.clone()),
                headers,
                Json(serde_json::from_value(change).unwrap()),
            )
            .await;
            assert_eq!(changed.err().unwrap().status, StatusCode::FORBIDDEN);
        }
    }
}

#[tokio::test]
async fn directory_accounts_have_no_reset_after_returning_to_local_logins() {
    let state = test_state(None).await;
    add_account(&state, "ldap", true).await;
    // No new link replaces the old one, and the answer does not tell.
    assert_eq!(
        ask_for_reset(&state, "anna@example.test").await,
        ask_for_reset(&state, "nobody@example.test").await
    );
    let smtp = state.smtp.clone().unwrap();
    create_and_send_reset(&state, &smtp, "anna@example.test")
        .await
        .unwrap();
    assert_eq!(use_reset_link(&state).await, Err(StatusCode::BAD_REQUEST));
    assert!(has_password(&state, "known password").await);

    let state = test_state(None).await;
    add_account(&state, "local", true).await;
    assert_eq!(use_reset_link(&state).await, Ok(()));
    assert!(has_password(&state, "chosen password").await);
}

async fn directory_attempt(state: &SharedState) -> StatusCode {
    let request = serde_json::json!({"email": "anna", "password": "wrong"});
    crate::auth::login(
        State(state.clone()),
        HeaderMap::new(),
        Json(serde_json::from_value(request).unwrap()),
    )
    .await
    .err()
    .unwrap()
    .status
}

/// One BER element shorter than 128 bytes.
fn ber(tag: u8, content: &[&[u8]]) -> Vec<u8> {
    let content = content.concat();
    assert!(content.len() < 128);
    [&[tag, content.len() as u8][..], &content].concat()
}

/// A directory that knows Anna and rejects, or does not answer, her password.
async fn fake_directory(answers_bind: bool) -> u16 {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move {
        while let Ok((mut socket, _)) = listener.accept().await {
            let mut request = [0; 1024];
            while let Ok(size) = socket.read(&mut request).await {
                // The message id, then the operation, follow the outer header.
                let header = if request[1] < 128 {
                    2
                } else {
                    2 + usize::from(request[1] & 127)
                };
                if size < header + 4 {
                    break;
                }
                let id = &request[header..header + 3];
                let result = |tag, code| {
                    let body = ber(tag, &[&[10, 1, code], &[4, 0], &[4, 0]]);
                    ber(0x30, &[id, &body])
                };
                let attribute = |name: &[u8], value: &[u8]| {
                    ber(0x30, &[&ber(4, &[name]), &ber(0x31, &[&ber(4, &[value])])])
                };
                let reply = match request[header + 3] {
                    0x63 => {
                        let attributes = ber(
                            0x30,
                            &[
                                &attribute(b"mail", b"anna@example.test"),
                                &attribute(b"entryUUID", b"anna-id"),
                            ],
                        );
                        let entry = ber(0x64, &[&ber(4, &[b"uid=anna"]), &attributes]);
                        [ber(0x30, &[id, &entry]), result(0x65, 0)].concat()
                    }
                    0x60 if answers_bind => result(0x61, 49),
                    _ => break,
                };
                socket.write_all(&reply).await.unwrap();
            }
        }
    });
    port
}

#[tokio::test]
async fn outages_of_the_directory_do_not_count_as_login_attempts() {
    let state = test_state(Some(directory())).await;
    for _ in 0..35 {
        assert_eq!(
            directory_attempt(&state).await,
            StatusCode::SERVICE_UNAVAILABLE
        );
    }
}

#[tokio::test]
async fn passwords_sent_to_the_directory_count_as_login_attempts() {
    for (answers_bind, expected) in [
        (true, StatusCode::UNAUTHORIZED),
        (false, StatusCode::SERVICE_UNAVAILABLE),
    ] {
        let mut config = directory();
        config.url = format!("ldap://127.0.0.1:{}", fake_directory(answers_bind).await);
        let state = test_state(Some(config)).await;
        for _ in 0..5 {
            assert_eq!(directory_attempt(&state).await, expected);
        }
        assert_eq!(
            directory_attempt(&state).await,
            StatusCode::TOO_MANY_REQUESTS
        );
    }
}
