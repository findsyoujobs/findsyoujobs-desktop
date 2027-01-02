-- While a run has a time in submitted_at, the form of its application may be out, and the app never presses
-- Submit. An older version kept that time in runs that it called not sent. Only the candidate's word and a run
-- that sent the form settle such a run. The last run of the application takes the time, because the app shows it.
UPDATE apply_runs SET submitted_at = ended_at
WHERE submitted_at IS NULL AND status IN ('submitted', 'already_applied', 'unconfirmed');
UPDATE apply_runs SET submitted_at = NULL
WHERE status NOT IN ('submitted', 'already_applied', 'unconfirmed') AND EXISTS (
  SELECT 1 FROM apply_runs AS one WHERE one.application_id = apply_runs.application_id AND (
    one.status IN ('submitted', 'already_applied', 'unconfirmed')
    OR one.evidence_from = 'user' AND one.rowid >= apply_runs.rowid));
UPDATE apply_runs SET submitted_at = (
  SELECT max(one.submitted_at) FROM apply_runs AS one WHERE one.application_id = apply_runs.application_id)
WHERE status NOT IN ('submitted', 'already_applied', 'unconfirmed') AND NOT EXISTS (
  SELECT 1 FROM apply_runs AS one WHERE one.application_id = apply_runs.application_id
    AND (one.rowid > apply_runs.rowid OR one.status IN ('submitted', 'already_applied', 'unconfirmed')));
UPDATE apply_runs SET submitted_at = NULL
WHERE status NOT IN ('submitted', 'already_applied', 'unconfirmed') AND EXISTS (
  SELECT 1 FROM apply_runs AS one
  WHERE one.application_id = apply_runs.application_id AND one.rowid > apply_runs.rowid);
UPDATE apply_runs SET status = 'unconfirmed', code = 'submit_unconfirmed'
WHERE submitted_at IS NOT NULL AND status NOT IN ('filling', 'submitting', 'submitted', 'already_applied', 'unconfirmed');
DROP INDEX ix_apply_runs_sent;
CREATE UNIQUE INDEX ix_apply_runs_sent ON apply_runs (application_id) WHERE submitted_at IS NOT NULL;
