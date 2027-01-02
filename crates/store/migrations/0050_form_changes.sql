-- What the candidate told the app to put in a field in place of its answer. The next run of the application
-- reads it too.
CREATE TABLE form_changes (
  run_id   TEXT NOT NULL REFERENCES apply_runs (id) ON DELETE CASCADE,
  section  TEXT NOT NULL,
  label    TEXT NOT NULL,
  answer   TEXT NOT NULL CHECK (answer <> ''),
  state    TEXT NOT NULL CHECK (state IN ('asked', 'in_form', 'not_offered')),
  asked_at INTEGER NOT NULL,
  PRIMARY KEY (run_id, section, label)
) WITHOUT ROWID;
