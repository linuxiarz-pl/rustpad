/*
 * Copyright (C) 2026 Mateusz Gruszczyński @linuxiarz.pl
 * Source-Available Code / Dual-Licensed.
 *
 * Free for non-commercial and evaluation use under terms of BSL/GPLv3.
 * Commercial or production use requires a valid paid license.
 * See LICENSE file in repository root for details.
 */

use super::*;

fn workspace(password_hash: Option<String>) -> Workspace {
    Workspace {
        id: 1,
        slug: "private-workspace".into(),
        title: "Private workspace".into(),
        password_hash,
        created_at: String::new(),
        updated_at: String::new(),
        is_private: 1,
        archive_deleted_notes: 0,
        created_by_guest_id: None,
    }
}

fn pad(password_hash: Option<String>) -> Pad {
    Pad {
        id: 1,
        slug: "private-pad".into(),
        title: "Private pad".into(),
        content: String::new(),
        password_hash,
        created_at: String::new(),
        updated_at: String::new(),
        is_private: 1,
        created_by_guest_id: None,
    }
}

#[test]
fn missing_password_does_not_grant_password_access() {
    assert!(!verify_workspace_password(&workspace(None), None));
    assert!(!verify_workspace_password(
        &workspace(None),
        Some("anything")
    ));
    assert!(!verify_pad_password(&pad(None), None));
    assert!(!verify_pad_password(&pad(None), Some("anything")));
}

#[test]
fn configured_password_is_verified() {
    let workspace = workspace(Some(hash_password("workspace-secret")));
    assert!(verify_workspace_password(
        &workspace,
        Some("workspace-secret")
    ));
    assert!(!verify_workspace_password(&workspace, Some("wrong")));

    let pad = pad(Some(hash_password("pad-secret")));
    assert!(verify_pad_password(&pad, Some("pad-secret")));
    assert!(!verify_pad_password(&pad, Some("wrong")));
}
