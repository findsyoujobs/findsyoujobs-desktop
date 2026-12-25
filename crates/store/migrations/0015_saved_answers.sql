ALTER TABLE llm_calls ADD COLUMN request_hash TEXT;
ALTER TABLE llm_calls ADD COLUMN answer TEXT CHECK ((answer IS NULL) = (request_hash IS NULL));
CREATE INDEX ix_llm_calls_answers ON llm_calls (operation_id, request_hash) WHERE answer IS NOT NULL;
