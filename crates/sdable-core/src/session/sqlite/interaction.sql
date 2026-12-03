CREATE TABLE session_interactions (
    id TEXT PRIMARY KEY NOT NULL,
    session_id TEXT,
    change_id TEXT,
    record_json TEXT NOT NULL
);
CREATE INDEX session_interactions_source ON session_interactions(session_id);
CREATE INDEX session_interactions_change ON session_interactions(change_id);
