-- Access records are keyed by resource kind and address. Remove those left behind by
-- pads and workspaces that no longer exist; records of existing resources are kept.
-- Explicit collation: these tables may use a different default than pads/workspaces.
DELETE FROM resource_share_sessions WHERE resource_kind = 'workspace'
 AND NOT EXISTS (SELECT 1 FROM workspaces WHERE workspaces.slug = CONVERT(resource_share_sessions.resource_slug USING utf8mb4) COLLATE utf8mb4_unicode_ci);
DELETE FROM resource_share_sessions WHERE resource_kind = 'pad'
 AND NOT EXISTS (SELECT 1 FROM pads WHERE pads.slug = CONVERT(resource_share_sessions.resource_slug USING utf8mb4) COLLATE utf8mb4_unicode_ci);
DELETE FROM resource_share_links WHERE resource_kind = 'workspace'
 AND NOT EXISTS (SELECT 1 FROM workspaces WHERE workspaces.slug = CONVERT(resource_share_links.resource_slug USING utf8mb4) COLLATE utf8mb4_unicode_ci);
DELETE FROM resource_share_links WHERE resource_kind = 'pad'
 AND NOT EXISTS (SELECT 1 FROM pads WHERE pads.slug = CONVERT(resource_share_links.resource_slug USING utf8mb4) COLLATE utf8mb4_unicode_ci);
DELETE FROM resource_share_invitations WHERE resource_kind = 'workspace'
 AND NOT EXISTS (SELECT 1 FROM workspaces WHERE workspaces.slug = CONVERT(resource_share_invitations.resource_slug USING utf8mb4) COLLATE utf8mb4_unicode_ci);
DELETE FROM resource_share_invitations WHERE resource_kind = 'pad'
 AND NOT EXISTS (SELECT 1 FROM pads WHERE pads.slug = CONVERT(resource_share_invitations.resource_slug USING utf8mb4) COLLATE utf8mb4_unicode_ci);
DELETE FROM resource_permissions WHERE resource_kind = 'workspace'
 AND NOT EXISTS (SELECT 1 FROM workspaces WHERE workspaces.slug = CONVERT(resource_permissions.resource_slug USING utf8mb4) COLLATE utf8mb4_unicode_ci);
DELETE FROM resource_permissions WHERE resource_kind = 'pad'
 AND NOT EXISTS (SELECT 1 FROM pads WHERE pads.slug = CONVERT(resource_permissions.resource_slug USING utf8mb4) COLLATE utf8mb4_unicode_ci);
DELETE FROM resource_access_tokens WHERE resource_kind = 'workspace'
 AND NOT EXISTS (SELECT 1 FROM workspaces WHERE workspaces.slug = CONVERT(resource_access_tokens.resource_slug USING utf8mb4) COLLATE utf8mb4_unicode_ci);
DELETE FROM resource_access_tokens WHERE resource_kind = 'pad'
 AND NOT EXISTS (SELECT 1 FROM pads WHERE pads.slug = CONVERT(resource_access_tokens.resource_slug USING utf8mb4) COLLATE utf8mb4_unicode_ci);
