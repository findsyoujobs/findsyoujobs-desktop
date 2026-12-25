CREATE TABLE llm_providers (
  provider TEXT PRIMARY KEY,
  base_url TEXT,
  has_key  INTEGER NOT NULL CHECK (has_key IN (0, 1)),
  key_hint TEXT CHECK (key_hint IS NULL OR has_key = 1),
  test_id  TEXT,
  added_at INTEGER NOT NULL
);

CREATE TABLE llm_routes (
  kind     TEXT PRIMARY KEY CHECK (kind IN ('score','tailor','cover','research','extract','draft','apply','chat')),
  provider TEXT REFERENCES llm_providers(provider),
  model    TEXT,
  CHECK (provider IS NOT NULL OR model IS NULL)
);
INSERT INTO llm_routes (kind) VALUES ('score'), ('tailor'), ('cover'), ('research'), ('extract'), ('draft'), ('apply'), ('chat');

CREATE TABLE llm_calls (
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
  cost_source        TEXT CHECK (cost_source IN ('provider','price_list','plan','local','unknown','pending')),
  latency_ms         INTEGER,
  state              TEXT NOT NULL CHECK (state IN ('sent','ok','failed','cancelled','interrupted')),
  error_code         TEXT,
  created_at         INTEGER NOT NULL,
  CHECK ((state = 'sent') = (cost_source IS NULL))
);
CREATE INDEX ix_llm_calls_operation ON llm_calls (operation_id);
CREATE INDEX ix_llm_calls_sent ON llm_calls (created_at) WHERE state = 'sent';

INSERT INTO kind_lanes (kind, requested_by, lane) VALUES
  ('llm_test', 'user', 'ai_requests'), ('llm_test', 'agent', 'ai_requests'), ('llm_test', 'schedule', 'ai_requests'), ('llm_test', 'app', 'ai_requests');
