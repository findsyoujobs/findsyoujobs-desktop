CREATE TABLE operations (
  id             TEXT PRIMARY KEY,
  kind           TEXT NOT NULL,
  state          TEXT NOT NULL CHECK (state IN ('queued','running','waiting','unconfirmed','succeeded','failed','cancelled','interrupted')),
  requested_by   TEXT NOT NULL CHECK (requested_by IN ('user','agent','schedule','app')),
  job_id         TEXT,
  application_id TEXT,
  contact_id     TEXT,
  batch_id       TEXT,
  parent_id      TEXT,
  retry_of       TEXT,
  input          TEXT NOT NULL DEFAULT '{}',
  result         TEXT,
  error_code     TEXT,
  error_detail   TEXT,
  created_at     INTEGER NOT NULL,
  started_at     INTEGER,
  finished_at    INTEGER,
  finished_running_ms INTEGER
);
CREATE INDEX ix_operations_queue ON operations (state, requested_by, created_at);
CREATE INDEX ix_operations_kind ON operations (kind, created_at);
CREATE INDEX ix_operations_finished ON operations (finished_at);
CREATE INDEX ix_operations_job ON operations (job_id, kind);
CREATE INDEX ix_operations_application ON operations (application_id, kind);
CREATE INDEX ix_operations_contact ON operations (contact_id, kind);
CREATE INDEX ix_operations_batch ON operations (batch_id);
CREATE INDEX ix_operations_retry ON operations (retry_of);
CREATE INDEX ix_operations_kept ON operations (finished_running_ms);

CREATE TABLE kind_lanes (
  kind         TEXT NOT NULL,
  requested_by TEXT NOT NULL CHECK (requested_by IN ('user','agent','schedule','app')),
  lane         TEXT NOT NULL,
  PRIMARY KEY (kind, requested_by)
) WITHOUT ROWID;
WITH k(kind, lane) AS (VALUES ('maintenance','maintenance'), ('data_export','data'), ('data_import','data'), ('data_move','data')),
     r(requested_by) AS (VALUES ('user'), ('agent'), ('schedule'), ('app'))
INSERT INTO kind_lanes (kind, requested_by, lane) SELECT k.kind, r.requested_by, k.lane FROM k, r;

CREATE TABLE app_clock (
  id         INTEGER PRIMARY KEY CHECK (id = 1),
  running_ms INTEGER NOT NULL
);
INSERT INTO app_clock (id, running_ms) VALUES (1, 0);
