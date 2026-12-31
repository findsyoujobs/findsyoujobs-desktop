-- A question is its words, its kind of answer, its list and its place among the same words of a form.
-- An older version kept no kind, so its question has none until a form asks it again.
ALTER TABLE questions ADD COLUMN words TEXT NOT NULL DEFAULT '';
ALTER TABLE questions ADD COLUMN kind TEXT;
ALTER TABLE questions ADD COLUMN nth INTEGER NOT NULL DEFAULT 0;
UPDATE questions SET words = key;
CREATE INDEX ix_questions_words ON questions (words);
-- When the candidate went to finish the form by hand, or null when the app may send it.
ALTER TABLE applications ADD COLUMN taken_over_at INTEGER;
-- What a run before migration 0039 asked stands only in its words, joined by "; ", which an ask may hold
-- too. The newest run still waits for it. Each piece from 1 join to a later one may be an ask, and the
-- longest that a question has is one.
WITH RECURSIVE edge (run_id, application_id, said, at) AS (
  SELECT id, application_id, detail || '; ', 1 FROM apply_runs AS run
  WHERE status = 'waiting_for_user' AND detail <> ''
    AND rowid = (SELECT max(rowid) FROM apply_runs WHERE application_id = run.application_id)
    AND NOT EXISTS (SELECT 1 FROM run_questions WHERE run_id = run.id)
  UNION ALL
  SELECT run_id, application_id, said, at + instr(substr(said, at), '; ') + 1 FROM edge WHERE at < length(said)
), piece AS MATERIALIZED (
  SELECT run_id, one.application_id, one.at, later.at AS past, substr(one.said, one.at, later.at - one.at - 2) AS part
  FROM edge AS one JOIN edge AS later USING (run_id) WHERE later.at > one.at
), ask AS MATERIALIZED (
  SELECT run_id, at, past, key FROM piece JOIN questions ON label = part
  UNION ALL
  SELECT run_id, at, past, key FROM piece JOIN questions AS q USING (application_id)
  WHERE substr(q.label, 1, length(part) + 2) = part || ' ('
)
INSERT OR IGNORE INTO run_questions (run_id, key, position)
SELECT run_id, key, at FROM ask WHERE NOT EXISTS (
  SELECT 1 FROM ask AS longer WHERE longer.run_id = ask.run_id AND longer.at <= ask.at
    AND longer.past >= ask.past AND longer.past - longer.at > ask.past - ask.at
) ORDER BY at;
-- What each run asked. An ask is open while its question has no answer, or the one that the form refused.
CREATE VIEW asks AS
SELECT run_id, position, refused, error, q.*, q.answer IS NULL OR q.answer IS refused AS is_open
FROM run_questions JOIN questions AS q USING (key);
-- The forms that wait for the candidate, who neither took them over nor stopped them since they asked.
CREATE VIEW waiting_forms AS
SELECT a.id, a.job_id, job.company, run.id AS run_id, run.sends, last.state,
  (SELECT count(*) FROM asks WHERE run_id = run.id AND is_open) AS open_questions
FROM applications AS a JOIN jobs AS job ON job.id = a.job_id
JOIN apply_runs AS run ON run.rowid = (SELECT max(rowid) FROM apply_runs WHERE application_id = a.id)
LEFT JOIN operations AS last ON last.rowid = (
  SELECT max(rowid) FROM operations WHERE application_id = a.id AND kind = 'apply')
WHERE a.removed_at IS NULL AND a.archived_at IS NULL AND a.taken_over_at IS NULL
  AND run.status = 'waiting_for_user' AND last.state IS NOT 'cancelled'
  AND EXISTS (SELECT 1 FROM run_questions WHERE run_id = run.id);
