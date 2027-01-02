-- Why the app stops before it presses Submit on the form of this application and gives the page to the candidate, or
-- null when it goes on: they asked for that, or a run ended while they had its page.
ALTER TABLE applications ADD COLUMN pause TEXT CHECK (pause IN ('asked', 'had_page'));
-- What the candidate typed as an answer and has not saved, or null. No form gets it.
ALTER TABLE questions ADD COLUMN draft TEXT;
