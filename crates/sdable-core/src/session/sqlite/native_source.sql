ALTER TABLE turns ADD COLUMN native_provider_session_id TEXT;
ALTER TABLE turns ADD COLUMN provider_turns_json TEXT NOT NULL DEFAULT '[]';
