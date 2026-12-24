CREATE TABLE sources (
  id       TEXT PRIMARY KEY,
  url      TEXT NOT NULL UNIQUE,
  source   TEXT NOT NULL,
  origin   TEXT NOT NULL CHECK (origin IN ('registry', 'followed', 'added')),
  enabled  INTEGER NOT NULL DEFAULT 1 CHECK (enabled IN (0, 1)),
  added_at INTEGER NOT NULL
);

CREATE TABLE jobs (
  id                  TEXT PRIMARY KEY,
  canonical_url       TEXT UNIQUE,
  content_hash        TEXT UNIQUE,
  fingerprint         INTEGER,
  title               TEXT NOT NULL,
  company             TEXT NOT NULL DEFAULT '',
  location_text       TEXT NOT NULL DEFAULT '',
  workplace           TEXT NOT NULL DEFAULT 'unknown' CHECK (workplace IN ('remote', 'hybrid', 'onsite', 'unknown')),
  description         TEXT NOT NULL DEFAULT '',
  posted_at           INTEGER,
  posted_text         TEXT NOT NULL DEFAULT '',
  salary_text         TEXT NOT NULL DEFAULT '',
  salary_min          INTEGER,
  salary_max          INTEGER,
  salary_currency     TEXT,
  source              TEXT NOT NULL,
  board_url           TEXT,
  origin              TEXT NOT NULL CHECK (origin IN ('scan', 'manual')),
  trust_flags         TEXT NOT NULL DEFAULT '[]',
  feed_state          TEXT NOT NULL DEFAULT 'active' CHECK (feed_state IN ('active', 'expired', 'removed')),
  ingested_at         INTEGER NOT NULL,
  feed_since          INTEGER NOT NULL,
  expired_at          INTEGER,
  trashed_at          INTEGER,
  last_seen_at        INTEGER,
  closed_at           INTEGER,
  liveness_checked_at INTEGER,
  CHECK (canonical_url IS NOT NULL OR content_hash IS NOT NULL)
);
CREATE INDEX ix_jobs_feed ON jobs (feed_state, feed_since);
CREATE INDEX ix_jobs_feed_expired ON jobs (feed_state, expired_at);
CREATE INDEX ix_jobs_feed_trashed ON jobs (feed_state, trashed_at);
CREATE INDEX ix_jobs_board ON jobs (board_url);
CREATE INDEX ix_jobs_liveness ON jobs (liveness_checked_at);
CREATE INDEX ix_jobs_fingerprint ON jobs (fingerprint);
CREATE INDEX ix_jobs_company_title ON jobs (company, title);
