ALTER TABLE jobs ADD COLUMN page_read_at INTEGER;
UPDATE jobs SET page_read_at = ingested_at
  WHERE origin = 'scan' AND source IN ('bamboohr', 'breezy', 'smartrecruiters', 'workday');
