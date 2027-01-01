-- What a run of a form did and when. What it put in the fields stays in form_answers.
CREATE TABLE run_steps (
  id     INTEGER PRIMARY KEY,
  run_id TEXT NOT NULL REFERENCES apply_runs (id) ON DELETE CASCADE,
  kind   TEXT NOT NULL CHECK (kind IN ('opened', 'page', 'taken', 'handed_back', 'puzzle', 'pressed', 'refused', 'code_asked', 'code_typed')),
  page   INTEGER CHECK ((page IS NULL) = (kind <> 'page')),
  at     INTEGER NOT NULL
);
CREATE UNIQUE INDEX ix_run_steps_page ON run_steps (run_id, page);

ALTER TABLE form_answers ADD COLUMN filled_at INTEGER;
