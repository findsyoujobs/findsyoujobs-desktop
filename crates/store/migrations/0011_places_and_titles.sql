ALTER TABLE search_prefs ADD COLUMN places_picked INTEGER NOT NULL DEFAULT 0 CHECK (places_picked IN (0, 1));
UPDATE search_prefs SET places_picked = 1 WHERE places <> '[]';

ALTER TABLE resume ADD COLUMN titles_id TEXT;

INSERT INTO kind_lanes (kind, requested_by, lane) VALUES
  ('titles', 'user', 'ai_requests'), ('titles', 'agent', 'ai_requests'), ('titles', 'schedule', 'ai_requests'), ('titles', 'app', 'ai_requests');
