-- Access records are keyed by resource kind and address. Remove those left behind by
-- pads and workspaces that no longer exist; records of existing resources are kept.
DELETE FROM resource_share_sessions WHERE resource_kind = 'workspace'
 AND NOT EXISTS (SELECT 1 FROM workspaces WHERE workspaces.slug = resource_share_sessions.resource_slug);
DELETE FROM resource_share_sessions WHERE resource_kind = 'pad'
 AND NOT EXISTS (SELECT 1 FROM pads WHERE pads.slug = resource_share_sessions.resource_slug);
DELETE FROM resource_share_links WHERE resource_kind = 'workspace'
 AND NOT EXISTS (SELECT 1 FROM workspaces WHERE workspaces.slug = resource_share_links.resource_slug);
DELETE FROM resource_share_links WHERE resource_kind = 'pad'
 AND NOT EXISTS (SELECT 1 FROM pads WHERE pads.slug = resource_share_links.resource_slug);
DELETE FROM resource_share_invitations WHERE resource_kind = 'workspace'
 AND NOT EXISTS (SELECT 1 FROM workspaces WHERE workspaces.slug = resource_share_invitations.resource_slug);
DELETE FROM resource_share_invitations WHERE resource_kind = 'pad'
 AND NOT EXISTS (SELECT 1 FROM pads WHERE pads.slug = resource_share_invitations.resource_slug);
DELETE FROM resource_permissions WHERE resource_kind = 'workspace'
 AND NOT EXISTS (SELECT 1 FROM workspaces WHERE workspaces.slug = resource_permissions.resource_slug);
DELETE FROM resource_permissions WHERE resource_kind = 'pad'
 AND NOT EXISTS (SELECT 1 FROM pads WHERE pads.slug = resource_permissions.resource_slug);
DELETE FROM resource_access_tokens WHERE resource_kind = 'workspace'
 AND NOT EXISTS (SELECT 1 FROM workspaces WHERE workspaces.slug = resource_access_tokens.resource_slug);
DELETE FROM resource_access_tokens WHERE resource_kind = 'pad'
 AND NOT EXISTS (SELECT 1 FROM pads WHERE pads.slug = resource_access_tokens.resource_slug);
