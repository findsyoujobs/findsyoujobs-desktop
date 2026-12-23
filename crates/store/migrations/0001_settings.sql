CREATE TABLE settings (
  id                        INTEGER PRIMARY KEY CHECK (id = 1),
  operations_retention_days INTEGER DEFAULT 90 CHECK (operations_retention_days IS NULL OR operations_retention_days IN (30, 90, 365)),
  log_retention_days        INTEGER DEFAULT 30 CHECK (log_retention_days IS NULL OR log_retention_days IN (7, 30, 90))
);
INSERT INTO settings (id) VALUES (1);
