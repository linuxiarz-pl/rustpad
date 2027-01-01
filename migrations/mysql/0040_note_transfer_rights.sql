-- Records how a sender without an account permission was allowed to hand the note
-- over, so that it can be checked again when the recipient accepts.
ALTER TABLE note_transfers ADD COLUMN access_basis VARCHAR(255) NULL;
