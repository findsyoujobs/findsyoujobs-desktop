CREATE INDEX ix_operations_line ON operations (
  CASE WHEN kind = 'score' THEN ifnull(batch_id, id)
    WHEN kind = 'mail_check' AND requested_by = 'schedule' THEN kind ELSE id END,
  iif(state IN ('queued', 'running', 'waiting'), 'working', state),
  requested_by,
  kind,
  ifnull(started_at, created_at)
);
CREATE INDEX ix_apply_runs_operation ON apply_runs (operation_id);
