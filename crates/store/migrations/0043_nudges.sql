CREATE TABLE nudges (
  kind     TEXT NOT NULL CHECK (kind IN ('reply', 'great_fit', 'new_jobs')),
  key      TEXT NOT NULL,
  shown_at INTEGER NOT NULL,
  PRIMARY KEY (kind, key)
) WITHOUT ROWID;
