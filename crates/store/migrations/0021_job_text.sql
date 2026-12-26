CREATE VIRTUAL TABLE job_text USING fts5 (
  search_text, description, content = 'jobs', content_rowid = 'rowid', columnsize = 0,
  tokenize = 'unicode61 remove_diacritics 2'
);
INSERT INTO job_text (job_text) VALUES ('rebuild');

CREATE VIRTUAL TABLE job_split_text USING fts5 (
  words, content = '', contentless_delete = 1, tokenize = 'unicode61 remove_diacritics 0'
);
INSERT INTO job_split_text (rowid, words)
  SELECT rowid, split_signs(search_text || ' ' || description) AS words FROM jobs WHERE words IS NOT NULL;

CREATE TRIGGER tr_jobs_text_added AFTER INSERT ON jobs BEGIN
  INSERT INTO job_text (rowid, search_text, description)
  VALUES (new.rowid, new.search_text, new.description);
  INSERT INTO job_split_text (rowid, words)
  SELECT new.rowid, split_signs(new.search_text || ' ' || new.description) AS words WHERE words IS NOT NULL;
END;
CREATE TRIGGER tr_jobs_text_changed AFTER UPDATE OF search_text, description ON jobs
WHEN old.search_text <> new.search_text OR old.description <> new.description BEGIN
  INSERT INTO job_text (job_text, rowid, search_text, description)
  VALUES ('delete', old.rowid, old.search_text, old.description);
  INSERT INTO job_text (rowid, search_text, description)
  VALUES (new.rowid, new.search_text, new.description);
  DELETE FROM job_split_text WHERE rowid = old.rowid;
  INSERT INTO job_split_text (rowid, words)
  SELECT new.rowid, split_signs(new.search_text || ' ' || new.description) AS words WHERE words IS NOT NULL;
END;
CREATE TRIGGER tr_jobs_text_removed AFTER DELETE ON jobs BEGIN
  INSERT INTO job_text (job_text, rowid, search_text, description)
  VALUES ('delete', old.rowid, old.search_text, old.description);
  DELETE FROM job_split_text WHERE rowid = old.rowid;
END;
