CREATE TABLE applicant (
  id    INTEGER PRIMARY KEY CHECK (id = 1),
  facts TEXT NOT NULL
);

CREATE TABLE questions (
  key            TEXT PRIMARY KEY,
  label          TEXT NOT NULL,
  options        TEXT NOT NULL,
  answer         TEXT,
  application_id TEXT REFERENCES applications (id) ON DELETE SET NULL,
  asked_at       INTEGER NOT NULL,
  answered_at    INTEGER,
  CHECK ((answer IS NULL) = (answered_at IS NULL))
);
CREATE INDEX ix_questions_application ON questions (application_id);

CREATE TABLE apply_runs (
  id             TEXT PRIMARY KEY,
  application_id TEXT NOT NULL REFERENCES applications (id) ON DELETE CASCADE,
  operation_id   TEXT NOT NULL,
  document_id    TEXT REFERENCES documents (id) ON DELETE SET NULL,
  status         TEXT NOT NULL CHECK (status IN ('filling', 'submitting', 'submitted', 'already_applied', 'not_submitted', 'unconfirmed', 'waiting_for_user', 'blocked', 'failed', 'cancelled', 'interrupted')),
  code           TEXT,
  detail         TEXT NOT NULL DEFAULT '',
  source_url     TEXT NOT NULL,
  final_url      TEXT NOT NULL DEFAULT '',
  evidence_from  TEXT CHECK (evidence_from IN ('page', 'user', 'mail')),
  evidence       TEXT NOT NULL DEFAULT '',
  clicks         INTEGER NOT NULL DEFAULT 0,
  screenshots    INTEGER NOT NULL DEFAULT 0,
  started_at     INTEGER NOT NULL,
  submitted_at   INTEGER,
  ended_at       INTEGER,
  CHECK ((status IN ('filling', 'submitting')) = (ended_at IS NULL))
);
CREATE INDEX ix_apply_runs_application ON apply_runs (application_id);
CREATE INDEX ix_apply_runs_document ON apply_runs (document_id);
CREATE UNIQUE INDEX ix_apply_runs_sent ON apply_runs (application_id)
  WHERE status IN ('submitting', 'submitted', 'already_applied', 'unconfirmed');
CREATE UNIQUE INDEX ix_apply_runs_going ON apply_runs (application_id) WHERE ended_at IS NULL;

CREATE TABLE form_answers (
  run_id   TEXT NOT NULL REFERENCES apply_runs (id) ON DELETE CASCADE,
  page     INTEGER NOT NULL,
  position INTEGER NOT NULL,
  section  TEXT NOT NULL,
  label    TEXT NOT NULL,
  required INTEGER NOT NULL CHECK (required IN (0, 1)),
  source   TEXT NOT NULL CHECK (source IN ('applicant', 'resume', 'posting', 'search', 'rule', 'candidate', 'model', 'left_empty')),
  answer   TEXT NOT NULL,
  state    TEXT NOT NULL CHECK (state IN ('planned', 'filled', 'empty', 'failed')),
  PRIMARY KEY (run_id, page, position)
) WITHOUT ROWID;

CREATE UNIQUE INDEX ix_operations_applying ON operations (application_id)
  WHERE kind = 'apply' AND state IN ('queued', 'running', 'waiting');

INSERT INTO kind_lanes (kind, requested_by, lane) VALUES
  ('apply', 'user', 'apply'), ('apply', 'agent', 'apply'), ('apply', 'schedule', 'apply'), ('apply', 'app', 'apply');
