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

pub(super) async fn test_state(name: &str) -> SharedState {
    let db = Database::connect("sqlite::memory:", 1)
        .await
        .expect("test database");
    crate::run_migrations(&db).await.expect("test migrations");
    let root = std::env::temp_dir().join(format!(
        "rustpad-note-transfer-{name}-{}",
        db::random_suffix(8)
    ));
    Arc::new(AppState::new(
        db,
        "test".into(),
        Storage::Local { root },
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

/// Creates a confirmed account with an active session and returns (id, session headers).
pub(super) async fn account(state: &SharedState, nickname: &str) -> (i64, HeaderMap) {
    let email = format!("{nickname}@example.test");
    sqlx::query(
        "INSERT INTO users (nickname, nickname_key, email, email_key, password_hash, confirmed_at) VALUES (?, ?, ?, ?, 'hash', CURRENT_TIMESTAMP)",
    )
    .bind(nickname)
    .bind(nickname.to_lowercase())
    .bind(&email)
    .bind(&email)
    .execute(state.db.pool())
    .await
    .unwrap();
    let id: i64 = sqlx::query_scalar("SELECT id FROM users WHERE nickname = ?")
        .bind(nickname)
        .fetch_one(state.db.pool())
        .await
        .unwrap();
    let token = format!("session-{nickname}");
    sqlx::query("INSERT INTO user_sessions (token, user_id, expires_at) VALUES (?, ?, ?)")
        .bind(crate::auth::session_token_key(&token))
        .bind(id)
        .bind((Utc::now() + Duration::days(7)).to_rfc3339())
        .execute(state.db.pool())
        .await
        .unwrap();
    let mut headers = HeaderMap::new();
    headers.insert(
        header::COOKIE,
        HeaderValue::from_str(&format!("{}={token}", crate::security::SESSION_COOKIE)).unwrap(),
    );
    (id, headers)
}

pub(super) async fn private_workspace(
    state: &SharedState,
    owner_id: i64,
    slug: &str,
) -> db::Workspace {
    let workspace = db::create_workspace(&state.db, slug, slug, None, None)
        .await
        .unwrap();
    sqlx::query("INSERT INTO user_workspaces (user_id, workspace_id) VALUES (?, ?)")
        .bind(owner_id)
        .bind(workspace.id)
        .execute(state.db.pool())
        .await
        .unwrap();
    sqlx::query("UPDATE workspaces SET is_private = 1 WHERE id = ?")
        .bind(workspace.id)
        .execute(state.db.pool())
        .await
        .unwrap();
    db::find_workspace(&state.db, slug).await.unwrap().unwrap()
}

pub(super) async fn note_with_content(
    state: &SharedState,
    workspace: &db::Workspace,
    slug: &str,
    author: &str,
    content: &str,
) -> db::Note {
    let note = db::create_note(
        &state.db,
        workspace.id,
        slug,
        "Meeting notes",
        false,
        db::NoteCreator {
            name: Some(author),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    db::save_revision(
        &state.db,
        note.id,
        workspace.id,
        content,
        Some(author),
        "[]",
    )
    .await
    .unwrap();
    db::find_note(&state.db, workspace.id, slug)
        .await
        .unwrap()
        .unwrap()
}

pub(super) async fn hand_over(
    state: &SharedState,
    headers: &HeaderMap,
    workspace: &str,
    note: &str,
    recipient: &str,
) -> Result<Json<serde_json::Value>, ApiError> {
    transfer_note(
        State(state.clone()),
        headers.clone(),
        Path((workspace.into(), note.into())),
        Json(NoteTransferRequest {
            recipient: recipient.into(),
            password: None,
            access_token: None,
        }),
    )
    .await
}

pub(super) async fn incoming(state: &SharedState, headers: &HeaderMap) -> NoteTransferList {
    list_note_transfers(State(state.clone()), headers.clone())
        .await
        .unwrap()
        .0
}

pub(super) async fn accept(
    state: &SharedState,
    headers: &HeaderMap,
    id: i64,
    destination: &str,
    workspace_slug: Option<&str>,
) -> Result<Json<serde_json::Value>, ApiError> {
    accept_note_transfer(
        State(state.clone()),
        headers.clone(),
        Path(id),
        Json(AcceptNoteTransferRequest {
            destination: destination.into(),
            workspace_slug: workspace_slug.map(Into::into),
        }),
    )
    .await
}

#[tokio::test]
async fn accepted_note_moves_into_recipient_workspace() {
    let state = test_state("workspace").await;
    let (alice_id, alice) = account(&state, "alice").await;
    let (bob_id, bob) = account(&state, "bob").await;
    let source = private_workspace(&state, alice_id, "alice-space").await;
    let target = private_workspace(&state, bob_id, "bob-space").await;
    let note = note_with_content(&state, &source, "meeting", "bob", "# Bob's notes").await;

    let response = hand_over(&state, &alice, "alice-space", "meeting", "bob@example.test")
        .await
        .unwrap();
    assert_eq!(response.0["recipient"], "bob");
    assert_eq!(response.0["email_sent"], false);
    let pending = db::pending_note_transfers_for_workspace(&state.db, source.id, 14)
        .await
        .unwrap();
    assert_eq!(pending.get(&note.id).map(String::as_str), Some("bob"));

    // The note stays with the sender until the recipient decides.
    assert!(
        db::find_note(&state.db, source.id, "meeting")
            .await
            .unwrap()
            .is_some()
    );

    let list = incoming(&state, &bob).await;
    assert_eq!(list.transfers.len(), 1);
    assert_eq!(list.transfers[0].note_title, "Meeting notes");
    assert_eq!(list.transfers[0].sender, "alice");
    assert_eq!(list.destinations.len(), 1);
    assert_eq!(list.destinations[0].slug, "bob-space");
    assert!(incoming(&state, &alice).await.transfers.is_empty());

    let id = list.transfers[0].id;
    let accepted = accept(&state, &bob, id, "workspace", Some("bob-space"))
        .await
        .unwrap();
    assert_eq!(accepted.0["url"], "/w/bob-space/n/meeting");

    assert!(
        db::find_note(&state.db, source.id, "meeting")
            .await
            .unwrap()
            .is_none()
    );
    let moved = db::find_note(&state.db, target.id, "meeting")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(moved.id, note.id);
    assert_eq!(moved.content, "# Bob's notes");
    assert_eq!(moved.created_by.as_deref(), Some("bob"));
    assert_eq!(
        db::list_revisions(&state.db, note.id).await.unwrap().len(),
        1
    );
    assert!(incoming(&state, &bob).await.transfers.is_empty());
}

#[tokio::test]
async fn accepted_note_becomes_private_single_note_with_files() {
    let state = test_state("pad").await;
    let (alice_id, alice) = account(&state, "alice").await;
    let (bob_id, bob) = account(&state, "bob").await;
    let source = private_workspace(&state, alice_id, "alice-space").await;
    let note = note_with_content(&state, &source, "meeting", "alice", "placeholder").await;

    let token = db::note_file_token(&state.db, note.id).await.unwrap();
    let url = crate::file_urls::stored_file_path(&token, "diagram.png");
    state
        .storage
        .put(
            &crate::storage::object_key("notes", note.id, &token, "diagram.png"),
            bytes::Bytes::from_static(b"png-bytes"),
            "image/png",
            "no-cache",
        )
        .await
        .unwrap();
    db::register_note_file(&state.db, note.id, "diagram.png", &url, "image/png", 9)
        .await
        .unwrap();
    let content = format!("![diagram]({url})");
    db::save_revision(&state.db, note.id, source.id, &content, Some("alice"), "[]")
        .await
        .unwrap();

    let _ = hand_over(&state, &alice, "alice-space", "meeting", "bob")
        .await
        .unwrap();
    let id = incoming(&state, &bob).await.transfers[0].id;
    let accepted = accept(&state, &bob, id, "pad", None).await.unwrap();
    assert_eq!(accepted.0["url"], "/p/meeting-notes");

    assert!(
        db::find_note(&state.db, source.id, "meeting")
            .await
            .unwrap()
            .is_none()
    );
    let pad = db::find_pad(&state.db, "meeting-notes")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(pad.title, "Meeting notes");
    // The recipient gets a new file address, so links known to others stop working.
    let new_token = db::pad_file_token(&state.db, pad.id).await.unwrap();
    assert_ne!(new_token, token);
    assert_eq!(new_token.len(), token.len());
    assert_eq!(pad.content, content.replace(&token, &new_token));
    assert_eq!(pad.is_private, 1);
    let owner: i64 = sqlx::query_scalar("SELECT user_id FROM user_pads WHERE pad_id = ?")
        .bind(pad.id)
        .fetch_one(state.db.pool())
        .await
        .unwrap();
    assert_eq!(owner, bob_id);

    assert!(
        db::find_file_owner(&state.db, &token)
            .await
            .unwrap()
            .is_none()
    );
    let file_owner = db::find_file_owner(&state.db, &new_token)
        .await
        .unwrap()
        .unwrap();
    assert!(matches!(file_owner.kind, db::FileOwnerKind::Pad));
    assert_eq!(file_owner.id, pad.id);
    let copied = state
        .storage
        .get(&crate::storage::object_key(
            "pads",
            pad.id,
            &new_token,
            "diagram.png",
        ))
        .await
        .unwrap();
    assert_eq!(&copied[..], b"png-bytes");
    assert!(
        !state
            .storage
            .exists(&crate::storage::object_key(
                "notes",
                note.id,
                &token,
                "diagram.png"
            ))
            .await
            .unwrap()
    );
    assert_eq!(
        db::list_pad_files(&state.db, pad.id).await.unwrap().len(),
        1
    );
}

#[tokio::test]
async fn declined_or_cancelled_transfer_keeps_note_with_sender() {
    let state = test_state("decline").await;
    let (alice_id, alice) = account(&state, "alice").await;
    let (_bob_id, bob) = account(&state, "bob").await;
    let source = private_workspace(&state, alice_id, "alice-space").await;
    note_with_content(&state, &source, "meeting", "alice", "text").await;

    let _ = hand_over(&state, &alice, "alice-space", "meeting", "bob")
        .await
        .unwrap();
    let id = incoming(&state, &bob).await.transfers[0].id;
    let _ = decline_note_transfer(State(state.clone()), bob.clone(), Path(id))
        .await
        .unwrap();
    assert!(incoming(&state, &bob).await.transfers.is_empty());
    assert!(accept(&state, &bob, id, "pad", None).await.is_err());
    assert!(
        db::find_note(&state.db, source.id, "meeting")
            .await
            .unwrap()
            .is_some()
    );

    let _ = hand_over(&state, &alice, "alice-space", "meeting", "bob")
        .await
        .unwrap();
    let cancelled = cancel_note_transfer(
        State(state.clone()),
        alice.clone(),
        Path(("alice-space".into(), "meeting".into())),
        Json(PasswordRequest {
            password: None,
            access_token: None,
        }),
    )
    .await
    .unwrap();
    assert_eq!(cancelled.0["cancelled"], true);
    assert!(incoming(&state, &bob).await.transfers.is_empty());
}

#[tokio::test]
async fn transfers_are_limited_to_authorized_users_and_destinations() {
    let state = test_state("authz").await;
    let (alice_id, alice) = account(&state, "alice").await;
    let (_bob_id, bob) = account(&state, "bob").await;
    let (carol_id, carol) = account(&state, "carol").await;
    let source = private_workspace(&state, alice_id, "alice-space").await;
    private_workspace(&state, carol_id, "carol-space").await;
    note_with_content(&state, &source, "meeting", "alice", "text").await;

    // Guests, people without access and self-transfers are rejected.
    assert!(
        hand_over(&state, &HeaderMap::new(), "alice-space", "meeting", "bob")
            .await
            .is_err()
    );
    assert!(
        hand_over(&state, &carol, "alice-space", "meeting", "bob")
            .await
            .is_err()
    );
    assert!(
        hand_over(&state, &alice, "alice-space", "meeting", "alice")
            .await
            .is_err()
    );
    assert!(
        hand_over(&state, &alice, "alice-space", "meeting", "nobody")
            .await
            .is_err()
    );

    let _ = hand_over(&state, &alice, "alice-space", "meeting", "bob")
        .await
        .unwrap();
    let id = incoming(&state, &bob).await.transfers[0].id;
    // Only the recipient can accept, and only into a workspace they can write to.
    assert!(accept(&state, &carol, id, "pad", None).await.is_err());
    assert!(
        accept(&state, &bob, id, "workspace", Some("carol-space"))
            .await
            .is_err()
    );
    assert!(
        db::find_note(&state.db, source.id, "meeting")
            .await
            .unwrap()
            .is_some()
    );
    assert_eq!(incoming(&state, &bob).await.transfers.len(), 1);
}

#[tokio::test]
async fn note_moves_between_workspaces_the_user_can_write_to() {
    let state = test_state("move").await;
    let (alice_id, alice) = account(&state, "alice").await;
    let (carol_id, carol) = account(&state, "carol").await;
    let first = private_workspace(&state, alice_id, "first-space").await;
    let second = private_workspace(&state, alice_id, "second-space").await;
    private_workspace(&state, carol_id, "carol-space").await;
    let note = note_with_content(&state, &first, "meeting", "alice", "body").await;
    note_with_content(&state, &second, "meeting", "alice", "other").await;

    let move_to = |headers: HeaderMap, target: &'static str| {
        let state = state.clone();
        async move {
            move_note(
                State(state),
                headers,
                Path(("first-space".into(), "meeting".into())),
                Json(MoveNoteRequest {
                    workspace_slug: target.into(),
                    password: None,
                    access_token: None,
                }),
            )
            .await
        }
    };

    // No write access to the destination, the same workspace, or no access to the note.
    assert!(move_to(alice.clone(), "carol-space").await.is_err());
    assert!(move_to(alice.clone(), "first-space").await.is_err());
    assert!(move_to(carol.clone(), "carol-space").await.is_err());

    let moved = move_to(alice.clone(), "second-space").await.unwrap();
    let url = moved.0["url"].as_str().unwrap().to_owned();
    assert!(url.starts_with("/w/second-space/n/meeting-"));
    assert!(
        db::find_note(&state.db, first.id, "meeting")
            .await
            .unwrap()
            .is_none()
    );
    let slug = url.rsplit('/').next().unwrap();
    let moved = db::find_note(&state.db, second.id, slug)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(moved.id, note.id);
    assert_eq!(moved.content, "body");
    assert_eq!(moved.created_by.as_deref(), Some("alice"));
}

pub(super) async fn rights(state: &SharedState, user_id: i64, workspace: &str, permission: &str) {
    sqlx::query(queries::get(
        state.db.kind(),
        queries::RESOURCE_PERMISSION_INSERT,
    ))
    .bind("workspace")
    .bind(workspace)
    .bind(user_id)
    .bind(permission)
    .execute(state.db.pool())
    .await
    .unwrap();
}

pub(super) async fn note_with_file(
    state: &SharedState,
    note: &db::Note,
    workspace_id: i64,
) -> String {
    let token = db::note_file_token(&state.db, note.id).await.unwrap();
    let url = crate::file_urls::stored_file_path(&token, "plan.txt");
    state
        .storage
        .put(
            &crate::storage::object_key("notes", note.id, &token, "plan.txt"),
            bytes::Bytes::from_static(b"secret"),
            "text/plain",
            "no-cache",
        )
        .await
        .unwrap();
    db::register_note_file(&state.db, note.id, "plan.txt", &url, "text/plain", 6)
        .await
        .unwrap();
    db::save_revision(
        &state.db,
        note.id,
        workspace_id,
        &format!("[plan]({url})"),
        Some("alice"),
        "[]",
    )
    .await
    .unwrap();
    token
}

#[tokio::test]
async fn sender_rights_are_checked_again_on_acceptance() {
    let state = test_state("revoked").await;
    let (alice_id, _alice) = account(&state, "alice").await;
    let (carol_id, carol) = account(&state, "carol").await;
    let (_bob_id, bob) = account(&state, "bob").await;
    let source = private_workspace(&state, alice_id, "alice-space").await;
    note_with_content(&state, &source, "meeting", "alice", "text").await;
    rights(&state, carol_id, "alice-space", "rw").await;
    let _ = hand_over(&state, &carol, "alice-space", "meeting", "bob")
        .await
        .unwrap();
    let id = incoming(&state, &bob).await.transfers[0].id;

    sqlx::query("DELETE FROM resource_permissions WHERE user_id = ?")
        .bind(carol_id)
        .execute(state.db.pool())
        .await
        .unwrap();
    assert!(accept(&state, &bob, id, "pad", None).await.is_err());
    assert!(
        db::find_note(&state.db, source.id, "meeting")
            .await
            .unwrap()
            .is_some()
    );

    // The same offer works again once the sender may edit the workspace.
    rights(&state, carol_id, "alice-space", "rw").await;
    sqlx::query("UPDATE users SET is_active = 0 WHERE id = ?")
        .bind(carol_id)
        .execute(state.db.pool())
        .await
        .unwrap();
    assert!(accept(&state, &bob, id, "pad", None).await.is_err());
    sqlx::query("UPDATE users SET is_active = 1 WHERE id = ?")
        .bind(carol_id)
        .execute(state.db.pool())
        .await
        .unwrap();
    assert!(accept(&state, &bob, id, "pad", None).await.is_ok());
}

#[tokio::test]
async fn password_and_share_link_senders_lose_the_right_with_them() {
    let state = test_state("basis").await;
    let (_carol_id, mut carol) = account(&state, "carol").await;
    let (_bob_id, bob) = account(&state, "bob").await;
    let workspace = db::create_workspace(
        &state.db,
        "locked",
        "locked",
        Some(&db::hash_password("first-password")),
        None,
    )
    .await
    .unwrap();
    note_with_content(&state, &workspace, "one", "x", "text").await;
    note_with_content(&state, &workspace, "two", "x", "text").await;

    let _ = transfer_note(
        State(state.clone()),
        carol.clone(),
        Path(("locked".into(), "one".into())),
        Json(NoteTransferRequest {
            recipient: "bob".into(),
            password: Some("first-password".into()),
            access_token: None,
        }),
    )
    .await
    .unwrap();
    let by_password = incoming(&state, &bob).await.transfers[0].id;

    let link = "b".repeat(64);
    sqlx::query("INSERT INTO resource_share_links (token_hash, resource_kind, resource_slug, permission, created_by) VALUES (?, 'workspace', 'locked', 'rw', 1)")
        .bind(hex::encode(Sha256::digest(link.as_bytes())))
        .execute(state.db.pool())
        .await
        .unwrap();
    carol.insert(
        header::AUTHORIZATION,
        HeaderValue::from_str(&format!("Bearer {link}")).unwrap(),
    );
    let _ = hand_over(&state, &carol, "locked", "two", "bob")
        .await
        .unwrap();
    let by_link = incoming(&state, &bob).await.transfers[0].id;
    assert_ne!(by_link, by_password);

    let new_hash = db::hash_password("second-password");
    db::set_workspace_password(&state.db, "locked", Some(&new_hash))
        .await
        .unwrap();
    assert!(
        accept(&state, &bob, by_password, "pad", None)
            .await
            .is_err()
    );
    assert!(accept(&state, &bob, by_link, "pad", None).await.is_ok());
}

#[tokio::test]
async fn expired_transfers_are_neither_listed_nor_accepted() {
    let state = test_state("expired").await;
    let (alice_id, alice) = account(&state, "alice").await;
    let (_bob_id, bob) = account(&state, "bob").await;
    let source = private_workspace(&state, alice_id, "alice-space").await;
    note_with_content(&state, &source, "meeting", "alice", "text").await;
    let _ = hand_over(&state, &alice, "alice-space", "meeting", "bob")
        .await
        .unwrap();
    let id = incoming(&state, &bob).await.transfers[0].id;
    sqlx::query("UPDATE note_transfers SET created_at = datetime('now', '-15 days')")
        .execute(state.db.pool())
        .await
        .unwrap();
    assert!(incoming(&state, &bob).await.transfers.is_empty());
    assert!(accept(&state, &bob, id, "pad", None).await.is_err());
    assert_eq!(
        db::delete_expired_note_transfers(&state.db, 14)
            .await
            .unwrap(),
        1
    );
}

#[tokio::test]
async fn handed_over_note_gets_new_links_and_stays_in_the_owners_archive() {
    let state = test_state("archive").await;
    let (alice_id, alice) = account(&state, "alice").await;
    let (carol_id, carol) = account(&state, "carol").await;
    let (bob_id, bob) = account(&state, "bob").await;
    let source = private_workspace(&state, alice_id, "alice-space").await;
    let target = private_workspace(&state, bob_id, "bob-space").await;
    sqlx::query("UPDATE workspaces SET archive_deleted_notes = 1 WHERE id = ?")
        .bind(source.id)
        .execute(state.db.pool())
        .await
        .unwrap();
    rights(&state, carol_id, "alice-space", "rw").await;
    let note = note_with_content(&state, &source, "meeting", "alice", "x").await;
    let token = note_with_file(&state, &note, source.id).await;
    db::publish_note(&state.db, note.id).await.unwrap();
    let _ = hand_over(&state, &carol, "alice-space", "meeting", "bob")
        .await
        .unwrap();
    let id = incoming(&state, &bob).await.transfers[0].id;

    // Two simultaneous answers: only one may take the note.
    let (first, second) = tokio::join!(
        accept(&state, &bob, id, "workspace", Some("bob-space")),
        accept(&state, &bob, id, "pad", None),
    );
    assert_eq!(
        [first.is_ok(), second.is_ok()]
            .iter()
            .filter(|ok| **ok)
            .count(),
        1
    );
    let stray: i64 = sqlx::query_scalar(
        "SELECT (SELECT COUNT(*) FROM pads) + (SELECT COUNT(*) FROM notes WHERE workspace_id = ?)",
    )
    .bind(target.id)
    .fetch_one(state.db.pool())
    .await
    .unwrap();
    assert_eq!(stray, 1, "a losing attempt must not leave a copy behind");

    // The owner keeps the original, with its file, in the archive.
    let archived = db::list_archived_notes(&state.db, source.id).await.unwrap();
    assert_eq!(archived.len(), 1);
    assert!(
        state
            .storage
            .exists(&crate::storage::object_key(
                "notes", note.id, &token, "plan.txt"
            ))
            .await
            .unwrap()
    );
    let published: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM published_pages")
        .fetch_one(state.db.pool())
        .await
        .unwrap();
    assert_eq!(published, 0);
    drop(alice);
}

#[tokio::test]
async fn moved_note_changes_its_file_address_and_drops_pending_offers() {
    let state = test_state("rotate").await;
    let (alice_id, alice) = account(&state, "alice").await;
    let (carol_id, _carol) = account(&state, "carol").await;
    let (_bob_id, bob) = account(&state, "bob").await;
    let source = private_workspace(&state, alice_id, "alice-space").await;
    let target = private_workspace(&state, carol_id, "carol-space").await;
    rights(&state, alice_id, "carol-space", "rw").await;
    let note = note_with_content(&state, &source, "meeting", "alice", "x").await;
    let token = note_with_file(&state, &note, source.id).await;
    db::publish_note(&state.db, note.id).await.unwrap();
    let _ = hand_over(&state, &alice, "alice-space", "meeting", "bob")
        .await
        .unwrap();
    let id = incoming(&state, &bob).await.transfers[0].id;
    let mut room = state
        .note_channel("alice-space", "meeting")
        .await
        .subscribe();

    let _ = move_note(
        State(state.clone()),
        alice.clone(),
        Path(("alice-space".into(), "meeting".into())),
        Json(MoveNoteRequest {
            workspace_slug: "carol-space".into(),
            password: None,
            access_token: None,
        }),
    )
    .await
    .unwrap();
    assert!(matches!(
        room.try_recv(),
        Ok(crate::state::RoomEvent::Closed)
    ));
    assert!(accept(&state, &bob, id, "pad", None).await.is_err());

    let moved = db::find_note(&state.db, target.id, "meeting")
        .await
        .unwrap()
        .unwrap();
    let new_token = db::note_file_token(&state.db, note.id).await.unwrap();
    assert_ne!(new_token, token);
    assert!(moved.content.contains(&new_token) && !moved.content.contains(&token));
    let old_links: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM note_revisions WHERE instr(content, ?) > 0")
            .bind(&token)
            .fetch_one(state.db.pool())
            .await
            .unwrap();
    assert_eq!(old_links, 0);
    let key = |token: &str| crate::storage::object_key("notes", note.id, token, "plan.txt");
    assert!(state.storage.exists(&key(&new_token)).await.unwrap());
    assert!(!state.storage.exists(&key(&token)).await.unwrap());
    let published: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM published_pages")
        .fetch_one(state.db.pool())
        .await
        .unwrap();
    assert_eq!(published, 0);

    // A connection still open at the old address cannot write any more.
    let late = db::save_revision(&state.db, note.id, source.id, "late", None, "[]").await;
    assert!(matches!(late, Err(sqlx::Error::RowNotFound)));
}

#[tokio::test]
async fn note_owner_is_the_account_and_not_the_nickname() {
    let state = test_state("owner").await;
    let (alice_id, _) = account(&state, "alice").await;
    let (carol_id, _) = account(&state, "carol").await;
    let (_dave_id, dave) = account(&state, "dave").await;
    let (_bob_id, _bob) = account(&state, "bob").await;
    let source = private_workspace(&state, alice_id, "alice-space").await;
    rights(&state, carol_id, "alice-space", "rw").await;
    rights(&state, _dave_id, "alice-space", "rw").await;
    db::create_note(
        &state.db,
        source.id,
        "locked",
        "Locked",
        true,
        db::NoteCreator {
            name: Some("carol"),
            user_id: Some(carol_id),
            guest_id: None,
        },
    )
    .await
    .unwrap();
    sqlx::query("UPDATE users SET nickname = 'caroline', nickname_key = 'caroline' WHERE id = ?")
        .bind(carol_id)
        .execute(state.db.pool())
        .await
        .unwrap();
    sqlx::query("UPDATE users SET nickname = 'carol', nickname_key = 'carol' WHERE id = ?")
        .bind(_dave_id)
        .execute(state.db.pool())
        .await
        .unwrap();
    assert!(
        hand_over(&state, &dave, "alice-space", "locked", "bob")
            .await
            .is_err()
    );
}
