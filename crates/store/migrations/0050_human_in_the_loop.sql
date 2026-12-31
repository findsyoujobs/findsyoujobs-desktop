-- Whether a run waits for the candidate when the page shows a CAPTCHA.
ALTER TABLE settings ADD COLUMN human_in_the_loop INTEGER NOT NULL DEFAULT 1 CHECK (human_in_the_loop IN (0, 1));
