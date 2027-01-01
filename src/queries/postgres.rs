/*
 * Copyright (C) 2026 Mateusz Gruszczyński @linuxiarz.pl
 * Source-Available Code / Dual-Licensed.
 *
 * Free for non-commercial and evaluation use under terms of BSL/GPLv3.
 * Commercial or production use requires a valid paid license.
 * See LICENSE file in repository root for details.
 */

use super::Query;

pub fn get(query: Query) -> &'static str {
    match query {
        Query::SQLITE_FOREIGN_KEYS_ON => r#"PRAGMA foreign_keys = ON"#,
        Query::SQLITE_JOURNAL_WAL => r#"PRAGMA journal_mode = WAL"#,
        Query::SQLITE_BUSY_TIMEOUT => r#"PRAGMA busy_timeout = 5000"#,
        Query::SQLITE_LAST_INSERT_ID => r#"SELECT last_insert_rowid()"#,
        Query::MYSQL_LAST_INSERT_ID => r#"SELECT LAST_INSERT_ID()"#,
        Query::POSTGRES_NOTE_REVISION_LAST_INSERT_ID => {
            r#"SELECT currval(pg_get_serial_sequence('note_revisions', 'id'))"#
        }
        Query::POSTGRES_PAD_REVISION_LAST_INSERT_ID => {
            r#"SELECT currval(pg_get_serial_sequence('revisions', 'id'))"#
        }
        Query::AUTH_LATEST_CONFIRMATION_CREATED_AT => {
            r#"SELECT created_at FROM account_confirmation_tokens WHERE user_id = $1 ORDER BY created_at DESC LIMIT 1"#
        }
        Query::AUTH_UPDATE_NICKNAME => {
            r#"UPDATE users SET nickname = $1, nickname_key = $2, updated_at = $3 WHERE id = $4"#
        }
        Query::AUTH_UPDATE_EDITOR_COLOR => {
            r#"UPDATE users SET editor_color = $1, updated_at = $2 WHERE id = $3"#
        }
        Query::AUTH_UPDATE_THEME => r#"UPDATE users SET theme = $1, updated_at = $2 WHERE id = $3"#,
        Query::AUTH_UPDATE_LANGUAGE => {
            r#"UPDATE users SET language = $1, updated_at = $2 WHERE id = $3"#
        }
        Query::AUTH_EDITOR_COLOR_BY_USER => r#"SELECT editor_color FROM users WHERE id = $1"#,
        Query::RESOURCE_COLOR_BY_USER => {
            r#"SELECT color FROM user_resource_colors WHERE user_id = $1 AND resource_kind = $2 AND resource_slug = $3"#
        }
        Query::RESOURCE_COLOR_DELETE => {
            r#"DELETE FROM user_resource_colors WHERE user_id = $1 AND resource_kind = $2 AND resource_slug = $3"#
        }

        Query::RESOURCE_COLOR_INSERT => {
            r#"INSERT INTO user_resource_colors (user_id, resource_kind, resource_slug, color) VALUES ($1, $2, $3, $4)"#
        }
        Query::RESOURCE_COLORS_DELETE_BY_RESOURCE => {
            r#"DELETE FROM user_resource_colors WHERE resource_kind = $1 AND resource_slug = $2"#
        }
        Query::RESOURCE_COLORS_DELETE_BY_USER => {
            r#"DELETE FROM user_resource_colors WHERE user_id = $1"#
        }
        Query::RESOURCE_EDITOR_SETTINGS_SELECT => {
            r#"SELECT authorship_mode, (CASE WHEN colors_enabled THEN 1 ELSE 0 END)::BIGINT, (CASE WHEN wrap_enabled THEN 1 ELSE 0 END)::BIGINT FROM resource_editor_settings WHERE resource_kind = $1 AND resource_slug = $2"#
        }
        Query::RESOURCE_EDITOR_SETTINGS_UPSERT => {
            r#"INSERT INTO resource_editor_settings (resource_kind, resource_slug, authorship_mode, colors_enabled, wrap_enabled, updated_at) VALUES ($1, $2, $3, $4, $5, CURRENT_TIMESTAMP) ON CONFLICT (resource_kind, resource_slug) DO UPDATE SET authorship_mode = EXCLUDED.authorship_mode, colors_enabled = EXCLUDED.colors_enabled, wrap_enabled = EXCLUDED.wrap_enabled, updated_at = CURRENT_TIMESTAMP"#
        }
        Query::RESOURCE_EDITOR_SETTINGS_DELETE => {
            r#"DELETE FROM resource_editor_settings WHERE resource_kind = $1 AND resource_slug = $2"#
        }
        Query::EDITOR_PREFERENCES_SELECT_PAD => {
            r#"SELECT (CASE WHEN compact_view THEN 1 ELSE 0 END)::BIGINT, (CASE WHEN editor_line_numbers THEN 1 ELSE 0 END)::BIGINT, (CASE WHEN preview_line_numbers THEN 1 ELSE 0 END)::BIGINT, (CASE WHEN line_links THEN 1 ELSE 0 END)::BIGINT, (CASE WHEN toolbar_collapsed THEN 1 ELSE 0 END)::BIGINT, (CASE WHEN navbar_collapsed THEN 1 ELSE 0 END)::BIGINT, font_family, font_size FROM user_editor_preferences WHERE user_id = $1 AND pad_id = $2"#
        }
        Query::EDITOR_PREFERENCES_SELECT_NOTE => {
            r#"SELECT (CASE WHEN compact_view THEN 1 ELSE 0 END)::BIGINT, (CASE WHEN editor_line_numbers THEN 1 ELSE 0 END)::BIGINT, (CASE WHEN preview_line_numbers THEN 1 ELSE 0 END)::BIGINT, (CASE WHEN line_links THEN 1 ELSE 0 END)::BIGINT, (CASE WHEN toolbar_collapsed THEN 1 ELSE 0 END)::BIGINT, (CASE WHEN navbar_collapsed THEN 1 ELSE 0 END)::BIGINT, font_family, font_size FROM user_editor_preferences WHERE user_id = $1 AND note_id = $2"#
        }
        Query::EDITOR_PREFERENCES_UPSERT_PAD => {
            r#"INSERT INTO user_editor_preferences (user_id, pad_id, note_id, compact_view, editor_line_numbers, preview_line_numbers, line_links, toolbar_collapsed, navbar_collapsed, font_family, font_size, updated_at) VALUES ($1, $2, NULL, $3, $4, $5, $6, $7, $8, $9, $10, CURRENT_TIMESTAMP::text) ON CONFLICT (user_id, pad_id) DO UPDATE SET compact_view = EXCLUDED.compact_view, editor_line_numbers = EXCLUDED.editor_line_numbers, preview_line_numbers = EXCLUDED.preview_line_numbers, line_links = EXCLUDED.line_links, toolbar_collapsed = EXCLUDED.toolbar_collapsed, navbar_collapsed = EXCLUDED.navbar_collapsed, font_family = EXCLUDED.font_family, font_size = EXCLUDED.font_size, updated_at = CURRENT_TIMESTAMP::text"#
        }
        Query::EDITOR_PREFERENCES_UPSERT_NOTE => {
            r#"INSERT INTO user_editor_preferences (user_id, pad_id, note_id, compact_view, editor_line_numbers, preview_line_numbers, line_links, toolbar_collapsed, navbar_collapsed, font_family, font_size, updated_at) VALUES ($1, NULL, $2, $3, $4, $5, $6, $7, $8, $9, $10, CURRENT_TIMESTAMP::text) ON CONFLICT (user_id, note_id) DO UPDATE SET compact_view = EXCLUDED.compact_view, editor_line_numbers = EXCLUDED.editor_line_numbers, preview_line_numbers = EXCLUDED.preview_line_numbers, line_links = EXCLUDED.line_links, toolbar_collapsed = EXCLUDED.toolbar_collapsed, navbar_collapsed = EXCLUDED.navbar_collapsed, font_family = EXCLUDED.font_family, font_size = EXCLUDED.font_size, updated_at = CURRENT_TIMESTAMP::text"#
        }
        Query::EDITOR_PREFERENCES_DELETE_BY_USER => {
            r#"DELETE FROM user_editor_preferences WHERE user_id = $1"#
        }
        Query::AUTH_ACCOUNT_ACTION_BY_TOKEN => {
            r#"SELECT user_id, action, payload, expires_at, used_at FROM account_action_tokens WHERE token = $1"#
        }
        Query::AUTH_CONSUME_ACCOUNT_ACTION => {
            r#"UPDATE account_action_tokens SET used_at = $1 WHERE token = $2 AND used_at IS NULL"#
        }
        Query::AUTH_UPDATE_EMAIL => {
            r#"UPDATE users SET email = $1, email_key = $2, updated_at = $3 WHERE id = $4"#
        }
        Query::AUTH_DELETE_ACCOUNT_ACTIONS => {
            r#"DELETE FROM account_action_tokens WHERE user_id = $1 AND action = $2"#
        }
        Query::AUTH_INSERT_ACCOUNT_ACTION => {
            r#"INSERT INTO account_action_tokens (token,user_id,action,payload,expires_at,created_at) VALUES ($1, $2, $3, $4, $5, $6)"#
        }
        Query::AUTH_DELETE_EXPIRED_UNCONFIRMED_USERS => {
            r#"DELETE FROM users WHERE confirmed_at IS NULL AND auth_provider = 'local' AND created_at < $1"#
        }
        Query::AUTH_INSERT_USER => {
            r#"INSERT INTO users (nickname, nickname_key, email, email_key, password_hash, confirmed_at) VALUES ($1, $2, $3, $4, $5, $6)"#
        }
        Query::AUTH_INSERT_DIRECTORY_USER => {
            r#"INSERT INTO users (nickname, nickname_key, email, email_key, password_hash, confirmed_at, auth_provider, external_id, external_dn, directory_display_name, directory_username) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)"#
        }
        Query::AUTH_UPDATE_DIRECTORY_USER => {
            r#"UPDATE users SET nickname = $1, nickname_key = $2, email = $3, email_key = $4, auth_provider = $5, external_id = $6, external_dn = $7, directory_display_name = $8, directory_username = $9, password_hash = $10, confirmed_at = COALESCE(confirmed_at, $11), updated_at = $12 WHERE id = $13"#
        }
        Query::AUTH_DIRECTORY_PROFILE_BY_USER => {
            r#"SELECT auth_provider, directory_display_name FROM users WHERE id = $1"#
        }
        Query::AUTH_USER_BY_EXTERNAL_ID => {
            r#"SELECT id, nickname, email, password_hash, confirmed_at, CAST(CASE WHEN is_active THEN 1 ELSE 0 END AS BIGINT) AS is_active, theme, language FROM users WHERE auth_provider = $1 AND external_id = $2"#
        }
        Query::AUTH_DELETE_USER => r#"DELETE FROM users WHERE id = $1"#,
        Query::AUTH_ANONYMIZE_USER => {
            r#"UPDATE users SET nickname = $1, nickname_key = $2, email = $3, email_key = $4, password_hash = $5, is_active = FALSE, auth_provider = 'deleted', external_id = NULL, external_dn = NULL, directory_display_name = NULL, directory_username = NULL, editor_color = NULL, updated_at = $6 WHERE id = $7"#
        }
        Query::AUTH_NICKNAME_BY_ID => r#"SELECT nickname FROM users WHERE id = $1"#,
        Query::AUTH_ANONYMIZE_NOTE_CREATORS => {
            r#"UPDATE notes SET created_by = $1 WHERE created_by_user_id = $2 OR (created_by_user_id IS NULL AND created_by_guest_id IS NULL AND created_by = $3)"#
        }
        Query::AUTH_SESSION_EXPIRES_AT => {
            r#"SELECT expires_at FROM user_sessions WHERE token = $1"#
        }
        Query::AUTH_DELETE_SESSION_BY_TOKEN => r#"DELETE FROM user_sessions WHERE token = $1"#,
        Query::AUTH_REFRESH_SESSION => {
            r#"UPDATE user_sessions SET expires_at = $1 WHERE token = $2 AND expires_at > $3"#
        }
        Query::AUTH_DELETE_CONFIRMATION_TOKENS_BY_USER => {
            r#"DELETE FROM account_confirmation_tokens WHERE user_id = $1"#
        }
        Query::AUTH_INSERT_CONFIRMATION_TOKEN => {
            r#"INSERT INTO account_confirmation_tokens (token, user_id, expires_at) VALUES ($1, $2, $3)"#
        }
        Query::AUTH_FIND_CONFIRMATION_TOKEN => {
            r#"SELECT user_id, expires_at, used_at FROM account_confirmation_tokens WHERE token = $1"#
        }
        Query::AUTH_CONFIRM_USER => {
            r#"UPDATE users SET confirmed_at = $1, updated_at = $2 WHERE id = $3"#
        }
        Query::AUTH_CONSUME_CONFIRMATION_TOKEN => {
            r#"UPDATE account_confirmation_tokens SET used_at = $1 WHERE token = $2 AND used_at IS NULL AND expires_at > $3"#
        }
        Query::AUTH_DELETE_RESET_TOKENS_BY_USER => {
            r#"DELETE FROM password_reset_tokens WHERE user_id = $1"#
        }
        Query::AUTH_INSERT_RESET_TOKEN => {
            r#"INSERT INTO password_reset_tokens (token, user_id, expires_at) VALUES ($1, $2, $3)"#
        }
        Query::AUTH_FIND_RESET_TOKEN => {
            r#"SELECT user_id, expires_at, used_at FROM password_reset_tokens WHERE token = $1"#
        }
        Query::AUTH_UPDATE_PASSWORD => {
            r#"UPDATE users SET password_hash = $1, updated_at = $2 WHERE id = $3"#
        }
        Query::AUTH_CONSUME_RESET_TOKEN => {
            r#"UPDATE password_reset_tokens SET used_at = $1 WHERE token = $2 AND used_at IS NULL AND expires_at > $3"#
        }
        Query::AUTH_DELETE_OTHER_SESSIONS_BY_USER => {
            r#"DELETE FROM user_sessions WHERE user_id = $1 AND token <> $2"#
        }
        Query::AUTH_PLAIN_SESSION_TOKENS => {
            r#"SELECT token FROM user_sessions WHERE token NOT LIKE 'sha256:%'"#
        }
        Query::AUTH_REPLACE_SESSION_TOKEN => {
            r#"UPDATE user_sessions SET token = $1 WHERE token = $2"#
        }
        Query::AUTH_DELETE_EXPIRED_SESSIONS => {
            r#"DELETE FROM user_sessions WHERE expires_at <= $1"#
        }
        Query::AUTH_SESSION_CREATED_AT => {
            r#"SELECT created_at FROM user_sessions WHERE token = $1"#
        }
        Query::AUTH_DELETE_SESSIONS_BY_USER => r#"DELETE FROM user_sessions WHERE user_id = $1"#,
        Query::AUTH_USER_BY_SESSION => {
            r#"SELECT u.id, u.nickname, u.email, u.password_hash, u.confirmed_at, CAST(CASE WHEN u.is_active THEN 1 ELSE 0 END AS BIGINT) AS is_active, u.theme, u.language FROM user_sessions s JOIN users u ON u.id = s.user_id WHERE s.token = $1 AND s.expires_at > $2 AND u.is_active = TRUE"#
        }
        Query::AUTH_INSERT_SESSION => {
            r#"INSERT INTO user_sessions (token, user_id, expires_at) VALUES ($1, $2, $3)"#
        }
        Query::AUTH_USER_BY_NICKNAME => {
            r#"SELECT id, nickname, email, password_hash, confirmed_at, CAST(CASE WHEN is_active THEN 1 ELSE 0 END AS BIGINT) AS is_active, theme, language FROM users WHERE nickname_key = $1"#
        }
        Query::AUTH_USER_BY_EMAIL => {
            r#"SELECT id, nickname, email, password_hash, confirmed_at, CAST(CASE WHEN is_active THEN 1 ELSE 0 END AS BIGINT) AS is_active, theme, language FROM users WHERE email_key = $1"#
        }
        Query::AUTH_USER_BY_SHARE_IDENTIFIER => {
            r#"SELECT id, nickname, email, password_hash, confirmed_at, CAST(CASE WHEN is_active THEN 1 ELSE 0 END AS BIGINT) AS is_active, theme, language FROM users WHERE is_active = TRUE AND (email_key = $1 OR LOWER(directory_username) = $1 OR LOWER(external_id) = $1) LIMIT 1"#
        }
        Query::USER_ATTACH_WORKSPACE => {
            r#"INSERT INTO user_workspaces (user_id, workspace_id) SELECT $1, id FROM workspaces WHERE slug = $2"#
        }
        Query::USER_ATTACH_PAD => {
            r#"INSERT INTO user_pads (user_id, pad_id) SELECT $1, id FROM pads WHERE slug = $2"#
        }
        Query::USER_LIST_WORKSPACES => {
            r#"SELECT w.slug, w.title, CAST(CASE WHEN w.password_hash IS NULL THEN 0 ELSE 1 END AS BIGINT) AS protected, w.updated_at, CAST(CASE WHEN w.is_private THEN 1 ELSE 0 END AS BIGINT) AS private, CAST(1 AS BIGINT) AS owned, 'rw' AS permission, '' AS shared_by FROM user_workspaces uw JOIN workspaces w ON w.id = uw.workspace_id WHERE uw.user_id = $1 UNION SELECT w.slug, w.title, CAST(CASE WHEN w.password_hash IS NULL THEN 0 ELSE 1 END AS BIGINT), w.updated_at, CAST(CASE WHEN w.is_private THEN 1 ELSE 0 END AS BIGINT), CAST(0 AS BIGINT), rp.permission, COALESCE((SELECT u.nickname FROM user_workspaces owner_uw JOIN users u ON u.id = owner_uw.user_id WHERE owner_uw.workspace_id = w.id LIMIT 1), 'Unknown user') AS shared_by FROM resource_permissions rp JOIN workspaces w ON w.slug = rp.resource_slug WHERE rp.resource_kind = 'workspace' AND rp.user_id = $2 ORDER BY updated_at DESC"#
        }
        Query::USER_LIST_PADS => {
            r#"SELECT p.slug, p.title, CAST(CASE WHEN p.password_hash IS NULL THEN 0 ELSE 1 END AS BIGINT) AS protected, p.updated_at, CAST(CASE WHEN p.is_private THEN 1 ELSE 0 END AS BIGINT) AS private, CAST(1 AS BIGINT) AS owned, 'rw' AS permission, '' AS shared_by FROM user_pads up JOIN pads p ON p.id = up.pad_id WHERE up.user_id = $1 UNION SELECT p.slug, p.title, CAST(CASE WHEN p.password_hash IS NULL THEN 0 ELSE 1 END AS BIGINT), p.updated_at, CAST(CASE WHEN p.is_private THEN 1 ELSE 0 END AS BIGINT), CAST(0 AS BIGINT), rp.permission, COALESCE((SELECT u.nickname FROM user_pads owner_up JOIN users u ON u.id = owner_up.user_id WHERE owner_up.pad_id = p.id LIMIT 1), 'Unknown user') AS shared_by FROM resource_permissions rp JOIN pads p ON p.slug = rp.resource_slug WHERE rp.resource_kind = 'pad' AND rp.user_id = $2 ORDER BY updated_at DESC"#
        }
        Query::USER_FAVORITE_PAD_INSERT => {
            r#"INSERT INTO user_pad_favorites (user_id, pad_id) VALUES ($1, $2) ON CONFLICT (user_id, pad_id) DO NOTHING"#
        }
        Query::USER_FAVORITE_PAD_DELETE => {
            r#"DELETE FROM user_pad_favorites WHERE user_id = $1 AND pad_id = $2"#
        }
        Query::USER_FAVORITE_PAD_EXISTS => {
            r#"SELECT COUNT(*) FROM user_pad_favorites WHERE user_id = $1 AND pad_id = $2"#
        }
        Query::USER_FAVORITE_PAD_LIST => {
            r#"SELECT p.id, p.slug, p.title, p.updated_at, CAST(CASE WHEN p.is_private THEN 1 ELSE 0 END AS BIGINT) AS private, CAST(CASE WHEN p.password_hash IS NULL THEN 0 ELSE 1 END AS BIGINT) AS protected, f.created_at AS favorited_at FROM user_pad_favorites f JOIN pads p ON p.id = f.pad_id WHERE f.user_id = $1 ORDER BY f.created_at DESC, p.id DESC"#
        }
        Query::USER_FAVORITE_NOTE_INSERT => {
            r#"INSERT INTO user_note_favorites (user_id, note_id) VALUES ($1, $2) ON CONFLICT (user_id, note_id) DO NOTHING"#
        }
        Query::USER_FAVORITE_NOTE_DELETE => {
            r#"DELETE FROM user_note_favorites WHERE user_id = $1 AND note_id = $2"#
        }
        Query::USER_FAVORITE_NOTE_EXISTS => {
            r#"SELECT COUNT(*) FROM user_note_favorites WHERE user_id = $1 AND note_id = $2"#
        }
        Query::USER_FAVORITE_NOTE_LIST => {
            r#"SELECT n.id, n.slug, n.title, n.updated_at, w.slug AS workspace_slug, w.title AS workspace_title, CAST(CASE WHEN w.is_private THEN 1 ELSE 0 END AS BIGINT) AS private, CAST(CASE WHEN w.password_hash IS NULL THEN 0 ELSE 1 END AS BIGINT) AS protected, f.created_at AS favorited_at FROM user_note_favorites f JOIN notes n ON n.id = f.note_id JOIN workspaces w ON w.id = n.workspace_id WHERE f.user_id = $1 AND n.deleted_at IS NULL ORDER BY f.created_at DESC, n.id DESC"#
        }
        Query::USER_FAVORITE_NOTE_IDS_BY_WORKSPACE => {
            r#"SELECT f.note_id FROM user_note_favorites f JOIN notes n ON n.id = f.note_id WHERE f.user_id = $1 AND n.workspace_id = $2 AND n.deleted_at IS NULL"#
        }
        Query::USER_FAVORITE_PADS_DELETE_BY_USER => {
            r#"DELETE FROM user_pad_favorites WHERE user_id = $1"#
        }
        Query::USER_FAVORITE_NOTES_DELETE_BY_USER => {
            r#"DELETE FROM user_note_favorites WHERE user_id = $1"#
        }
        Query::USER_OWNS_WORKSPACE => {
            r#"SELECT COUNT(*) FROM user_workspaces uw JOIN workspaces w ON w.id = uw.workspace_id WHERE uw.user_id = $1 AND w.slug = $2"#
        }
        Query::USER_OWNS_PAD => {
            r#"SELECT COUNT(*) FROM user_pads up JOIN pads p ON p.id = up.pad_id WHERE up.user_id = $1 AND p.slug = $2"#
        }
        Query::USER_DELETE_WORKSPACE => r#"DELETE FROM workspaces WHERE slug = $1"#,
        Query::USER_DELETE_PAD => r#"DELETE FROM pads WHERE slug = $1"#,
        Query::USER_SET_WORKSPACE_PASSWORD => {
            r#"UPDATE workspaces SET password_hash = $1, updated_at = (CURRENT_TIMESTAMP::text) WHERE slug = $2"#
        }
        Query::USER_SET_PAD_PASSWORD => {
            r#"UPDATE pads SET password_hash = $1, updated_at = (CURRENT_TIMESTAMP::text) WHERE slug = $2"#
        }
        Query::USER_SET_WORKSPACE_PRIVACY => {
            r#"UPDATE workspaces SET is_private = $1, updated_at = (CURRENT_TIMESTAMP::text) WHERE slug = $2"#
        }
        Query::USER_SET_PAD_PRIVACY => {
            r#"UPDATE pads SET is_private = $1, updated_at = (CURRENT_TIMESTAMP::text) WHERE slug = $2"#
        }
        Query::WORKSPACE_SET_ARCHIVE_DELETED_NOTES => {
            r#"UPDATE workspaces SET archive_deleted_notes = $1, updated_at = (CURRENT_TIMESTAMP::text) WHERE id = $2"#
        }
        Query::NOTE_ARCHIVE => {
            r#"UPDATE notes SET deleted_at = (CURRENT_TIMESTAMP::text), updated_at = (CURRENT_TIMESTAMP::text) WHERE id = $1 AND deleted_at IS NULL"#
        }
        Query::NOTE_SLUG_EXISTS_ANY => {
            r#"SELECT COUNT(*) FROM notes WHERE workspace_id = $1 AND slug = $2"#
        }
        Query::RESOURCE_ACCESS_TOKENS_DELETE_BY_RESOURCE => {
            r#"DELETE FROM resource_access_tokens WHERE resource_kind = $1 AND resource_slug = $2"#
        }
        Query::RESOURCE_ACCESS_TOKENS_DELETE_BY_TOKEN_HASH => {
            r#"DELETE FROM resource_access_tokens WHERE token_hash = $1"#
        }
        Query::RESOURCE_ACCESS_TOKENS_INSERT => {
            r#"INSERT INTO resource_access_tokens (token_hash, resource_kind, resource_slug, expires_at) VALUES ($1, $2, $3, $4)"#
        }
        Query::RESOURCE_ACCESS_TOKENS_VALID_COUNT => {
            r#"SELECT COUNT(*) FROM resource_access_tokens WHERE token_hash = $1 AND resource_kind = $2 AND resource_slug = $3 AND expires_at > $4"#
        }
        Query::RESOURCE_PERMISSION_DELETE_USER => {
            r#"DELETE FROM resource_permissions WHERE resource_kind = $1 AND resource_slug = $2 AND user_id = $3"#
        }
        Query::RESOURCE_PERMISSIONS_DELETE_BY_RESOURCE => {
            r#"DELETE FROM resource_permissions WHERE resource_kind = $1 AND resource_slug = $2"#
        }
        Query::SHARE_INVITATIONS_DELETE_BY_RESOURCE => {
            r#"DELETE FROM resource_share_invitations WHERE resource_kind = $1 AND resource_slug = $2"#
        }
        Query::SHARE_SESSIONS_DELETE_BY_RESOURCE => {
            r#"DELETE FROM resource_share_sessions WHERE resource_kind = $1 AND resource_slug = $2"#
        }
        Query::SHARE_LINKS_DELETE_BY_RESOURCE => {
            r#"DELETE FROM resource_share_links WHERE resource_kind = $1 AND resource_slug = $2"#
        }
        Query::RESOURCE_PERMISSION_INSERT => {
            r#"INSERT INTO resource_permissions (resource_kind, resource_slug, user_id, permission) VALUES ($1, $2, $3, $4)"#
        }
        Query::SHARE_INVITATION_DELETE_USER => {
            r#"DELETE FROM resource_share_invitations WHERE resource_kind = $1 AND resource_slug = $2 AND user_id = $3"#
        }
        Query::SHARE_INVITATION_INSERT => {
            r#"INSERT INTO resource_share_invitations (token_hash, resource_kind, resource_slug, user_id, permission, created_by, expires_at) VALUES ($1, $2, $3, $4, $5, $6, $7)"#
        }
        Query::SHARE_INVITATION_DELETE_TOKEN => {
            r#"DELETE FROM resource_share_invitations WHERE token_hash = $1"#
        }
        Query::SHARE_INVITATION_FIND_TOKEN => {
            r#"SELECT resource_kind, resource_slug, user_id, permission, expires_at, accepted_at FROM resource_share_invitations WHERE token_hash = $1"#
        }
        Query::SHARE_INVITATION_ACCEPT => {
            r#"UPDATE resource_share_invitations SET accepted_at = $1 WHERE token_hash = $2"#
        }
        Query::RESOURCE_SHARING_USERS => {
            r#"SELECT u.email, u.nickname, rp.permission FROM resource_permissions rp JOIN users u ON u.id = rp.user_id WHERE rp.resource_kind = $1 AND rp.resource_slug = $2 ORDER BY u.email"#
        }
        Query::RESOURCE_MENTION_USERS_WORKSPACE => {
            r#"SELECT u.nickname, u.editor_color FROM users u WHERE u.is_active = TRUE AND (EXISTS (SELECT 1 FROM user_workspaces own JOIN workspaces r ON r.id = own.workspace_id WHERE r.slug = $1 AND own.user_id = u.id) OR EXISTS (SELECT 1 FROM resource_permissions rp WHERE rp.resource_kind = $2 AND rp.resource_slug = $3 AND rp.user_id = u.id)) ORDER BY LOWER(u.nickname), u.nickname"#
        }
        Query::RESOURCE_MENTION_USERS_PAD => {
            r#"SELECT u.nickname, u.editor_color FROM users u WHERE u.is_active = TRUE AND (EXISTS (SELECT 1 FROM user_pads own JOIN pads r ON r.id = own.pad_id WHERE r.slug = $1 AND own.user_id = u.id) OR EXISTS (SELECT 1 FROM resource_permissions rp WHERE rp.resource_kind = $2 AND rp.resource_slug = $3 AND rp.user_id = u.id)) ORDER BY LOWER(u.nickname), u.nickname"#
        }
        Query::RESOURCE_SHARING_LINKS => {
            r#"SELECT token_hash, label, permission, expires_at, created_at FROM resource_share_links WHERE resource_kind = $1 AND resource_slug = $2 AND revoked_at IS NULL ORDER BY created_at DESC"#
        }
        Query::RESOURCE_SHARING_PENDING => {
            r#"SELECT u.email, u.nickname, i.permission, i.expires_at FROM resource_share_invitations i JOIN users u ON u.id = i.user_id WHERE i.resource_kind = $1 AND i.resource_slug = $2 AND i.accepted_at IS NULL ORDER BY u.email"#
        }
        Query::SHARE_LINK_INSERT => {
            r#"INSERT INTO resource_share_links (token_hash, label, resource_kind, resource_slug, permission, expires_at, created_by) VALUES ($1, $2, $3, $4, $5, $6, $7)"#
        }
        Query::SHARE_LINK_UPDATE => {
            r#"UPDATE resource_share_links SET label = $1, permission = $2, expires_at = $3 WHERE token_hash = $4 AND resource_kind = $5 AND resource_slug = $6 AND revoked_at IS NULL"#
        }
        Query::SHARE_LINK_REVOKE => {
            r#"UPDATE resource_share_links SET revoked_at = $1 WHERE token_hash = $2 AND resource_kind = $3 AND resource_slug = $4"#
        }
        Query::RESOURCE_PERMISSION_BY_USER => {
            r#"SELECT permission FROM resource_permissions WHERE resource_kind = $1 AND resource_slug = $2 AND user_id = $3"#
        }
        Query::SHARE_LINK_PERMISSION => {
            r#"SELECT permission, expires_at FROM resource_share_links WHERE token_hash = $1 AND resource_kind = $2 AND resource_slug = $3 AND revoked_at IS NULL"#
        }
        Query::SHARE_LINK_SESSION_SOURCE => {
            r#"SELECT token_hash, permission, expires_at FROM resource_share_links WHERE token_hash = $1 AND resource_kind = $2 AND resource_slug = $3 AND revoked_at IS NULL"#
        }
        Query::SHARE_SESSION_INSERT => {
            r#"INSERT INTO resource_share_sessions (session_token_hash, share_token_hash, resource_kind, resource_slug, expires_at) VALUES ($1, $2, $3, $4, $5)"#
        }
        Query::SHARE_SESSION_LINK => {
            r#"SELECT share_token_hash FROM resource_share_sessions WHERE session_token_hash = $1 AND resource_kind = $2 AND resource_slug = $3"#
        }
        Query::SHARE_SESSION_PERMISSION => {
            r#"SELECT l.permission, s.expires_at, l.expires_at FROM resource_share_sessions s JOIN resource_share_links l ON l.token_hash = s.share_token_hash AND l.resource_kind = s.resource_kind AND l.resource_slug = s.resource_slug WHERE s.session_token_hash = $1 AND s.resource_kind = $2 AND s.resource_slug = $3 AND l.revoked_at IS NULL"#
        }
        Query::SHARE_SESSIONS_DELETE_BY_LINK => {
            r#"DELETE FROM resource_share_sessions WHERE share_token_hash = $1 AND resource_kind = $2 AND resource_slug = $3"#
        }
        Query::SHARE_SESSIONS_DELETE_EXPIRED => {
            r#"DELETE FROM resource_share_sessions WHERE expires_at <= $1"#
        }

        Query::PAD_PUBLIC_PAGE_DISABLED => r#"SELECT public_page_disabled FROM pads WHERE id = $1"#,
        Query::NOTE_PUBLIC_PAGE_DISABLED => {
            r#"SELECT public_page_disabled FROM notes WHERE id = $1"#
        }
        Query::Q001 => {
            r#"SELECT id, slug, title, password_hash, created_at, updated_at, CAST(CASE WHEN is_private THEN 1 ELSE 0 END AS BIGINT) AS is_private, CAST(CASE WHEN archive_deleted_notes THEN 1 ELSE 0 END AS BIGINT) AS archive_deleted_notes, created_by_guest_id FROM workspaces WHERE slug = $1"#
        }
        Query::Q002 => {
            r#"INSERT INTO workspaces (slug, title, password_hash, created_by_guest_id) VALUES ($1, $2, $3, $4)"#
        }
        Query::Q003 => {
            r#"SELECT id, workspace_id, slug, title, content, created_at, updated_at, owner_map, CAST(CASE WHEN protected THEN 1 ELSE 0 END AS BIGINT) AS protected, created_by, created_by_guest_id, created_by_user_id FROM notes WHERE workspace_id = $1 AND deleted_at IS NULL ORDER BY updated_at DESC, id DESC"#
        }
        Query::Q004 => {
            r#"SELECT id, workspace_id, slug, title, content, created_at, updated_at, owner_map, CAST(CASE WHEN protected THEN 1 ELSE 0 END AS BIGINT) AS protected, created_by, created_by_guest_id, created_by_user_id FROM notes WHERE workspace_id = $1 AND slug = $2 AND deleted_at IS NULL"#
        }
        Query::Q005 => {
            r#"INSERT INTO notes (workspace_id, slug, title, protected, created_by, created_by_guest_id, created_by_user_id) VALUES ($1, $2, $3, $4, $5, $6, $7)"#
        }
        Query::Q006 => {
            r#"UPDATE notes SET content = $1, owner_map = $2, updated_at = (CURRENT_TIMESTAMP::text) WHERE id = $3 AND workspace_id = $4 AND deleted_at IS NULL"#
        }
        Query::Q007 => {
            r#"UPDATE workspaces SET updated_at = (CURRENT_TIMESTAMP::text) WHERE id = $1"#
        }
        Query::Q008 => {
            r#"INSERT INTO note_revisions (note_id, content, author, owner_map) VALUES ($1, $2, $3, $4)"#
        }
        Query::Q009 => r#"SELECT updated_at FROM notes WHERE id = $1"#,
        Query::Q010 => {
            r#"SELECT id, content, created_at, author, owner_map FROM note_revisions WHERE note_id = $1 ORDER BY id DESC LIMIT 100"#
        }
        Query::Q011 => {
            r#"SELECT id, slug, title, content, password_hash, created_at, updated_at, CAST(CASE WHEN is_private THEN 1 ELSE 0 END AS BIGINT) AS is_private, created_by_guest_id FROM pads WHERE slug = $1"#
        }
        Query::Q012 => {
            r#"INSERT INTO pads (slug, title, password_hash, created_by_guest_id) VALUES ($1, $2, $3, $4)"#
        }
        Query::Q013 => {
            r#"UPDATE pads SET content = $1, owner_map = $2, updated_at = (CURRENT_TIMESTAMP::text) WHERE id = $3"#
        }
        Query::Q014 => {
            r#"INSERT INTO revisions (pad_id, content, author, owner_map) VALUES ($1, $2, $3, $4)"#
        }
        Query::Q015 => r#"SELECT updated_at FROM pads WHERE id = $1"#,
        Query::Q016 => {
            r#"SELECT id, content, created_at, author, owner_map FROM revisions WHERE pad_id = $1 ORDER BY id DESC LIMIT 100"#
        }
        Query::Q017 => r#"SELECT token FROM published_pages WHERE pad_id = $1"#,
        Query::Q018 => r#"INSERT INTO published_pages (token, pad_id) VALUES ($1, $2)"#,
        Query::Q019 => r#"SELECT token FROM published_pages WHERE note_id = $1"#,
        Query::Q020 => r#"INSERT INTO published_pages (token, note_id) VALUES ($1, $2)"#,
        Query::Q021 => {
            r#"SELECT pp.token, pp.pad_id, pp.note_id, pp.allow_task_updates, COALESCE(p.slug, n.slug) AS resource_slug, n.workspace_id AS workspace_id, w.slug AS workspace_slug, COALESCE(p.owner_map, n.owner_map, '[]') AS owner_map, COALESCE(p.title, n.title) AS title, COALESCE(p.content, n.content) AS content, COALESCE(p.updated_at, n.updated_at) AS updated_at FROM published_pages pp LEFT JOIN pads p ON p.id = pp.pad_id LEFT JOIN notes n ON n.id = pp.note_id LEFT JOIN workspaces w ON w.id = n.workspace_id WHERE pp.token = $1 AND (pp.note_id IS NULL OR n.deleted_at IS NULL)"#
        }
        Query::Q022 => r#"SELECT file_token FROM pads WHERE id = $1"#,
        Query::Q023 => r#"UPDATE pads SET file_token = $1 WHERE id = $2 AND file_token IS NULL"#,
        Query::Q024 => r#"SELECT file_token FROM notes WHERE id = $1"#,
        Query::Q025 => r#"UPDATE notes SET file_token = $1 WHERE id = $2 AND file_token IS NULL"#,
        Query::Q026 => r#"SELECT id FROM pads WHERE file_token = $1"#,
        Query::Q027 => r#"SELECT id FROM notes WHERE file_token = $1 AND deleted_at IS NULL"#,
        Query::Q028 => r#"SELECT content FROM note_revisions WHERE id = $1 AND note_id = $2"#,
        Query::Q029 => r#"SELECT content FROM revisions WHERE id = $1 AND pad_id = $2"#,
        Query::Q030 => r#"SELECT owner_map FROM revisions WHERE id = $1 AND pad_id = $2"#,
        Query::Q031 => r#"DELETE FROM notes WHERE id = $1"#,
        Query::Q032 => {
            r#"INSERT INTO note_files (note_id, filename, url, mime_type, size_bytes) VALUES ($1, $2, $3, $4, $5)"#
        }
        Query::Q033 => {
            r#"SELECT id, filename, url, mime_type, size_bytes, created_at, CAST(CASE WHEN is_attached THEN 1 ELSE 0 END AS BIGINT) AS is_attached, detached_at FROM note_files WHERE note_id = $1 ORDER BY id DESC"#
        }
        Query::Q034 => r#"UPDATE note_files SET is_attached = $1, detached_at = $2 WHERE id = $3"#,
        Query::Q035 => {
            r#"INSERT INTO pad_files (pad_id, filename, url, mime_type, size_bytes) VALUES ($1, $2, $3, $4, $5)"#
        }
        Query::Q036 => {
            r#"SELECT id, filename, url, mime_type, size_bytes, created_at, CAST(CASE WHEN is_attached THEN 1 ELSE 0 END AS BIGINT) AS is_attached, detached_at FROM pad_files WHERE pad_id = $1 ORDER BY id DESC"#
        }
        Query::Q037 => r#"UPDATE pad_files SET is_attached = $1, detached_at = $2 WHERE id = $3"#,
        Query::Q038 => {
            r#"SELECT id, filename, url, mime_type, size_bytes, created_at, CAST(CASE WHEN is_attached THEN 1 ELSE 0 END AS BIGINT) AS is_attached, detached_at FROM note_files WHERE id = $1 AND note_id = $2"#
        }
        Query::Q039 => r#"DELETE FROM note_files WHERE id = $1 AND note_id = $2"#,
        Query::Q046 => {
            r#"SELECT id, filename, url, mime_type, size_bytes, created_at, CAST(CASE WHEN is_attached THEN 1 ELSE 0 END AS BIGINT) AS is_attached, detached_at FROM pad_files WHERE id = $1 AND pad_id = $2"#
        }
        Query::Q047 => r#"DELETE FROM pad_files WHERE id = $1 AND pad_id = $2"#,
        Query::Q040 => r#"UPDATE published_pages SET allow_task_updates = $1 WHERE pad_id = $2"#,
        Query::Q041 => r#"UPDATE published_pages SET allow_task_updates = $1 WHERE note_id = $2"#,
        Query::Q044 => r#"SELECT allow_task_updates FROM published_pages WHERE pad_id = $1"#,
        Query::Q045 => r#"SELECT allow_task_updates FROM published_pages WHERE note_id = $1"#,

        Query::Q048 => r#"SELECT unprotected FROM published_pages WHERE pad_id = $1"#,
        Query::Q049 => r#"SELECT unprotected FROM published_pages WHERE note_id = $1"#,
        Query::Q050 => r#"UPDATE published_pages SET unprotected = $1 WHERE pad_id = $2"#,
        Query::Q054 => {
            r#"INSERT INTO note_revisions (note_id, content, author, owner_map, collaboration_client_id, collaboration_update_id) VALUES ($1, $2, $3, $4, $5, $6)"#
        }
        Query::Q055 => {
            r#"INSERT INTO revisions (pad_id, content, author, owner_map, collaboration_client_id, collaboration_update_id) VALUES ($1, $2, $3, $4, $5, $6)"#
        }
        Query::Q056 => {
            r#"SELECT MAX(collaboration_update_id) FROM note_revisions WHERE note_id = $1 AND collaboration_client_id = $2"#
        }
        Query::Q057 => {
            r#"SELECT MAX(collaboration_update_id) FROM revisions WHERE pad_id = $1 AND collaboration_client_id = $2"#
        }
        Query::Q058 => {
            r#"SELECT n.content, n.owner_map, COALESCE((SELECT MAX(r.id) FROM note_revisions r WHERE r.note_id = n.id), 0) AS revision_id FROM notes n WHERE n.id = $1"#
        }
        Query::Q059 => {
            r#"SELECT p.content, p.owner_map, COALESCE((SELECT MAX(r.id) FROM revisions r WHERE r.pad_id = p.id), 0) AS revision_id FROM pads p WHERE p.id = $1"#
        }
        Query::Q051 => r#"UPDATE published_pages SET unprotected = $1 WHERE note_id = $2"#,
    }
}
