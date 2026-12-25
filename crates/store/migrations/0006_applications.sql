CREATE TABLE applications (
  id         TEXT PRIMARY KEY,
  job_id     TEXT NOT NULL UNIQUE REFERENCES jobs (id),
  stage      TEXT NOT NULL CHECK (stage IN ('queued', 'seeking_referral', 'applied', 'interviewing', 'offer', 'rejected')),
  origin     TEXT NOT NULL CHECK (origin IN ('discovered', 'manual')),
  notes      TEXT NOT NULL DEFAULT '',
  applied_at INTEGER
);
CREATE INDEX ix_applications_stage ON applications (stage);

CREATE TABLE application_events (
  id             TEXT PRIMARY KEY,
  application_id TEXT NOT NULL REFERENCES applications (id) ON DELETE CASCADE,
  kind           TEXT NOT NULL CHECK (kind IN ('logged', 'stage_change', 'notes')),
  from_stage     TEXT CHECK (from_stage IN ('queued', 'seeking_referral', 'applied', 'interviewing', 'offer', 'rejected')),
  to_stage       TEXT CHECK (to_stage IN ('queued', 'seeking_referral', 'applied', 'interviewing', 'offer', 'rejected')),
  made_by        TEXT NOT NULL CHECK (made_by IN ('user', 'agent', 'schedule', 'app')),
  created_at     INTEGER NOT NULL,
  CHECK ((kind = 'notes') = (to_stage IS NULL))
);
CREATE INDEX ix_application_events ON application_events (application_id);
