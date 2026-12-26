ALTER TABLE jobs ADD COLUMN search_text TEXT NOT NULL DEFAULT '';
ALTER TABLE jobs ADD COLUMN role_key TEXT;
CREATE INDEX ix_jobs_role ON jobs (role_key);
CREATE INDEX ix_jobs_list ON jobs (posted_at, trashed_at, closed_at, ingested_at, workplace, salary_text, search_text, id);

CREATE TABLE job_duplicates (
  id           TEXT PRIMARY KEY,
  job_id       TEXT NOT NULL REFERENCES jobs (id) ON DELETE CASCADE,
  other_job_id TEXT NOT NULL REFERENCES jobs (id) ON DELETE CASCADE,
  detected_at  INTEGER NOT NULL,
  dismissed_at INTEGER,
  UNIQUE (job_id, other_job_id)
);
CREATE INDEX ix_job_duplicates_other ON job_duplicates (other_job_id);
CREATE VIEW job_twins (job_id, twin_id) AS
  SELECT job_id, other_job_id FROM job_duplicates WHERE dismissed_at IS NULL
  UNION ALL
  SELECT other_job_id, job_id FROM job_duplicates WHERE dismissed_at IS NULL;

INSERT INTO kind_lanes (kind, requested_by, lane)
VALUES ('scan', 'user', 'scan'), ('scan', 'agent', 'scan'), ('scan', 'schedule', 'scan'), ('scan', 'app', 'scan');
