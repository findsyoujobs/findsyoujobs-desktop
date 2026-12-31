-- Whether every run fills its form and stops before Submit, for a test on an employer's live form.
ALTER TABLE settings ADD COLUMN stops_before_submit INTEGER NOT NULL DEFAULT 0 CHECK (stops_before_submit IN (0, 1));
