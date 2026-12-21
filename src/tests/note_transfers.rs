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

async fn test_state(name: &str) -> SharedState {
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
async fn account(state: &SharedState, nickname: &str) -> (i64, HeaderMap) {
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
        .bind(&token)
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

async fn private_workspace(state: &SharedState, owner_id: i64, slug: &str) -> db::Workspace {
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

async fn note_with_content(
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
        Some(author),
        None,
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

async fn hand_over(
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

async fn incoming(state: &SharedState, headers: &HeaderMap) -> NoteTransferList {
    list_note_transfers(State(state.clone()), headers.clone())
        .await
        .unwrap()
        .0
}

async fn accept(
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
    let pending = db::pending_note_transfers_for_workspace(&state.db, source.id)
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
    assert_eq!(pad.content, content);
    assert_eq!(pad.is_private, 1);
    let owner: i64 = sqlx::query_scalar("SELECT user_id FROM user_pads WHERE pad_id = ?")
        .bind(pad.id)
        .fetch_one(state.db.pool())
        .await
        .unwrap();
    assert_eq!(owner, bob_id);

    // The existing file link now resolves to the pad's copy.
    let file_owner = db::find_file_owner(&state.db, &token)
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
            &token,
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
