CREATE TABLE people_account (
  id             INTEGER PRIMARY KEY CHECK (id = 1),
  state          TEXT NOT NULL DEFAULT 'off' CHECK (state IN ('off', 'connected', 'signed_out', 'checkpoint', 'to_continue')),
  state_since    INTEGER NOT NULL DEFAULT 0,
  name           TEXT NOT NULL DEFAULT '',
  checked_at     INTEGER,
  read_at        INTEGER,
  next_send_at   INTEGER NOT NULL DEFAULT 0,
  membership     TEXT NOT NULL DEFAULT 'free' CHECK (membership IN ('free', 'premium', 'sales_navigator', 'recruiter_lite')),
  risk_pct       INTEGER NOT NULL DEFAULT 100 CHECK (risk_pct BETWEEN 10 AND 100),
  overrides      TEXT NOT NULL DEFAULT '[]',
  back_off       TEXT NOT NULL DEFAULT 'safest' CHECK (back_off IN ('safest', 'moderate', 'most_aggressive')),
  asks_first     INTEGER NOT NULL DEFAULT 1 CHECK (asks_first IN (0, 1)),
  note_asks      INTEGER NOT NULL DEFAULT 1 CHECK (note_asks IN (0, 1)),
  people_per_job INTEGER NOT NULL DEFAULT 2 CHECK (people_per_job BETWEEN 1 AND 4),
  wait_days      INTEGER NOT NULL DEFAULT 2 CHECK (wait_days BETWEEN 0 AND 3)
);
INSERT INTO people_account (id) VALUES (1);

CREATE TABLE people_pauses (
  id         TEXT PRIMARY KEY,
  signal     TEXT NOT NULL CHECK (signal IN ('throttled', 'limit', 'restricted')),
  meter      TEXT,
  counted    TEXT NOT NULL,
  wait_ms    INTEGER NOT NULL,
  started_at INTEGER NOT NULL,
  until_at   INTEGER,
  cleared_at INTEGER,
  CHECK ((signal = 'limit') = (meter IS NOT NULL))
);
CREATE INDEX ix_people_pauses ON people_pauses (started_at);

CREATE TABLE contacts (
  id          TEXT PRIMARY KEY,
  handle      TEXT NOT NULL UNIQUE,
  name        TEXT NOT NULL,
  headline    TEXT NOT NULL,
  place       TEXT NOT NULL,
  degree      INTEGER CHECK (degree BETWEEN 1 AND 3),
  found_at    INTEGER NOT NULL,
  accepted_at INTEGER,
  never_at    INTEGER,
  archived_at INTEGER
);
CREATE INDEX ix_contacts_name ON contacts (name);

CREATE TABLE people_employers (
  key       TEXT PRIMARY KEY,
  companies TEXT NOT NULL,
  handle    TEXT,
  picked_at INTEGER,
  CHECK (handle IS NULL OR picked_at IS NOT NULL)
) WITHOUT ROWID;

CREATE TABLE referrals (
  application_id TEXT PRIMARY KEY REFERENCES applications (id) ON DELETE CASCADE,
  wanted_at      INTEGER NOT NULL,
  next_page      INTEGER NOT NULL DEFAULT 1,
  searched_at    INTEGER,
  experience     TEXT,
  employer       TEXT,
  detail         TEXT,
  ended_at       INTEGER,
  CHECK ((experience IS NULL) = (employer IS NULL) AND (experience IS NULL) = (detail IS NULL))
) WITHOUT ROWID;

CREATE TABLE referral_people (
  application_id TEXT NOT NULL REFERENCES referrals (application_id) ON DELETE CASCADE,
  contact_id     TEXT NOT NULL REFERENCES contacts (id) ON DELETE CASCADE,
  role           TEXT NOT NULL CHECK (role IN ('hiring_manager', 'peer', 'recruiter', 'leadership', 'other')),
  is_invited     INTEGER NOT NULL CHECK (is_invited IN (0, 1)),
  found_at       INTEGER NOT NULL,
  PRIMARY KEY (application_id, contact_id)
) WITHOUT ROWID;
CREATE INDEX ix_referral_people_contact ON referral_people (contact_id);

CREATE TABLE referral_asks (
  id             TEXT PRIMARY KEY,
  application_id TEXT NOT NULL REFERENCES referrals (application_id) ON DELETE CASCADE,
  contact_id     TEXT NOT NULL REFERENCES contacts (id) ON DELETE CASCADE,
  kind           TEXT NOT NULL CHECK (kind IN ('invite', 'message')),
  text           TEXT NOT NULL,
  state          TEXT NOT NULL CHECK (state IN ('queued', 'sending', 'sent', 'not_sent', 'unconfirmed', 'cancelled')),
  why            TEXT,
  reads          INTEGER NOT NULL DEFAULT 0,
  created_at     INTEGER NOT NULL,
  due_at         INTEGER NOT NULL,
  sent_at        INTEGER,
  settled_at     INTEGER,
  spent_notes    INTEGER,
  CHECK (state NOT IN ('sending', 'sent', 'unconfirmed') OR sent_at IS NOT NULL),
  CHECK (kind = 'invite' OR text <> '')
);
CREATE INDEX ix_referral_asks_application ON referral_asks (application_id);
CREATE INDEX ix_referral_asks_state ON referral_asks (state, due_at);
CREATE UNIQUE INDEX ix_referral_asks_once ON referral_asks (contact_id, kind) WHERE state IN ('queued', 'sending', 'sent', 'unconfirmed');

CREATE TABLE people_spends (
  id       TEXT PRIMARY KEY,
  meter    TEXT NOT NULL,
  ask_id   TEXT REFERENCES referral_asks (id) ON DELETE SET NULL,
  spent_at INTEGER NOT NULL
);
CREATE INDEX ix_people_spends ON people_spends (spent_at);
CREATE INDEX ix_people_spends_ask ON people_spends (ask_id);

CREATE TABLE replies (
  id         TEXT PRIMARY KEY,
  contact_id TEXT NOT NULL REFERENCES contacts (id) ON DELETE CASCADE,
  quote      TEXT NOT NULL,
  answer     TEXT CHECK (answer IN ('yes', 'no', 'other')),
  read_at    INTEGER NOT NULL,
  UNIQUE (contact_id, quote)
);

CREATE TABLE referrers (
  job_id   TEXT PRIMARY KEY REFERENCES jobs (id) ON DELETE CASCADE,
  name     TEXT NOT NULL CHECK (name <> ''),
  contact  TEXT NOT NULL,
  may_name INTEGER NOT NULL CHECK (may_name IN (0, 1))
) WITHOUT ROWID;

CREATE TABLE new_form_answers (
  run_id   TEXT NOT NULL REFERENCES apply_runs (id) ON DELETE CASCADE,
  page     INTEGER NOT NULL,
  position INTEGER NOT NULL,
  section  TEXT NOT NULL,
  label    TEXT NOT NULL,
  required INTEGER NOT NULL CHECK (required IN (0, 1)),
  source   TEXT NOT NULL CHECK (source IN ('applicant', 'resume', 'posting', 'search', 'referral', 'rule', 'candidate', 'model', 'left_empty')),
  answer   TEXT NOT NULL,
  state    TEXT NOT NULL CHECK (state IN ('planned', 'filled', 'empty', 'failed')),
  PRIMARY KEY (run_id, page, position)
) WITHOUT ROWID;
INSERT INTO new_form_answers SELECT * FROM form_answers;
DROP TABLE form_answers;
ALTER TABLE new_form_answers RENAME TO form_answers;

CREATE UNIQUE INDEX ix_operations_pitching ON operations (application_id)
  WHERE kind = 'referral_pitch' AND state IN ('queued', 'running', 'waiting');

INSERT INTO kind_lanes (kind, requested_by, lane) VALUES
  ('people_check', 'user', 'people'), ('people_check', 'agent', 'people'), ('people_check', 'schedule', 'people'), ('people_check', 'app', 'people'),
  ('people_sign_in', 'user', 'people'), ('people_sign_in', 'agent', 'people'), ('people_sign_in', 'schedule', 'people'), ('people_sign_in', 'app', 'people'),
  ('people_find', 'user', 'people'), ('people_find', 'agent', 'people'), ('people_find', 'schedule', 'people'), ('people_find', 'app', 'people'),
  ('people_send', 'user', 'people'), ('people_send', 'agent', 'people'), ('people_send', 'schedule', 'people'), ('people_send', 'app', 'people'),
  ('people_read', 'user', 'people'), ('people_read', 'agent', 'people'), ('people_read', 'schedule', 'people'), ('people_read', 'app', 'people'),
  ('referral_pitch', 'user', 'ai_writing'), ('referral_pitch', 'agent', 'ai_writing'), ('referral_pitch', 'schedule', 'ai_writing'), ('referral_pitch', 'app', 'ai_writing'),
  ('referral_reply', 'user', 'ai_requests'), ('referral_reply', 'agent', 'ai_requests'), ('referral_reply', 'schedule', 'ai_requests'), ('referral_reply', 'app', 'ai_requests');

CREATE TABLE new_onboarding (
  id   INTEGER PRIMARY KEY CHECK (id = 1),
  step TEXT NOT NULL DEFAULT 'language' CHECK (
    step IN ('language', 'model', 'resume', 'wanted', 'chrome', 'mailbox', 'people', 'autopilot', 'done')
  )
);
INSERT INTO new_onboarding (id, step) SELECT id, step FROM onboarding;
DROP TABLE onboarding;
ALTER TABLE new_onboarding RENAME TO onboarding;
