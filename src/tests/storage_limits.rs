/*
 * Copyright (C) 2026 Mateusz Gruszczyński @linuxiarz.pl
 * Source-Available Code / Dual-Licensed.
 *
 * Free for non-commercial and evaluation use under terms of BSL/GPLv3.
 * Commercial or production use requires a valid paid license.
 * See LICENSE file in repository root for details.
 */

use super::tests::{
    accept, account, hand_over, incoming, note_with_content, note_with_file, private_workspace,
    rights, test_state,
};
use super::*;
use std::sync::Arc;

/// State with the given limits in bytes.
async fn limited_state(name: &str, account: i64, unowned: i64, guest_per_day: u64) -> SharedState {
    let mut state = Arc::into_inner(test_state(name).await).unwrap();
    state.settings.storage = db::StorageLimits { account, unowned };
    state.settings.guest_upload_bytes_per_day = guest_per_day;
    Arc::new(state)
}

fn from_address(headers: &HeaderMap, address: &str) -> HeaderMap {
    let mut headers = headers.clone();
    crate::security::resolve_client_address(
        &Default::default(),
        Some(address.parse().unwrap()),
        &mut headers,
    );
    headers
}

async fn upload(
    state: &SharedState,
    headers: &HeaderMap,
    resource: db::FileResource,
    size: usize,
) -> Result<String, (StatusCode, String)> {
    let token = match resource {
        db::FileResource::Note(id) => db::note_file_token(&state.db, id).await.unwrap(),
        db::FileResource::Pad(id) => db::pad_file_token(&state.db, id).await.unwrap(),
    };
    let result = files::store_upload(
        state,
        headers,
        resource,
        token,
        "data.txt",
        vec![b'x'; size],
    )
    .await;
    match result {
        Ok(Json(file)) => Ok(file["name"].as_str().unwrap().to_owned()),
        Err(error) => {
            let response = error.into_response();
            let status = response.status();
            let body = axum::body::to_bytes(response.into_body(), 10_000)
                .await
                .unwrap();
            let body: serde_json::Value = serde_json::from_slice(&body).unwrap();
            Err((status, body["error"].as_str().unwrap().to_owned()))
        }
    }
}

async fn used(state: &SharedState, user_id: i64) -> i64 {
    db::storage_used(&state.db, db::StorageOwner::Account(user_id))
        .await
        .unwrap()
}

#[tokio::test]
async fn files_count_towards_the_owner_up_to_the_exact_limit() {
    let state = limited_state("quota-owner", 10, 0, 0).await;
    let (alice_id, alice) = account(&state, "alice").await;
    let (bob_id, bob) = account(&state, "bob").await;
    let workspace = private_workspace(&state, alice_id, "alice-space").await;
    let note = note_with_content(&state, &workspace, "plan", "alice", "text").await;
    let resource = db::FileResource::Note(note.id);

    assert_eq!(
        upload(&state, &alice, resource, 4).await.unwrap(),
        "data.txt"
    );
    // Somebody else's file takes the owner's space and gets its own name.
    let second = upload(&state, &bob, resource, 6).await.unwrap();
    assert_ne!(second, "data.txt");
    assert_eq!(
        (used(&state, alice_id).await, used(&state, bob_id).await),
        (10, 0)
    );

    let (status, message) = upload(&state, &alice, resource, 1).await.unwrap_err();
    assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE);
    assert!(message.contains("MB of"), "{message}");
    // Only the owner learns how much space is used.
    let (_, message) = upload(&state, &bob, resource, 1).await.unwrap_err();
    assert!(!message.chars().any(|c| c.is_ascii_digit()), "{message}");

    // Archived files still take space; deleting a file or the note returns it.
    db::archive_note(&state.db, note.id).await.unwrap();
    assert_eq!(used(&state, alice_id).await, 10);
    let file = &db::list_note_files(&state.db, note.id).await.unwrap()[0];
    db::delete_note_file(&state.db, note.id, file.id)
        .await
        .unwrap();
    assert_eq!(used(&state, alice_id).await, 10 - file.size_bytes);
    db::delete_note(&state.db, note.id).await.unwrap();
    assert_eq!(used(&state, alice_id).await, 0);
}

#[tokio::test]
async fn failed_and_interrupted_uploads_return_the_space() {
    let mut state = Arc::into_inner(limited_state("quota-failure", 10, 0, 0).await).unwrap();
    // A file in place of the directory makes every write fail.
    let root = std::env::temp_dir().join(format!("rustpad-quota-{}", db::random_suffix(8)));
    std::fs::write(&root, b"").unwrap();
    state.storage = crate::storage::Storage::Local { root: root.clone() };
    let state = Arc::new(state);
    let (alice_id, alice) = account(&state, "alice").await;
    let workspace = private_workspace(&state, alice_id, "alice-space").await;
    let note = note_with_content(&state, &workspace, "plan", "alice", "text").await;
    let resource = db::FileResource::Note(note.id);

    let (status, _) = upload(&state, &alice, resource, 10).await.unwrap_err();
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(used(&state, alice_id).await, 0);
    assert!(
        db::list_note_files(&state.db, note.id)
            .await
            .unwrap()
            .is_empty()
    );
    std::fs::remove_file(&root).unwrap();

    // Space reserved by a server that stopped is released after an hour.
    sqlx::query("INSERT INTO storage_reservations (id, owner_id, resource_kind, resource_id, filename, size_bytes, created_at) VALUES ('old', ?, 'note', ?, 'data.txt', 10, 1)")
        .bind(alice_id)
        .bind(note.id)
        .execute(state.db.pool())
        .await
        .unwrap();
    upload(&state, &alice, resource, 10).await.unwrap();
    assert_eq!(used(&state, alice_id).await, 10);
}

#[tokio::test]
async fn simultaneous_uploads_cannot_exceed_the_limit_together() {
    let directory = std::env::temp_dir().join(format!("rustpad-quota-{}", db::random_suffix(8)));
    std::fs::create_dir(&directory).unwrap();
    let url = format!("sqlite://{}/test.db?mode=rwc", directory.display());
    let database = crate::database::Database::connect(&url, 8).await.unwrap();
    crate::run_migrations(&database).await.unwrap();
    let mut state = Arc::into_inner(limited_state("quota-race", 50, 0, 0).await).unwrap();
    state.db = database;
    let state = Arc::new(state);
    let (alice_id, alice) = account(&state, "alice").await;
    let workspace = private_workspace(&state, alice_id, "alice-space").await;
    let note = note_with_content(&state, &workspace, "plan", "alice", "text").await;

    let uploads = (0..12).map(|_| upload(&state, &alice, db::FileResource::Note(note.id), 10));
    let results = futures_util::future::join_all(uploads).await;
    let names: std::collections::HashSet<_> = results.iter().flatten().collect();
    assert_eq!(names.len(), 5, "{results:?}");
    assert_eq!(used(&state, alice_id).await, 50);
    state.db.pool().close().await;
    std::fs::remove_dir_all(&directory).unwrap();
}

#[tokio::test]
async fn upload_does_not_follow_a_note_to_its_new_owner() {
    let state = limited_state("quota-token", 10, 0, 0).await;
    let (alice_id, _) = account(&state, "alice").await;
    let (bob_id, _) = account(&state, "bob").await;
    let workspace = private_workspace(&state, alice_id, "alice-space").await;
    let target = private_workspace(&state, bob_id, "bob-space").await;
    let owner = db::StorageOwner::Account(alice_id);
    // The address of the files changes, or only the owner.
    for (slug, change) in [
        (
            "first",
            "file_token = 'n_changed', workspace_id = workspace_id + 0 * ?",
        ),
        ("second", "workspace_id = ?"),
    ] {
        let note = note_with_content(&state, &workspace, slug, "alice", "text").await;
        let resource = db::FileResource::Note(note.id);
        let token = db::note_file_token(&state.db, note.id).await.unwrap();
        let file = db::NewFile {
            filename: "data.txt",
            alternative: "data-1.txt",
            size_bytes: 3,
        };
        let limits = state.settings.storage;
        let db::Reservation::Ready { id, filename } =
            db::reserve_upload(&state.db, limits, owner, resource, file)
                .await
                .unwrap()
        else {
            panic!("the file fits");
        };
        sqlx::query(&format!("UPDATE notes SET {change} WHERE id = ?"))
            .bind(target.id)
            .bind(note.id)
            .execute(state.db.pool())
            .await
            .unwrap();
        let stored = db::StoredFile {
            filename: &filename,
            url: "/f/old/data.txt",
            mime_type: "text/plain",
            size_bytes: 3,
        };
        let finished = db::finish_upload(&state.db, &id, owner, resource, &token, &stored)
            .await
            .unwrap();
        assert!(!finished, "{slug}");
        db::cancel_upload(&state.db, &id).await.unwrap();
    }
    assert_eq!(
        (used(&state, alice_id).await, used(&state, bob_id).await),
        (0, 0)
    );
}

#[tokio::test]
async fn new_owner_needs_room_for_a_handed_over_note() {
    let state = limited_state("quota-transfer", 10, 0, 0).await;
    let (alice_id, alice) = account(&state, "alice").await;
    let (bob_id, bob) = account(&state, "bob").await;
    let source = private_workspace(&state, alice_id, "alice-space").await;
    let second = private_workspace(&state, alice_id, "alice-second").await;
    let target = private_workspace(&state, bob_id, "bob-space").await;
    let note = note_with_content(&state, &source, "plan", "alice", "text").await;
    let token = note_with_file(&state, &note, source.id).await;
    let other = note_with_content(&state, &target, "other", "bob", "text").await;
    let other = db::FileResource::Note(other.id);
    upload(&state, &bob, other, 5).await.unwrap();

    let _ = hand_over(&state, &alice, "alice-space", "plan", "bob")
        .await
        .unwrap();
    let id = incoming(&state, &bob).await.transfers[0].id;
    for (destination, slug) in [("workspace", Some("bob-space")), ("pad", None)] {
        let error = accept(&state, &bob, id, destination, slug)
            .await
            .unwrap_err();
        assert_eq!(
            error.into_response().status(),
            StatusCode::PAYLOAD_TOO_LARGE
        );
    }
    // Nothing changed: the offer, the note and the address of its file are the same.
    assert_eq!(incoming(&state, &bob).await.transfers.len(), 1);
    let kept = db::find_note(&state.db, source.id, "plan").await.unwrap();
    assert_eq!(kept.unwrap().id, note.id);
    let kept_token = db::note_file_token(&state.db, note.id).await.unwrap();
    assert_eq!(kept_token, token);
    assert_eq!(
        (used(&state, alice_id).await, used(&state, bob_id).await),
        (6, 5)
    );

    // The decisive check is the one made together with the change.
    let files = db::list_note_files(&state.db, note.id).await.unwrap();
    let outcome = db::relocate_note(
        &state.db,
        &db::Relocation {
            note_id: note.id,
            source_workspace_id: source.id,
            target: db::RelocationTarget::Move {
                workspace_id: target.id,
                slug: "plan",
            },
            transfer_id: Some(id),
            user_id: bob_id,
            new_owner: Some("bob"),
            new_file_token: None,
            old_file_token: None,
            files: &files,
            keep_archived: false,
            source_owner: db::StorageOwner::Account(alice_id),
            target_owner: db::StorageOwner::Account(bob_id),
            storage_limits: state.settings.storage,
        },
    )
    .await
    .unwrap();
    assert_eq!(outcome, db::RelocationOutcome::StorageFull);
    assert_eq!(incoming(&state, &bob).await.transfers.len(), 1);

    // An owner above the limit can still reorganize notes, but not add files.
    let mut state = Arc::into_inner(state).unwrap();
    state.settings.storage.account = 5;
    let state = Arc::new(state);
    let _ = move_note(
        State(state.clone()),
        alice.clone(),
        Path(("alice-space".into(), "plan".into())),
        Json(MoveNoteRequest {
            workspace_slug: "alice-second".into(),
            password: None,
            access_token: None,
        }),
    )
    .await
    .unwrap();
    assert!(
        db::find_note(&state.db, second.id, "plan")
            .await
            .unwrap()
            .is_some()
    );
    assert!(
        upload(&state, &alice, db::FileResource::Note(note.id), 1)
            .await
            .is_err()
    );
}

#[tokio::test]
async fn archived_original_stays_in_the_senders_space() {
    let state = limited_state("quota-archive", 12, 0, 0).await;
    let (alice_id, _) = account(&state, "alice").await;
    let (bob_id, bob) = account(&state, "bob").await;
    let (carol_id, carol) = account(&state, "carol").await;
    let source = private_workspace(&state, alice_id, "alice-space").await;
    rights(&state, bob_id, "alice-space", "rw").await;
    db::set_workspace_archive_deleted_notes(&state.db, source.id, true)
        .await
        .unwrap();
    let note = note_with_content(&state, &source, "plan", "alice", "text").await;
    note_with_file(&state, &note, source.id).await;
    let _ = hand_over(&state, &bob, "alice-space", "plan", "carol")
        .await
        .unwrap();
    let id = incoming(&state, &carol).await.transfers[0].id;
    let _ = accept(&state, &carol, id, "pad", None).await.unwrap();
    assert_eq!(
        (used(&state, alice_id).await, used(&state, carol_id).await),
        (6, 6)
    );
}

#[tokio::test]
async fn documents_without_an_owner_share_one_pool() {
    let state = limited_state("quota-pool", 0, 10, 8).await;
    let pads = [
        db::create_pad(&state.db, "first", "First", None, None)
            .await
            .unwrap(),
        db::create_pad(&state.db, "second", "Second", None, None)
            .await
            .unwrap(),
    ];
    let [first, second] = pads.map(|pad| db::FileResource::Pad(pad.id));
    let guest = from_address(&HeaderMap::new(), "203.0.113.1");
    let other_guest = from_address(&HeaderMap::new(), "203.0.113.2");

    upload(&state, &guest, first, 6).await.unwrap();
    // The daily limit of one address, then the pool shared by all.
    let (status, _) = upload(&state, &guest, second, 3).await.unwrap_err();
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
    let (status, _) = upload(&state, &other_guest, second, 5).await.unwrap_err();
    assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE);
    // The refused file did not use up the daily limit.
    upload(&state, &other_guest, second, 4).await.unwrap();
    let pool = db::storage_used(&state.db, db::StorageOwner::Unowned).await;
    assert_eq!(pool.unwrap(), 10);

    // Accounts have no limit here, but a guest's daily limit applies to their notes too.
    let (alice_id, alice) = account(&state, "alice").await;
    let workspace = private_workspace(&state, alice_id, "alice-space").await;
    let note = note_with_content(&state, &workspace, "plan", "alice", "text").await;
    let resource = db::FileResource::Note(note.id);
    upload(&state, &alice, resource, 1_000).await.unwrap();
    assert!(upload(&state, &guest, resource, 3).await.is_err());
    upload(&state, &guest, resource, 2).await.unwrap();
    assert_eq!(used(&state, alice_id).await, 1_002);
}

#[tokio::test]
async fn zero_switches_every_limit_off() {
    let state = limited_state("quota-off", 0, 0, 0).await;
    let pad = db::create_pad(&state.db, "open", "Open", None, None)
        .await
        .unwrap();
    let guest = from_address(&HeaderMap::new(), "203.0.113.1");
    for _ in 0..3 {
        upload(&state, &guest, db::FileResource::Pad(pad.id), 100_000)
            .await
            .unwrap();
    }
}

#[tokio::test]
async fn deleting_a_workspace_removes_files_of_archived_notes() {
    let state = limited_state("quota-delete", 0, 0, 0).await;
    let (alice_id, alice) = account(&state, "alice").await;
    let workspace = private_workspace(&state, alice_id, "alice-space").await;
    let note = note_with_content(&state, &workspace, "plan", "alice", "text").await;
    let token = note_with_file(&state, &note, workspace.id).await;
    db::archive_note(&state.db, note.id).await.unwrap();
    let key = crate::storage::object_key("notes", note.id, &token, "plan.txt");
    assert!(state.storage.exists(&key).await.unwrap());
    let request = serde_json::json!({"kind": "workspace", "slug": "alice-space"});
    let deleted = crate::auth::delete_resource(
        State(state.clone()),
        alice,
        Json(serde_json::from_value(request).unwrap()),
    )
    .await;
    assert!(deleted.is_ok());
    assert!(!state.storage.exists(&key).await.unwrap());
}
