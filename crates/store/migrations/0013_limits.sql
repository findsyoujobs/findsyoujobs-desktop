CREATE TABLE llm_holds (
  id         TEXT PRIMARY KEY,
  provider   TEXT,
  model      TEXT,
  reason     TEXT NOT NULL CHECK (reason IN ('auth_failed','key_limit','credits_out','quota_exceeded','rate_limited','paused','network','model_unavailable','spend_limit_day','spend_limit_month')),
  detail     TEXT NOT NULL,
  until_at   INTEGER,
  wait_ms    INTEGER,
  probe_id   TEXT,
  created_at INTEGER NOT NULL,
  cleared_at INTEGER,
  CHECK ((provider IS NULL) = (reason IN ('spend_limit_day','spend_limit_month'))),
  CHECK ((until_at IS NULL) = (wait_ms IS NULL))
);
CREATE UNIQUE INDEX ix_llm_holds_open ON llm_holds (ifnull(provider, ''), ifnull(model, '')) WHERE cleared_at IS NULL;

ALTER TABLE operations ADD COLUMN hold_id TEXT REFERENCES llm_holds(id);
CREATE INDEX ix_operations_hold ON operations (hold_id) WHERE hold_id IS NOT NULL;
DROP INDEX ix_operations_scoring;
CREATE UNIQUE INDEX ix_operations_scoring ON operations (job_id)
  WHERE kind = 'score' AND state IN ('queued', 'running', 'waiting');
DROP INDEX ix_operations_tailoring;
CREATE UNIQUE INDEX ix_operations_tailoring ON operations (application_id)
  WHERE kind = 'tailor' AND state IN ('queued', 'running', 'waiting');

ALTER TABLE llm_calls ADD COLUMN attempt INTEGER NOT NULL DEFAULT 1 CHECK (attempt BETWEEN 1 AND 3);
ALTER TABLE llm_calls ADD COLUMN retry_at INTEGER;
CREATE INDEX ix_llm_calls_created ON llm_calls (created_at);
CREATE INDEX ix_llm_calls_provider ON llm_calls (provider);

ALTER TABLE settings ADD COLUMN scoring_cap INTEGER DEFAULT 4 CHECK (scoring_cap IN (1, 2, 4, 8, 20));
ALTER TABLE settings ADD COLUMN spend_limit_month_usd REAL DEFAULT 25 CHECK (spend_limit_month_usd >= 0);
ALTER TABLE settings ADD COLUMN spend_limit_day_usd REAL DEFAULT 3 CHECK (spend_limit_day_usd >= 0);
