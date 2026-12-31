ALTER TABLE settings ADD COLUMN autopilot_apply INTEGER NOT NULL DEFAULT 1 CHECK (autopilot_apply IN (0, 1));
