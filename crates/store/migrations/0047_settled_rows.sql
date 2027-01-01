-- The candidate's last word on where the row of an application stands, and whether it needed them then. The newer of the 2 marks clears the other.
ALTER TABLE applications ADD COLUMN settled_at INTEGER;
ALTER TABLE applications ADD COLUMN reopened_at INTEGER CHECK (reopened_at IS NULL OR settled_at IS NULL);
ALTER TABLE applications ADD COLUMN was_needed INTEGER NOT NULL DEFAULT 0 CHECK (was_needed IN (0, 1));

-- Signing in again moves connected_at and not this time. A mail from long before it is no news.
ALTER TABLE mail_account ADD COLUMN first_connected_at INTEGER;
UPDATE mail_account SET first_connected_at = connected_at;
