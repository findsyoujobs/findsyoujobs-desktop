DELETE FROM job_split_text WHERE rowid IN (
  SELECT rowid FROM jobs WHERE search_text || ' ' || description GLOB '*[⁰¹²³⁴-⁹₀-₉]*'
);
INSERT INTO job_split_text (rowid, words)
  SELECT rowid, split_signs(search_text || ' ' || description) FROM jobs
  WHERE search_text || ' ' || description GLOB '*[⁰¹²³⁴-⁹₀-₉]*';
