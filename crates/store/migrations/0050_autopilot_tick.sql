-- From when autopilot may start the form of an application that it started itself. Null while it owes none.
ALTER TABLE applications ADD COLUMN form_due_at INTEGER;
ALTER TABLE settings ADD COLUMN autopilot_min_score INTEGER NOT NULL DEFAULT 75
  CHECK (autopilot_min_score BETWEEN 50 AND 95 AND autopilot_min_score % 5 = 0);
-- Until the candidate has answered whether the app applies on its own, it does not (R4.24).
UPDATE settings SET autopilot_apply = 0;
-- Why autopilot started an application: the score of its job and the lowest score it took, at that moment.
ALTER TABLE application_events ADD COLUMN score INTEGER;
ALTER TABLE application_events ADD COLUMN min_score INTEGER;

-- The applications whose form autopilot is still to start. A resume that failed counts only if autopilot is to write it
-- again, which it says with a time after the failure.
CREATE VIEW due_forms AS
SELECT a.id, a.form_due_at AS due_at, job.score,
  tailoring.state IN ('queued', 'running', 'waiting') AS is_writing,
  tailoring.state <> 'succeeded' OR EXISTS (SELECT 1 FROM documents AS d JOIN resume AS own
    ON own.version > d.resume_version WHERE d.application_id = a.id AND d.superseded_by IS NULL) AS needs_resume
FROM applications AS a JOIN jobs AS job ON job.id = a.job_id
JOIN operations AS tailoring ON tailoring.rowid = (SELECT max(rowid) FROM operations
  WHERE application_id = a.id AND kind = 'tailor')
WHERE a.form_due_at IS NOT NULL AND a.stage = 'queued' AND a.removed_at IS NULL AND a.archived_at IS NULL
  AND a.taken_over_at IS NULL AND job.closed_at IS NULL
  AND (SELECT autopilot_apply FROM settings)
  AND tailoring.state <> 'cancelled' AND (tailoring.state <> 'failed' OR a.form_due_at > tailoring.finished_at)
  AND NOT EXISTS (SELECT 1 FROM apply_runs WHERE application_id = a.id AND submitted_at IS NOT NULL);
