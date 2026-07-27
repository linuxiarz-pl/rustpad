ALTER TABLE users ADD COLUMN editor_color VARCHAR(7) NULL;

CREATE TABLE user_resource_colors (
  user_id BIGINT NOT NULL,
  resource_kind VARCHAR(32) NOT NULL,
  resource_slug VARCHAR(255) NOT NULL,
  color VARCHAR(7) NOT NULL,
  updated_at TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP ON UPDATE CURRENT_TIMESTAMP,
  PRIMARY KEY (user_id, resource_kind, resource_slug),
  CONSTRAINT fk_user_resource_colors_user FOREIGN KEY (user_id) REFERENCES users(id) ON DELETE CASCADE
);
