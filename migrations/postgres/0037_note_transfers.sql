CREATE TABLE note_transfers (
 id BIGSERIAL PRIMARY KEY,
 note_id BIGINT NOT NULL UNIQUE REFERENCES notes(id) ON DELETE CASCADE,
 sender_id BIGINT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
 recipient_id BIGINT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
 created_at TEXT NOT NULL DEFAULT (CURRENT_TIMESTAMP::text)
);
CREATE INDEX idx_note_transfers_recipient ON note_transfers(recipient_id, created_at DESC);
