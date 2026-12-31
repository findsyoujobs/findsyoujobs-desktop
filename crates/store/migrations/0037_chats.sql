CREATE TABLE chats (
  id         TEXT PRIMARY KEY,
  title      TEXT NOT NULL,
  job_id     TEXT REFERENCES jobs (id) ON DELETE SET NULL,
  face       INTEGER NOT NULL CHECK (face BETWEEN 0 AND 11),
  level      TEXT NOT NULL DEFAULT 'autopilot' CHECK (level IN ('autopilot', 'no_sending', 'read_only')),
  turn_id    TEXT,
  read_at    INTEGER,
  created_at INTEGER NOT NULL,
  updated_at INTEGER NOT NULL
);
CREATE INDEX ix_chats_updated ON chats (updated_at);
CREATE INDEX ix_chats_job ON chats (job_id);

CREATE TABLE chat_messages (
  id           TEXT PRIMARY KEY,
  chat_id      TEXT NOT NULL REFERENCES chats (id) ON DELETE CASCADE,
  operation_id TEXT,
  role         TEXT NOT NULL CHECK (role IN ('user', 'casey', 'tool')),
  body         TEXT NOT NULL,
  sees         TEXT,
  card         TEXT,
  card_state   TEXT CHECK (card_state IN ('open', 'done')),
  error_code   TEXT,
  created_at   INTEGER NOT NULL,
  CHECK ((card IS NULL) = (card_state IS NULL)),
  CHECK (sees IS NULL OR role = 'user')
);
CREATE INDEX ix_chat_messages ON chat_messages (chat_id, created_at);
CREATE INDEX ix_chat_messages_turn ON chat_messages (operation_id);

CREATE INDEX ix_operations_parent ON operations (parent_id);

INSERT INTO kind_lanes (kind, requested_by, lane) VALUES
  ('chat', 'user', 'chat'), ('chat', 'agent', 'chat'), ('chat', 'schedule', 'chat'), ('chat', 'app', 'chat');
