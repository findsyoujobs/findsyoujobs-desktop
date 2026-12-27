-- A question is its words and its list of answers, so the key no longer is the words alone.
ALTER TABLE questions ADD COLUMN words TEXT NOT NULL DEFAULT '';
UPDATE questions SET words = key;
CREATE INDEX ix_questions_words ON questions (words);
-- When the candidate went to finish the form by hand, or null when the app may send it.
ALTER TABLE applications ADD COLUMN taken_over_at INTEGER;
-- What a run before migration 0029 asked stands only in its words, and the newest one still waits for it.
WITH RECURSIVE label (run_id, application_id, position, said, rest) AS (
  SELECT id, application_id, -1, '', detail || '; ' FROM apply_runs AS run
  WHERE status = 'waiting_for_user' AND detail <> ''
    AND rowid = (SELECT max(rowid) FROM apply_runs WHERE application_id = run.application_id)
    AND NOT EXISTS (SELECT 1 FROM run_questions WHERE run_id = run.id)
  UNION ALL
  SELECT run_id, application_id, position + 1, substr(rest, 1, instr(rest, '; ') - 1), substr(rest, instr(rest, '; ') + 2)
  FROM label WHERE rest <> ''
)
INSERT OR IGNORE INTO run_questions (run_id, key, position)
SELECT label.run_id, q.key, label.position FROM label JOIN questions AS q ON q.label = label.said
  OR q.application_id = label.application_id AND substr(q.label, 1, length(said) + 2) = said || ' ('
WHERE label.position >= 0 ORDER BY label.position;
