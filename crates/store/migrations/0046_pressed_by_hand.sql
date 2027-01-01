-- Whether the candidate pressed something that may have sent the form, so the app never presses Submit in this run.
ALTER TABLE apply_runs ADD COLUMN pressed_by_hand INTEGER NOT NULL DEFAULT 0 CHECK (pressed_by_hand IN (0, 1));
