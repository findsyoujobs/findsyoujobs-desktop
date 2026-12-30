CREATE TABLE new_mail_folders (
  name   TEXT PRIMARY KEY,
  cursor TEXT NOT NULL
);
INSERT INTO new_mail_folders (name, cursor) SELECT name, uid_validity || ':' || last_uid FROM mail_folders;
DROP TABLE mail_folders;
ALTER TABLE new_mail_folders RENAME TO mail_folders;

CREATE TABLE new_mails (
  id           TEXT PRIMARY KEY,
  message_id   TEXT,
  folder       TEXT NOT NULL,
  server_id    TEXT NOT NULL,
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
  UNIQUE (folder, server_id)
);
INSERT INTO new_mails (rowid, id, message_id, folder, server_id, sender, sender_name, subject, received_at, kind, sorted_by, code, link, due_on, used_at)
  SELECT rowid, id, message_id, folder, uid_validity || ':' || uid, sender, sender_name, subject, received_at, kind, sorted_by, code, link, due_on, used_at FROM mails;

CREATE TABLE new_mail_applications (
  mail_id        TEXT NOT NULL REFERENCES new_mails (id) ON DELETE CASCADE,
  application_id TEXT NOT NULL REFERENCES applications (id) ON DELETE CASCADE,
  rule           TEXT NOT NULL CHECK (rule IN ('link', 'domain', 'name', 'sender', 'user')),
  seen_at        INTEGER,
  PRIMARY KEY (mail_id, application_id)
) WITHOUT ROWID;
INSERT INTO new_mail_applications (mail_id, application_id, rule, seen_at) SELECT mail_id, application_id, rule, seen_at FROM mail_applications;
DROP TABLE mail_applications;

CREATE TABLE kept_moves (event_id TEXT PRIMARY KEY, mail_id TEXT NOT NULL);
INSERT INTO kept_moves (event_id, mail_id) SELECT id, mail_id FROM application_events WHERE mail_id IS NOT NULL;
DROP TABLE mails;
ALTER TABLE new_mails RENAME TO mails;
ALTER TABLE new_mail_applications RENAME TO mail_applications;
UPDATE application_events SET mail_id = kept_moves.mail_id FROM kept_moves WHERE kept_moves.event_id = application_events.id;
DROP TABLE kept_moves;

CREATE INDEX ix_mails_message ON mails (message_id);
CREATE INDEX ix_mails_received ON mails (received_at);
CREATE INDEX ix_mails_open ON mails (received_at) WHERE code IS NOT NULL OR link IS NOT NULL;
CREATE INDEX ix_mail_applications_application ON mail_applications (application_id);
