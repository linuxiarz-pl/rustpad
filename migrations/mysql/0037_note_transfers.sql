CREATE TABLE note_transfers (
 id BIGINT AUTO_INCREMENT PRIMARY KEY,
 note_id BIGINT NOT NULL,
 sender_id BIGINT NOT NULL,
 recipient_id BIGINT NOT NULL,
 created_at VARCHAR(64) NOT NULL DEFAULT (CURRENT_TIMESTAMP),
 UNIQUE KEY uq_note_transfers_note (note_id),
 CONSTRAINT fk_note_transfers_note FOREIGN KEY (note_id) REFERENCES notes(id) ON DELETE CASCADE,
 CONSTRAINT fk_note_transfers_sender FOREIGN KEY (sender_id) REFERENCES users(id) ON DELETE CASCADE,
 CONSTRAINT fk_note_transfers_recipient FOREIGN KEY (recipient_id) REFERENCES users(id) ON DELETE CASCADE,
 INDEX idx_note_transfers_recipient (recipient_id, created_at)
) ENGINE=InnoDB;
