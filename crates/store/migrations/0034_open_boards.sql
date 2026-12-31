INSERT INTO sources (url, source, id, origin, added_at)
SELECT *, lower(hex(randomblob(16))), 'registry', 0 FROM (VALUES
  ('https://remoteok.com', 'remoteok'),
  ('https://remotive.com', 'remotive'),
  ('https://www.arbeitnow.com', 'arbeitnow'),
  ('https://news.ycombinator.com', 'hackernews')
);
