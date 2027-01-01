-- Note ownership follows the account instead of its changeable nickname.
ALTER TABLE notes ADD COLUMN created_by_user_id BIGINT REFERENCES users(id) ON DELETE SET NULL;

-- Existing notes are assigned only when the match is unambiguous: not created by a
-- guest, and the name belongs to an active account that already existed at the time.
-- Nicknames are unique, so at most one account matches. Other notes stay unassigned
-- and are managed by the workspace owner.
UPDATE notes
SET created_by_user_id = (
    SELECT u.id FROM users u
    WHERE u.nickname = notes.created_by
      AND u.created_at <= notes.created_at
      AND u.is_active = TRUE
)
WHERE created_by IS NOT NULL
  AND created_by_guest_id IS NULL;
