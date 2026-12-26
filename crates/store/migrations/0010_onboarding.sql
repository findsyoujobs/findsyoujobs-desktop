ALTER TABLE settings ADD COLUMN country TEXT CHECK (country IS NULL OR country GLOB '[A-Z][A-Z]');

CREATE TABLE onboarding (
  id   INTEGER PRIMARY KEY CHECK (id = 1),
  step TEXT NOT NULL DEFAULT 'language' CHECK (step IN ('language', 'model', 'resume', 'wanted', 'done'))
);
INSERT INTO onboarding (id) VALUES (1);

CREATE TABLE search_prefs (
  id                INTEGER PRIMARY KEY CHECK (id = 1),
  titles            TEXT NOT NULL DEFAULT '[]',
  places            TEXT NOT NULL DEFAULT '[]',
  workplace_remote  INTEGER NOT NULL DEFAULT 1 CHECK (workplace_remote IN (0, 1)),
  workplace_hybrid  INTEGER NOT NULL DEFAULT 1 CHECK (workplace_hybrid IN (0, 1)),
  workplace_onsite  INTEGER NOT NULL DEFAULT 1 CHECK (workplace_onsite IN (0, 1)),
  job_types         TEXT NOT NULL DEFAULT '["full_time","part_time","contract","temporary","internship","volunteer","per_diem","other"]',
  salary_min        INTEGER CHECK (salary_min > 0),
  salary_currency   TEXT,
  freshness_days    INTEGER CHECK (freshness_days IS NULL OR freshness_days IN (1, 3, 7, 14, 30)),
  exclude_companies TEXT NOT NULL DEFAULT '[]',
  exclude_keywords  TEXT NOT NULL DEFAULT '[]',
  suggested_titles  TEXT NOT NULL DEFAULT '[]',
  suggested_from    INTEGER,
  CHECK (workplace_remote + workplace_hybrid + workplace_onsite > 0),
  CHECK ((salary_min IS NULL) = (salary_currency IS NULL))
);
INSERT INTO search_prefs (id) VALUES (1);
