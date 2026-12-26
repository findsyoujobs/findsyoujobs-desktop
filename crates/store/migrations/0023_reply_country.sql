DELETE FROM questions;
ALTER TABLE questions ADD COLUMN country TEXT;
ALTER TABLE questions ADD COLUMN is_legal INTEGER NOT NULL DEFAULT 0 CHECK (is_legal IN (0, 1));
