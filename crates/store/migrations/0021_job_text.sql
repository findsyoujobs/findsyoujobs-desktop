CREATE VIRTUAL TABLE job_text USING fts5 (
  search_text, description, content = 'jobs', content_rowid = 'rowid', columnsize = 0,
  tokenize = 'unicode61 remove_diacritics 2'
);
INSERT INTO job_text (job_text) VALUES ('rebuild');

CREATE TRIGGER tr_jobs_text_added AFTER INSERT ON jobs BEGIN
  INSERT INTO job_text (rowid, search_text, description)
  VALUES (new.rowid, new.search_text, new.description);
END;
CREATE TRIGGER tr_jobs_text_changed AFTER UPDATE OF search_text, description ON jobs
WHEN old.search_text <> new.search_text OR old.description <> new.description BEGIN
  INSERT INTO job_text (job_text, rowid, search_text, description)
  VALUES ('delete', old.rowid, old.search_text, old.description);
  INSERT INTO job_text (rowid, search_text, description)
  VALUES (new.rowid, new.search_text, new.description);
END;
CREATE TRIGGER tr_jobs_text_removed AFTER DELETE ON jobs BEGIN
  INSERT INTO job_text (job_text, rowid, search_text, description)
  VALUES ('delete', old.rowid, old.search_text, old.description);
END;

CREATE INDEX ix_jobs_text_without_spaces ON jobs (id)
  WHERE description GLOB '*[぀-鿿가-힣]*';
