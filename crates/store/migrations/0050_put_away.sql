-- The mark of a settled row ends the work on it, so no need begins after the mark unless something changes.
ALTER TABLE applications DROP COLUMN was_needed;

-- The applications that the candidate put away: in the archive, or marked as settled with no work queued for them since.
CREATE VIEW put_away AS
SELECT id FROM applications AS a WHERE archived_at IS NOT NULL
  OR settled_at >= ifnull((SELECT max(created_at) FROM operations WHERE application_id = a.id), 0);

-- The forms that wait for the candidate, who neither took them over, put them away nor stopped them since they asked.
DROP VIEW waiting_forms;
CREATE VIEW waiting_forms AS
SELECT a.id, a.job_id, job.company, run.id AS run_id, run.sends, last.state,
  (SELECT count(*) FROM asks WHERE run_id = run.id AND is_open) AS open_questions
FROM applications AS a JOIN jobs AS job ON job.id = a.job_id
JOIN apply_runs AS run ON run.rowid = (SELECT max(rowid) FROM apply_runs WHERE application_id = a.id)
LEFT JOIN operations AS last ON last.rowid = (
  SELECT max(rowid) FROM operations WHERE application_id = a.id AND kind = 'apply')
WHERE a.removed_at IS NULL AND a.taken_over_at IS NULL AND NOT EXISTS (SELECT 1 FROM put_away WHERE id = a.id)
  AND run.status = 'waiting_for_user' AND last.state IS NOT 'cancelled'
  AND EXISTS (SELECT 1 FROM run_questions WHERE run_id = run.id);
