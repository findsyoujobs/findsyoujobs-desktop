CREATE TABLE mail_account (
  id           INTEGER PRIMARY KEY CHECK (id = 1),
  address      TEXT NOT NULL,
  host         TEXT NOT NULL,
  port         INTEGER NOT NULL,
  is_picked    INTEGER NOT NULL DEFAULT 0 CHECK (is_picked IN (0, 1)),
  only_folder  TEXT CHECK (only_folder IS NULL OR is_picked = 1),
  connected_at INTEGER NOT NULL,
  asked_at     INTEGER,
  read_at      INTEGER,
  error_code   TEXT
);

CREATE TABLE mail_folders (
  name         TEXT PRIMARY KEY,
  uid_validity INTEGER NOT NULL,
  last_uid     INTEGER NOT NULL
);

CREATE TABLE mails (
  id           TEXT PRIMARY KEY,
  message_id   TEXT,
  folder       TEXT NOT NULL,
  uid_validity INTEGER NOT NULL,
  uid          INTEGER NOT NULL,
  sender       TEXT NOT NULL,
  sender_name  TEXT NOT NULL,
  subject      TEXT NOT NULL,
  received_at  INTEGER NOT NULL,
  kind         TEXT NOT NULL CHECK (kind IN ('verification', 'confirmation', 'interview', 'assessment', 'rejection', 'offer', 'unknown')),
  sorted_by    TEXT NOT NULL CHECK (sorted_by IN ('rule', 'model')),
  code         TEXT,
  link         TEXT,
  due_on       TEXT,
  used_at      INTEGER,
  UNIQUE (folder, uid_validity, uid)
);
CREATE INDEX ix_mails_message ON mails (message_id);
CREATE INDEX ix_mails_received ON mails (received_at);
CREATE INDEX ix_mails_open ON mails (received_at) WHERE code IS NOT NULL OR link IS NOT NULL;

CREATE TABLE mail_applications (
  mail_id        TEXT NOT NULL REFERENCES mails (id) ON DELETE CASCADE,
  application_id TEXT NOT NULL REFERENCES applications (id) ON DELETE CASCADE,
  rule           TEXT NOT NULL CHECK (rule IN ('link', 'domain', 'name', 'sender', 'user')),
  seen_at        INTEGER,
  PRIMARY KEY (mail_id, application_id)
) WITHOUT ROWID;
CREATE INDEX ix_mail_applications_application ON mail_applications (application_id);

ALTER TABLE application_events ADD COLUMN mail_id TEXT REFERENCES mails (id) ON DELETE SET NULL;
CREATE UNIQUE INDEX ix_application_events_mail ON application_events (mail_id) WHERE mail_id IS NOT NULL;

ALTER TABLE settings ADD COLUMN mail_agreed_at INTEGER;
ALTER TABLE settings ADD COLUMN mail_is_on INTEGER NOT NULL DEFAULT 0 CHECK (mail_is_on IN (0, 1) AND (mail_is_on = 0 OR mail_agreed_at IS NOT NULL));
ALTER TABLE settings ADD COLUMN mail_uses_model INTEGER NOT NULL DEFAULT 0 CHECK (mail_uses_model IN (0, 1));

INSERT INTO kind_lanes (kind, requested_by, lane) VALUES
  ('mail_check', 'user', 'mail'), ('mail_check', 'agent', 'mail'), ('mail_check', 'schedule', 'mail'), ('mail_check', 'app', 'mail'),
  ('mail', 'user', 'ai_requests'), ('mail', 'agent', 'ai_requests'), ('mail', 'schedule', 'ai_requests'), ('mail', 'app', 'ai_requests');

CREATE TABLE new_llm_routes (
  kind     TEXT PRIMARY KEY CHECK (kind IN ('score','tailor','cover','research','extract','draft','apply','chat','mail')),
  provider TEXT REFERENCES llm_providers(provider),
  model    TEXT,
  CHECK (provider IS NOT NULL OR model IS NULL)
);
INSERT INTO new_llm_routes (rowid, kind, provider, model) SELECT rowid, kind, provider, model FROM llm_routes;
INSERT INTO new_llm_routes (kind, provider, model) SELECT 'mail', provider, model FROM llm_routes WHERE kind = 'extract';
DROP TABLE llm_routes;
ALTER TABLE new_llm_routes RENAME TO llm_routes;
