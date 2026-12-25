ALTER TABLE resume ADD COLUMN major_version INTEGER NOT NULL DEFAULT 1;
ALTER TABLE resume ADD COLUMN major_markdown TEXT NOT NULL DEFAULT '';
UPDATE resume SET major_version = version, major_markdown = markdown;

ALTER TABLE jobs ADD COLUMN posting_version INTEGER NOT NULL DEFAULT 1;
ALTER TABLE jobs ADD COLUMN has_text INTEGER
  GENERATED ALWAYS AS (length(trim(description, char(9, 10, 13, 32))) >= 200) VIRTUAL;
ALTER TABLE jobs ADD COLUMN score INTEGER CHECK (score BETWEEN 0 AND 100);
ALTER TABLE jobs ADD COLUMN score_reasons TEXT NOT NULL DEFAULT '[]';
ALTER TABLE jobs ADD COLUMN score_factors TEXT NOT NULL DEFAULT '[]';
ALTER TABLE jobs ADD COLUMN score_breakdown_md TEXT NOT NULL DEFAULT '';
ALTER TABLE jobs ADD COLUMN score_model TEXT NOT NULL DEFAULT '';
ALTER TABLE jobs ADD COLUMN scored_at INTEGER;
ALTER TABLE jobs ADD COLUMN scored_resume_version INTEGER;
ALTER TABLE jobs ADD COLUMN scored_posting_version INTEGER;
ALTER TABLE jobs ADD COLUMN score_attempts INTEGER NOT NULL DEFAULT 0;
ALTER TABLE jobs ADD COLUMN score_error TEXT;

DROP INDEX ix_jobs_list;
CREATE INDEX ix_jobs_list ON jobs (
  posted_at, trashed_at, closed_at, ingested_at, workplace, salary_text, search_text, id,
  score, scored_resume_version, scored_posting_version, posting_version, score_attempts, has_text
);

CREATE UNIQUE INDEX ix_operations_scoring ON operations (job_id)
  WHERE kind = 'score' AND state IN ('queued', 'running');

INSERT INTO kind_lanes (kind, requested_by, lane) VALUES
  ('score', 'user', 'ai_requests'), ('score', 'agent', 'ai_requests'), ('score', 'schedule', 'scoring'), ('score', 'app', 'scoring');
