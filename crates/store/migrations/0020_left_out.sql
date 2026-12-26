ALTER TABLE jobs ADD COLUMN misses TEXT;

DROP INDEX ix_jobs_list;
CREATE INDEX ix_jobs_list ON jobs (
  posted_at, trashed_at, closed_at, ingested_at, workplace, salary_text, search_text, id,
  score, scored_resume_version, scored_posting_version, posting_version, score_attempts, has_text, misses
);

UPDATE operations SET result = json_set(result, '$.titles', json('[]'), '$.places', json('[]'))
  WHERE kind = 'scan' AND state = 'succeeded';
