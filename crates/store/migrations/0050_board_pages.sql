-- Each page that the app loaded of a job board that gives a number of them an hour, and each refusal.
CREATE TABLE board_pages (
    source TEXT NOT NULL,
    url TEXT NOT NULL,
    read_at INTEGER NOT NULL,
    is_refusal INTEGER NOT NULL CHECK (is_refusal IN (0, 1))
);
CREATE INDEX ix_board_pages_source ON board_pages (source, read_at);
