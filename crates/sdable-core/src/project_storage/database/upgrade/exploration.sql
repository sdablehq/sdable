CREATE TABLE exploration_profiles(
    id TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL UNIQUE,
    retired INTEGER NOT NULL DEFAULT 0 CHECK(retired IN (0,1)),
    participated INTEGER NOT NULL DEFAULT 0 CHECK(participated IN (0,1))
);
CREATE TABLE exploration_spaces(
    id TEXT PRIMARY KEY NOT NULL,
    owner TEXT NOT NULL REFERENCES exploration_profiles(id),
    title TEXT NOT NULL,
    created INTEGER NOT NULL,
    archived INTEGER NOT NULL DEFAULT 0 CHECK(archived IN (0,1)),
    pinned INTEGER NOT NULL DEFAULT 0 CHECK(pinned IN (0,1)),
    waiting INTEGER NOT NULL DEFAULT 0 CHECK(waiting IN (0,1)),
    provisional INTEGER NOT NULL CHECK(provisional IN (0,1))
);
CREATE INDEX exploration_by_owner ON exploration_spaces(owner);
CREATE TABLE exploration_sessions(
    session TEXT PRIMARY KEY NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
    space TEXT NOT NULL REFERENCES exploration_spaces(id),
    source TEXT,
    inherited_gap INTEGER NOT NULL CHECK(inherited_gap IN (0,1)),
    delivered INTEGER NOT NULL DEFAULT 0,
    attached INTEGER NOT NULL
);
CREATE INDEX exploration_by_space ON exploration_sessions(space);
CREATE TABLE exploration_versions(
    id INTEGER PRIMARY KEY,
    source TEXT NOT NULL,
    event TEXT NOT NULL,
    revision INTEGER NOT NULL,
    origin TEXT NOT NULL,
    author TEXT,
    saved BLOB
);
CREATE UNIQUE INDEX exploration_live_version ON exploration_versions(source,event) WHERE saved IS NULL;
CREATE TABLE exploration_images(
    version INTEGER NOT NULL REFERENCES exploration_versions(id),
    slot INTEGER NOT NULL,
    digest TEXT NOT NULL REFERENCES session_history_images(digest),
    PRIMARY KEY(version,slot)
);
CREATE INDEX exploration_image_owners ON exploration_images(digest);
CREATE TABLE exploration_prefix(
    session TEXT NOT NULL REFERENCES exploration_sessions(session) ON DELETE CASCADE,
    ordinal INTEGER NOT NULL,
    version INTEGER NOT NULL REFERENCES exploration_versions(id),
    PRIMARY KEY(session,ordinal),
    UNIQUE(session,version)
);
CREATE TRIGGER exploration_before_rewrite BEFORE UPDATE OF payload,origin,revision ON session_history
BEGIN
    UPDATE exploration_versions SET saved=OLD.payload WHERE source=OLD.session_id AND event=OLD.event_id AND saved IS NULL;
END;
CREATE TRIGGER exploration_before_remove BEFORE DELETE ON session_history
BEGIN
    UPDATE exploration_versions SET saved=OLD.payload WHERE source=OLD.session_id AND event=OLD.event_id AND saved IS NULL;
END;
DROP TRIGGER release_session_history_image;
CREATE TRIGGER release_session_history_image AFTER DELETE ON session_history_references
BEGIN
    DELETE FROM session_history_images WHERE digest=OLD.digest
    AND NOT EXISTS(SELECT 1 FROM session_history_references WHERE digest=OLD.digest)
    AND NOT EXISTS(SELECT 1 FROM exploration_images WHERE digest=OLD.digest);
END;
CREATE TABLE exploration_notes(
    id TEXT PRIMARY KEY NOT NULL,
    space TEXT NOT NULL REFERENCES exploration_spaces(id),
    kind TEXT NOT NULL CHECK(kind IN ('idea','finding','agreement')),
    body TEXT NOT NULL,
    by_user INTEGER NOT NULL CHECK(by_user IN(0,1)),
    recorder TEXT NOT NULL,
    proposer TEXT NOT NULL,
    source TEXT,
    version INTEGER REFERENCES exploration_versions(id),
    replaces TEXT UNIQUE REFERENCES exploration_notes(id),
    created INTEGER NOT NULL
);
CREATE INDEX exploration_notes_by_space ON exploration_notes(space,created);
CREATE TABLE exploration_activity(
    seq INTEGER PRIMARY KEY AUTOINCREMENT,
    session TEXT NOT NULL,
    space TEXT NOT NULL REFERENCES exploration_spaces(id),
    kind TEXT NOT NULL,
    event TEXT,
    created INTEGER NOT NULL
);
CREATE INDEX exploration_activity_space ON exploration_activity(space,seq);
CREATE TABLE exploration_consultations(
    id TEXT PRIMARY KEY NOT NULL,
    sender TEXT NOT NULL REFERENCES exploration_sessions(session),
    recipient TEXT NOT NULL REFERENCES exploration_sessions(session),
    question TEXT NOT NULL,
    answer TEXT,
    asked INTEGER NOT NULL,
    answered INTEGER
);
CREATE INDEX exploration_questions ON exploration_consultations(recipient,answered);
CREATE TABLE exploration_receipts(
    id TEXT PRIMARY KEY NOT NULL,
    fingerprint TEXT NOT NULL,
    target TEXT NOT NULL
);
