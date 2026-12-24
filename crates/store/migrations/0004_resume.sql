CREATE TABLE resume (
  id              INTEGER PRIMARY KEY CHECK (id = 1),
  markdown        TEXT NOT NULL,
  version         INTEGER NOT NULL,
  source_format   TEXT NOT NULL CHECK (source_format IN ('pdf', 'docx', 'odt', 'rtf', 'pages', 'md', 'txt', 'typed')),
  source_filename TEXT,
  updated_at      INTEGER NOT NULL
);
