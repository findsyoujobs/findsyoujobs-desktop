ALTER TABLE job_duplicates ADD COLUMN hidden_job_id TEXT REFERENCES jobs (id) ON DELETE CASCADE;
CREATE INDEX ix_job_duplicates_hidden ON job_duplicates (hidden_job_id) WHERE hidden_job_id IS NOT NULL;
CREATE VIEW hidden_jobs (id, shown_id) AS
  SELECT hidden.id, shown.id FROM job_duplicates AS pair
  JOIN jobs AS hidden ON hidden.id = pair.hidden_job_id
  JOIN jobs AS shown ON shown.id = iif(hidden.id = pair.job_id, pair.other_job_id, pair.job_id)
  WHERE shown.misses IS NULL OR hidden.misses IS NOT NULL;
