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
