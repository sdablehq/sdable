CREATE TABLE session_history (
    session_id TEXT NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
    event_id TEXT NOT NULL,
    position INTEGER NOT NULL,
    revision INTEGER NOT NULL CHECK(revision >= 0),
    origin TEXT NOT NULL CHECK(origin IN ('local','stream','provider')),
    payload BLOB NOT NULL,
    PRIMARY KEY(session_id, event_id),
    UNIQUE(session_id, position)
);

CREATE TABLE session_history_images (
    digest TEXT PRIMARY KEY,
    original BLOB NOT NULL
);

CREATE TABLE session_history_references (
    session_id TEXT NOT NULL,
    event_id TEXT NOT NULL,
    slot INTEGER NOT NULL CHECK(slot >= 0),
    digest TEXT NOT NULL REFERENCES session_history_images(digest),
    used_at_ms INTEGER,
    PRIMARY KEY(session_id, event_id, slot),
    FOREIGN KEY(session_id, event_id) REFERENCES session_history(session_id, event_id) ON DELETE CASCADE
);
CREATE INDEX session_history_image_owners ON session_history_references(digest);
CREATE TRIGGER release_session_history_image AFTER DELETE ON session_history_references
BEGIN
    DELETE FROM session_history_images WHERE digest=OLD.digest
    AND NOT EXISTS(SELECT 1 FROM session_history_references WHERE digest=OLD.digest);
END;

CREATE TABLE session_history_gaps (
    session_id TEXT PRIMARY KEY REFERENCES sessions(id) ON DELETE CASCADE
);
INSERT INTO session_history_gaps
SELECT id FROM sessions WHERE provider_session_id IS NOT NULL
UNION SELECT session_id FROM turns
UNION SELECT session_id FROM session_anchors WHERE active=1;
