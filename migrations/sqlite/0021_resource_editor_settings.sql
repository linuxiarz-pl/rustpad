CREATE TABLE resource_editor_settings (
  resource_kind TEXT NOT NULL,
  resource_slug TEXT NOT NULL,
  authorship_mode TEXT NOT NULL DEFAULT 'simple',
  colors_enabled INTEGER NOT NULL DEFAULT 1,
  updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
  PRIMARY KEY (resource_kind, resource_slug)
);
