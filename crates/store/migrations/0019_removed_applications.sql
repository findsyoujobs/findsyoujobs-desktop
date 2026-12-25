ALTER TABLE applications ADD COLUMN removed_at INTEGER;
ALTER TABLE applications ADD COLUMN archived_at INTEGER CHECK (archived_at IS NULL OR removed_at IS NULL);
