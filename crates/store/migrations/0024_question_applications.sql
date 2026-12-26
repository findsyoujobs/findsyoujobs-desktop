CREATE TABLE question_applications (
  key            TEXT NOT NULL REFERENCES questions (key) ON DELETE CASCADE,
  application_id TEXT NOT NULL REFERENCES applications (id) ON DELETE CASCADE,
  PRIMARY KEY (key, application_id)
) WITHOUT ROWID;
CREATE INDEX ix_question_applications_application ON question_applications (application_id);

DROP INDEX ix_questions_application;
ALTER TABLE questions DROP COLUMN application_id;
