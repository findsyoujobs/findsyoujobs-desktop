CREATE TABLE new_onboarding (
  id   INTEGER PRIMARY KEY CHECK (id = 1),
  step TEXT NOT NULL DEFAULT 'language' CHECK (
    step IN ('language', 'model', 'resume', 'wanted', 'chrome', 'mailbox', 'linked_in', 'autopilot', 'done')
  )
);
INSERT INTO new_onboarding (id, step) SELECT id, step FROM onboarding;
DROP TABLE onboarding;
ALTER TABLE new_onboarding RENAME TO onboarding;
