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
fn every_backend_has_explicit_queries() {
    for query in [
        Q001,
        Q003,
        Q004,
        Q011,
        Q021,
        Q033,
        USER_LIST_WORKSPACES,
        USER_LIST_PADS,
        USER_FAVORITE_PAD_INSERT,
        USER_FAVORITE_PAD_DELETE,
        USER_FAVORITE_PAD_EXISTS,
        USER_FAVORITE_PAD_LIST,
        USER_FAVORITE_NOTE_INSERT,
        USER_FAVORITE_NOTE_DELETE,
        USER_FAVORITE_NOTE_EXISTS,
        USER_FAVORITE_NOTE_LIST,
        USER_FAVORITE_NOTE_IDS_BY_WORKSPACE,
        USER_FAVORITE_PADS_DELETE_BY_USER,
        USER_FAVORITE_NOTES_DELETE_BY_USER,
        WORKSPACE_SET_ARCHIVE_DELETED_NOTES,
        NOTE_ARCHIVE,
        NOTE_SLUG_EXISTS_ANY,
        RESOURCE_ACCESS_TOKENS_DELETE_BY_TOKEN_HASH,
        RESOURCE_PERMISSIONS_DELETE_BY_RESOURCE,
        SHARE_INVITATIONS_DELETE_BY_RESOURCE,
        SHARE_SESSIONS_DELETE_BY_RESOURCE,
        SHARE_LINKS_DELETE_BY_RESOURCE,
        SHARE_LINK_SESSION_SOURCE,
        SHARE_SESSION_INSERT,
        SHARE_SESSION_PERMISSION,
        SHARE_SESSIONS_DELETE_BY_LINK,
        SHARE_SESSIONS_DELETE_EXPIRED,
        PAD_PUBLIC_PAGE_DISABLED,
        NOTE_PUBLIC_PAGE_DISABLED,
        SHARE_SESSION_LINK,
        AUTH_DELETE_OTHER_SESSIONS_BY_USER,
        AUTH_PLAIN_SESSION_TOKENS,
        AUTH_REPLACE_SESSION_TOKEN,
        AUTH_DELETE_EXPIRED_SESSIONS,
        AUTH_SESSION_CREATED_AT,
    ] {
        assert!(!get(DatabaseKind::Sqlite, query).is_empty());
        assert!(!get(DatabaseKind::Postgres, query).is_empty());
        assert!(!get(DatabaseKind::MySql, query).is_empty());
    }
}
