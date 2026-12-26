CREATE TABLE documents (
  id              TEXT PRIMARY KEY,
  application_id  TEXT NOT NULL REFERENCES applications (id) ON DELETE CASCADE,
  operation_id    TEXT NOT NULL UNIQUE,
  markdown        TEXT NOT NULL,
  notes           TEXT NOT NULL DEFAULT '[]',
  guidance        TEXT NOT NULL DEFAULT '',
  model           TEXT NOT NULL,
  resume_markdown TEXT NOT NULL,
  resume_version  INTEGER NOT NULL,
  superseded_by   TEXT REFERENCES documents (id) ON DELETE SET NULL DEFERRABLE INITIALLY DEFERRED,
  created_at      INTEGER NOT NULL,
  edited_at       INTEGER
);
CREATE INDEX ix_documents_application ON documents (application_id);
CREATE INDEX ix_documents_superseded_by ON documents (superseded_by);
CREATE UNIQUE INDEX ix_documents_newest ON documents (application_id) WHERE superseded_by IS NULL;

CREATE TABLE held_back (
  operation_id TEXT PRIMARY KEY,
  findings     TEXT NOT NULL
);

CREATE UNIQUE INDEX ix_operations_tailoring ON operations (application_id)
  WHERE kind = 'tailor' AND state IN ('queued', 'running');

INSERT INTO kind_lanes (kind, requested_by, lane) VALUES
  ('tailor', 'user', 'ai_requests'), ('tailor', 'agent', 'ai_requests'), ('tailor', 'schedule', 'ai_writing'), ('tailor', 'app', 'ai_writing');

CREATE TABLE new_application_events (
  id             TEXT PRIMARY KEY,
  application_id TEXT NOT NULL REFERENCES applications (id) ON DELETE CASCADE,
  kind           TEXT NOT NULL CHECK (kind IN ('logged', 'started', 'stage_change', 'notes', 'resume_written', 'resume_edited')),
  from_stage     TEXT CHECK (from_stage IN ('queued', 'seeking_referral', 'applied', 'interviewing', 'offer', 'rejected')),
  to_stage       TEXT CHECK (to_stage IN ('queued', 'seeking_referral', 'applied', 'interviewing', 'offer', 'rejected')),
  made_by        TEXT NOT NULL CHECK (made_by IN ('user', 'agent', 'schedule', 'app')),
  created_at     INTEGER NOT NULL,
  CHECK ((kind IN ('logged', 'started', 'stage_change')) = (to_stage IS NOT NULL))
);
INSERT INTO new_application_events (rowid, id, application_id, kind, from_stage, to_stage, made_by, created_at)
  SELECT rowid, id, application_id, kind, from_stage, to_stage, made_by, created_at FROM application_events;
DROP TABLE application_events;
ALTER TABLE new_application_events RENAME TO application_events;
CREATE INDEX ix_application_events ON application_events (application_id);
