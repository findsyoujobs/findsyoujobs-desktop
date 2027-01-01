-- The candidate's last word on where the row of an application stands. The newer of the 2 marks clears the other.
ALTER TABLE applications ADD COLUMN settled_at INTEGER;
ALTER TABLE applications ADD COLUMN reopened_at INTEGER CHECK (reopened_at IS NULL OR settled_at IS NULL);
