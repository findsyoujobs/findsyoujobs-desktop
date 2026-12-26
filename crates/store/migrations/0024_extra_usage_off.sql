ALTER TABLE settings ADD COLUMN extra_usage_allowed INTEGER NOT NULL DEFAULT 0 CHECK (extra_usage_allowed IN (0, 1));

ALTER TABLE llm_calls ADD COLUMN pays_extra INTEGER NOT NULL DEFAULT 0 CHECK (pays_extra IN (0, 1));
UPDATE llm_calls SET pays_extra = 1 WHERE cost_source = 'extra_usage';
ALTER TABLE llm_calls ADD COLUMN plan_resets_at INTEGER;

CREATE TABLE new_llm_holds (
  id         TEXT PRIMARY KEY,
  provider   TEXT,
  model      TEXT,
  reason     TEXT NOT NULL CHECK (reason IN ('auth_failed','key_limit','credits_out','quota_exceeded','extra_usage_off','rate_limited','paused','network','model_unavailable','spend_limit_day','spend_limit_month')),
  detail     TEXT NOT NULL,
  until_at   INTEGER,
  wait_ms    INTEGER,
  probe_id   TEXT,
  created_at INTEGER NOT NULL,
  cleared_at INTEGER,
  CHECK ((provider IS NULL) = (reason IN ('spend_limit_day','spend_limit_month'))),
  CHECK ((until_at IS NULL) = (wait_ms IS NULL))
);
INSERT INTO new_llm_holds (rowid, id, provider, model, reason, detail, until_at, wait_ms, probe_id, created_at, cleared_at)
  SELECT rowid, id, provider, model, reason, detail, until_at, wait_ms, probe_id, created_at, cleared_at FROM llm_holds;
CREATE TEMP TABLE held AS SELECT id, hold_id FROM operations WHERE hold_id IS NOT NULL;
UPDATE operations SET hold_id = NULL WHERE hold_id IS NOT NULL;
DROP TABLE llm_holds;
ALTER TABLE new_llm_holds RENAME TO llm_holds;
UPDATE operations SET hold_id = held.hold_id FROM held WHERE operations.id = held.id;
DROP TABLE held;
CREATE UNIQUE INDEX ix_llm_holds_open ON llm_holds (ifnull(provider, ''), ifnull(model, '')) WHERE cleared_at IS NULL;
