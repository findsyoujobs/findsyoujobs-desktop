-- The answer that the form of this run refused, or null, and the form's own words for it.
ALTER TABLE run_questions ADD COLUMN refused TEXT;
ALTER TABLE run_questions ADD COLUMN error TEXT NOT NULL DEFAULT '';
