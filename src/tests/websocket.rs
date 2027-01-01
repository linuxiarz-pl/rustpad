/*
 * Copyright (C) 2026 Mateusz Gruszczyński @linuxiarz.pl
 * Source-Available Code / Dual-Licensed.
 *
 * Free for non-commercial and evaluation use under terms of BSL/GPLv3.
 * Commercial or production use requires a valid paid license.
 * See LICENSE file in repository root for details.
 */

use super::*;

#[test]
fn password_event_only_excludes_the_matching_connection() {
    assert!(password_event_excludes_connection(
        Some("client_owner"),
        "client_owner",
    ));
    assert!(!password_event_excludes_connection(
        Some("client_owner"),
        "client_visitor",
    ));
    assert!(!password_event_excludes_connection(None, "client_owner"));
}

#[test]
fn password_event_client_id_is_validated() {
    assert_eq!(
        clean_collaboration_client_id(Some("client_owner_123".into())),
        Some("client_owner_123".into()),
    );
    assert_eq!(clean_collaboration_client_id(Some("short".into())), None);
    assert_eq!(
        clean_collaboration_client_id(Some("invalid client id!".into())),
        None,
    );
}

#[test]
fn workspace_watch_authentication_accepts_a_minimal_client_message() {
    let message = serde_json::from_str::<WorkspaceWatchClientMessage>(
        r#"{"type":"authenticate","access_token":null,"client_id":"workspace_watch_123"}"#,
    )
    .expect("workspace watch authentication should parse");

    match message {
        WorkspaceWatchClientMessage::Authenticate {
            access_token,
            client_id,
        } => {
            assert!(access_token.is_none());
            assert_eq!(client_id.as_deref(), Some("workspace_watch_123"));
        }
        WorkspaceWatchClientMessage::Ping { .. } => panic!("unexpected ping message"),
    }
}

async fn password_workspace(ldap: bool) -> SharedState {
    let db = crate::database::Database::connect("sqlite::memory:", 1)
        .await
        .unwrap();
    crate::run_migrations(&db).await.unwrap();
    let ldap = ldap.then(|| crate::auth::ldap::LdapConfig {
        url: "ldap://127.0.0.1:1".into(),
        starttls: false,
        bind_dn: String::new(),
        bind_password: String::new(),
        base_dn: String::new(),
        user_filter: String::new(),
        username_attribute: String::new(),
        email_attribute: String::new(),
        display_name_attribute: String::new(),
        external_id_attribute: String::new(),
        organization: String::new(),
        provider: String::new(),
        email_required: true,
        link_existing_by_email: false,
        tls_verify: true,
        connect_timeout_seconds: 1,
        operation_timeout_seconds: 1,
    });
    db::create_workspace(&db, "locked", "Locked", Some("old hash"), None)
        .await
        .unwrap();
    db::create_workspace(&db, "open", "Open", None, None)
        .await
        .unwrap();
    std::sync::Arc::new(AppState::new(
        db,
        "test".into(),
        crate::storage::Storage::Local {
            root: std::env::temp_dir().join("rustpad-websocket-tests"),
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
        ldap,
    ))
}

#[tokio::test]
async fn changed_password_ends_write_access_of_open_connections() {
    let state = password_workspace(false).await;
    let access = async || {
        current_resource_access(&state, "workspace", "locked", &[], None, Some("old hash"))
            .await
            .1
    };
    assert!(access().await);
    sqlx::query("UPDATE workspaces SET password_hash = 'new hash' WHERE slug = 'locked'")
        .execute(state.db.pool())
        .await
        .unwrap();
    assert!(!access().await);
}

#[tokio::test]
async fn directory_login_leaves_guests_read_only() {
    for (ldap, expected) in [(false, (true, true)), (true, (true, false))] {
        let state = password_workspace(ldap).await;
        let access = current_resource_access(&state, "workspace", "open", &[], None, None).await;
        assert_eq!(access, expected, "ldap: {ldap}");
    }
}

#[tokio::test]
async fn connection_slots_are_limited_and_released() {
    let mut state = std::sync::Arc::into_inner(password_workspace(false).await).unwrap();
    state.settings.websocket_max_connections_per_client = 2;
    state.settings.websocket_max_connections = 3;
    let first = state.open_connection("ip:203.0.113.1");
    let _second = state.open_connection("ip:203.0.113.1");
    assert!(first.is_some());
    assert!(state.open_connection("ip:203.0.113.1").is_none());
    let _other = state.open_connection("ip:203.0.113.2");
    assert!(state.open_connection("ip:203.0.113.3").is_none());
    drop(first);
    assert!(state.open_connection("ip:203.0.113.1").is_some());
}
