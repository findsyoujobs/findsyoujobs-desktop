UPDATE jobs SET
  location_text = linked.place || '; possibly more locations',
  search_text = search_text || ' ' || lower(replace(replace(linked.place, ',', ''), ' -', '')) || ' possibly more locations'
FROM (
  SELECT job, replace(replace(replace(replace(replace(
    substr(path, 1, instr(path, '/') - 1), '---', ' / '), '--', ', '), '-', ' '), '_', ' '), ' / ', ' - ') AS place
  FROM (
    SELECT rowid AS job, substr(canonical_url, instr(canonical_url, '/job/') + 5) AS path FROM jobs
    WHERE source = 'workday' AND location_text = '' AND description = '' AND canonical_url LIKE '%/job/_%/_%'
  )
) AS linked
WHERE jobs.rowid = linked.job;

DROP INDEX ix_jobs_list;
ALTER TABLE jobs DROP COLUMN is_place_unread;
ALTER TABLE jobs ADD COLUMN is_place_unread INTEGER
  GENERATED ALWAYS AS (location_text = '' AND description = '' AND text_error IS NULL) VIRTUAL;
CREATE INDEX ix_jobs_list ON jobs (
  posted_at, trashed_at, closed_at, ingested_at, workplace, salary_text, search_text, id, score,
  scored_resume_version, scored_posting_version, posting_version, score_attempts, has_text, misses, is_place_unclear,
  is_place_unread, is_text_short
);
