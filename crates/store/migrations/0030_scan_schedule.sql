ALTER TABLE search_prefs ADD COLUMN scan_every TEXT NOT NULL DEFAULT 'day'
  CHECK (scan_every IN ('hour', 'four_hours', 'day', 'app_open', 'off'));
