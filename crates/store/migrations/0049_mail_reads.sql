-- How often a model read a mail and gave no answer that the app can use, and why the last one failed.
ALTER TABLE mails ADD COLUMN sort_attempts INTEGER NOT NULL DEFAULT 0;
ALTER TABLE mails ADD COLUMN sort_error TEXT;
-- "Check now" asked for 1 more try after the app had stopped.
ALTER TABLE mails ADD COLUMN sort_again INTEGER NOT NULL DEFAULT 0;
