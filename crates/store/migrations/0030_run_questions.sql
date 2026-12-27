CREATE TABLE run_questions (
  run_id   TEXT NOT NULL REFERENCES apply_runs (id) ON DELETE CASCADE,
  key      TEXT NOT NULL REFERENCES questions (key) ON DELETE CASCADE,
  position INTEGER NOT NULL,
  PRIMARY KEY (run_id, key)
) WITHOUT ROWID;
CREATE INDEX ix_run_questions_key ON run_questions (key);
