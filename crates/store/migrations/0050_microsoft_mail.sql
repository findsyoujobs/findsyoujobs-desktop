CREATE TABLE new_mail_account (
  id                 INTEGER PRIMARY KEY CHECK (id = 1),
  provider           TEXT NOT NULL CHECK (provider IN ('google', 'imap', 'microsoft')),
  address            TEXT NOT NULL,
  host               TEXT,
  port               INTEGER,
  is_picked          INTEGER NOT NULL DEFAULT 0 CHECK (is_picked IN (0, 1)),
  only_folder        TEXT CHECK (only_folder IS NULL OR is_picked = 1),
  connected_at       INTEGER NOT NULL,
  asked_at           INTEGER,
  read_at            INTEGER,
  error_code         TEXT,
  first_connected_at INTEGER,
  CHECK ((provider = 'imap') = (host IS NOT NULL) AND (host IS NULL) = (port IS NULL))
);
INSERT INTO new_mail_account (id, provider, address, host, port, is_picked, only_folder, connected_at, asked_at, read_at, error_code, first_connected_at)
  SELECT id, provider, address, host, port, is_picked, only_folder, connected_at, asked_at, read_at, error_code, first_connected_at FROM mail_account;
DROP TABLE mail_account;
ALTER TABLE new_mail_account RENAME TO mail_account;
