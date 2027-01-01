/*
 * Copyright (C) 2026 Mateusz Gruszczyński @linuxiarz.pl
 * Source-Available Code / Dual-Licensed.
 *
 * Free for non-commercial and evaluation use under terms of BSL/GPLv3.
 * Commercial or production use requires a valid paid license.
 * See LICENSE file in repository root for details.
 */

use super::*;

fn headers_with_guest_id(guest_id: &str) -> HeaderMap {
    let mut headers = HeaderMap::new();
    headers.insert(
        header::COOKIE,
        HeaderValue::from_str(&format!("rustpad_guest_id={guest_id}"))
            .expect("valid cookie header"),
    );
    headers
}

#[test]
fn guest_owner_requires_the_original_browser_identifier() {
    let owner_id = "0123456789abcdef0123456789abcdef";
    let owner_headers = headers_with_guest_id(owner_id);
    let visitor_headers = headers_with_guest_id("fedcba9876543210fedcba9876543210");

    assert!(guest_owner_is_requester(&owner_headers, Some(owner_id)));
    assert!(!guest_owner_is_requester(&visitor_headers, Some(owner_id)));
    assert!(!guest_owner_is_requester(&HeaderMap::new(), Some(owner_id)));
}

#[test]
fn invalid_guest_identifier_does_not_grant_ownership() {
    let headers = headers_with_guest_id("too-short");
    assert!(!guest_owner_is_requester(&headers, Some("too-short")));
}

#[test]
fn only_an_owner_can_set_the_first_password() {
    assert!(can_set_resource_password(false, true, false));
    assert!(can_set_resource_password(false, false, true));
    assert!(!can_set_resource_password(false, false, false));
    assert!(!can_set_resource_password(true, true, true));
}

#[test]
fn settings_allow_owner_or_verified_password_holder() {
    assert!(can_manage_resource_settings(true, false, false));
    assert!(can_manage_resource_settings(false, true, false));
    assert!(can_manage_resource_settings(false, false, true));
    assert!(!can_manage_resource_settings(false, false, false));
}

#[test]
fn workspace_note_deletion_follows_rw_protection_rules() {
    assert!(can_delete_workspace_note(AccessLevel::Write, false, false));
    assert!(can_delete_workspace_note(AccessLevel::Write, true, true));
    assert!(!can_delete_workspace_note(AccessLevel::Write, true, false));
    assert!(!can_delete_workspace_note(AccessLevel::Read, false, true));
    assert!(!can_delete_workspace_note(AccessLevel::None, false, true));
}

async fn locked_resources_state() -> SharedState {
    let db = crate::database::Database::connect("sqlite::memory:", 1)
        .await
        .expect("test database");
    crate::run_migrations(&db).await.expect("test migrations");
    let state = std::sync::Arc::new(crate::state::AppState::new(
        db,
        "test".into(),
        crate::storage::Storage::Local {
            root: std::env::temp_dir().join("rustpad-locked-resource-tests"),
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
    ));
    let workspace = db::create_workspace(
        &state.db,
        "locked-workspace",
        "Hidden workspace",
        Some(&db::hash_password("test-password")),
        None,
    )
    .await
    .unwrap();
    db::create_note(
        &state.db,
        workspace.id,
        "locked-note",
        "Hidden note",
        false,
        db::NoteCreator::default(),
    )
    .await
    .unwrap();
    db::create_pad(
        &state.db,
        "locked-pad",
        "Hidden pad",
        Some(&db::hash_password("test-password")),
        None,
    )
    .await
    .unwrap();
    state
}

async fn resource_details(state: &SharedState, headers: &HeaderMap) -> [serde_json::Value; 3] {
    let Ok(Json(workspace)) = workspace_info(
        State(state.clone()),
        headers.clone(),
        Path("locked-workspace".into()),
    )
    .await
    else {
        panic!("workspace details failed");
    };
    let Ok(Json(note)) = note_info(
        State(state.clone()),
        headers.clone(),
        Path(("locked-workspace".into(), "locked-note".into())),
    )
    .await
    else {
        panic!("note details failed");
    };
    let Ok(Json(pad)) = pad_info(
        State(state.clone()),
        headers.clone(),
        Path("locked-pad".into()),
    )
    .await
    else {
        panic!("pad details failed");
    };
    [
        serde_json::to_value(workspace).unwrap(),
        serde_json::to_value(note).unwrap(),
        serde_json::to_value(pad).unwrap(),
    ]
}

async fn published_pages(state: &SharedState) -> i64 {
    sqlx::query_scalar("SELECT COUNT(*) FROM published_pages")
        .fetch_one(state.db.pool())
        .await
        .unwrap()
}

#[tokio::test]
async fn locked_resources_return_only_password_prompt_details() {
    let state = locked_resources_state().await;
    sqlx::query("DELETE FROM published_pages")
        .execute(state.db.pool())
        .await
        .unwrap();

    let details = resource_details(&state, &HeaderMap::new()).await;
    for (details, slug) in details
        .iter()
        .zip(["locked-workspace", "locked-note", "locked-pad"])
    {
        assert_eq!(
            *details,
            serde_json::json!({"slug": slug, "protected": true, "access_level": "none"})
        );
    }
    assert_eq!(published_pages(&state).await, 0);
}

#[tokio::test]
async fn unlocked_resources_return_full_details() {
    let state = locked_resources_state().await;
    let mut cookies = Vec::new();
    for (kind, slug) in [("workspace", "locked-workspace"), ("pad", "locked-pad")] {
        let response = create_resource_access_token(
            State(state.clone()),
            HeaderMap::new(),
            Json(
                serde_json::from_value(serde_json::json!({
                    "kind": kind, "slug": slug, "password": "test-password"
                }))
                .unwrap(),
            ),
        )
        .await;
        let Ok(response) = response else {
            panic!("password was not accepted");
        };
        for cookie in response.headers().get_all(header::SET_COOKIE) {
            cookies.push(
                cookie
                    .to_str()
                    .unwrap()
                    .split(';')
                    .next()
                    .unwrap()
                    .to_string(),
            );
        }
    }
    let mut headers = HeaderMap::new();
    headers.insert(
        header::COOKIE,
        HeaderValue::from_str(&cookies.join("; ")).unwrap(),
    );

    let [workspace, note, pad] = resource_details(&state, &headers).await;
    for (details, title) in [
        (&workspace, "Hidden workspace"),
        (&note, "Hidden note"),
        (&pad, "Hidden pad"),
    ] {
        assert_eq!(details["title"], title);
        assert_eq!(details["access_level"], "write");
        assert_eq!(details["protected"], true);
    }
    assert_eq!(note["workspace_title"], "Hidden workspace");
    assert_eq!(note["public_page_enabled"], true);
    assert_eq!(pad["public_page_enabled"], true);
    assert_eq!(published_pages(&state).await, 2);
}
