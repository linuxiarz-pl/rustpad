-- Space set aside while an attachment is being written, so that simultaneous
-- uploads cannot exceed a limit together. owner_id 0 means a resource without an owner.
CREATE TABLE storage_reservations (
 id TEXT PRIMARY KEY,
 owner_id INTEGER NOT NULL,
 resource_kind TEXT NOT NULL,
 resource_id INTEGER NOT NULL,
 filename TEXT NOT NULL,
 size_bytes INTEGER NOT NULL,
 created_at INTEGER NOT NULL
);
CREATE INDEX idx_storage_reservations_owner ON storage_reservations(owner_id);

-- Its only row is locked while space for resources without an owner is counted.
-- For accounts the row in users serves the same purpose.
CREATE TABLE storage_unowned_lock (
 id INTEGER PRIMARY KEY
);
INSERT INTO storage_unowned_lock (id) VALUES (0);
