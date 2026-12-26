CREATE TABLE new_llm_calls (
  id                 TEXT PRIMARY KEY,
  operation_id       TEXT,
  kind               TEXT NOT NULL,
  provider           TEXT NOT NULL,
  model              TEXT NOT NULL,
  provider_ref       TEXT,
  tokens_in          INTEGER,
  tokens_out         INTEGER,
  tokens_cache_read  INTEGER,
  tokens_cache_write INTEGER,
  cost_usd           REAL,
  cost_source        TEXT CHECK (cost_source IN ('provider','price_list','plan','extra_usage','local','unknown','pending')),
  latency_ms         INTEGER,
  state              TEXT NOT NULL CHECK (state IN ('sent','ok','failed','cancelled','interrupted')),
  error_code         TEXT,
  created_at         INTEGER NOT NULL,
  attempt            INTEGER NOT NULL DEFAULT 1 CHECK (attempt BETWEEN 1 AND 3),
  retry_at           INTEGER,
  request_hash       TEXT,
  answer             TEXT CHECK ((answer IS NULL) = (request_hash IS NULL)),
  CHECK ((state = 'sent') = (cost_source IS NULL))
);
INSERT INTO new_llm_calls (rowid, id, operation_id, kind, provider, model, provider_ref, tokens_in, tokens_out,
    tokens_cache_read, tokens_cache_write, cost_usd, cost_source, latency_ms, state, error_code, created_at,
    attempt, retry_at, request_hash, answer)
  SELECT rowid, id, operation_id, kind, provider, model, provider_ref, tokens_in, tokens_out,
    tokens_cache_read, tokens_cache_write, cost_usd, cost_source, latency_ms, state, error_code, created_at,
    attempt, retry_at, request_hash, answer FROM llm_calls;
DROP TABLE llm_calls;
ALTER TABLE new_llm_calls RENAME TO llm_calls;
CREATE INDEX ix_llm_calls_operation ON llm_calls (operation_id);
CREATE INDEX ix_llm_calls_sent ON llm_calls (created_at) WHERE state = 'sent';
CREATE INDEX ix_llm_calls_created ON llm_calls (created_at);
CREATE INDEX ix_llm_calls_provider ON llm_calls (provider);
CREATE INDEX ix_llm_calls_answers ON llm_calls (operation_id, request_hash) WHERE answer IS NOT NULL;
