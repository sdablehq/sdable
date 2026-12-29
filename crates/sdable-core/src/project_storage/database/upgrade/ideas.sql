CREATE VIEW idea_sessions AS SELECT s.id,s.title,s.subject_kind,s.subject_key,l.space,v.owner
FROM sessions s LEFT JOIN exploration_sessions l ON l.session=s.id LEFT JOIN exploration_spaces v ON v.id=l.space
WHERE s.parent_session_id IS NULL AND s.session_space IS NOT NULL
AND s.intent_trigger IN ('"projectAssistant"','"changesNewSession"','"changeNewSession"','"refinePlan"','"draftDefinition"','"specsNewSession"','"principlesNewSession"','"guideNewSession"');
CREATE TABLE idea_points(
    id TEXT PRIMARY KEY NOT NULL,
    session TEXT NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
    body TEXT NOT NULL,
    recorder TEXT NOT NULL,
    created INTEGER NOT NULL,
    revision INTEGER NOT NULL DEFAULT 1,
    prior TEXT NOT NULL DEFAULT '[]'
);
CREATE INDEX idea_by_session ON idea_points(session,created);
CREATE TABLE idea_sources(
    point TEXT NOT NULL REFERENCES idea_points(id) ON DELETE CASCADE,
    ordinal INTEGER NOT NULL,
    event TEXT NOT NULL,
    revision INTEGER NOT NULL,
    quote TEXT NOT NULL,
    speaker TEXT NOT NULL,
    PRIMARY KEY(point,ordinal)
);
CREATE TABLE idea_links(
    a TEXT NOT NULL REFERENCES idea_points(id) ON DELETE CASCADE,
    b TEXT NOT NULL REFERENCES idea_points(id) ON DELETE CASCADE,
    CHECK(a<b), PRIMARY KEY(a,b)
);
CREATE INDEX idea_links_reverse ON idea_links(b,a);
CREATE TABLE idea_topics(
    id TEXT PRIMARY KEY NOT NULL,
    title TEXT NOT NULL,
    summary TEXT NOT NULL,
    revision INTEGER NOT NULL,
    manual INTEGER NOT NULL,
    created INTEGER NOT NULL,
    prior TEXT NOT NULL DEFAULT '[]'
);
CREATE TABLE idea_provenance(
    topic TEXT NOT NULL REFERENCES idea_topics(id) ON DELETE CASCADE,
    session TEXT NOT NULL,
    PRIMARY KEY(topic,session)
);
CREATE TABLE idea_members(
    topic TEXT NOT NULL REFERENCES idea_topics(id) ON DELETE CASCADE,
    point TEXT NOT NULL REFERENCES idea_points(id) ON DELETE CASCADE,
    PRIMARY KEY(topic,point)
);
CREATE INDEX idea_by_point ON idea_members(point,topic);
CREATE TABLE idea_fingerprints(digest TEXT PRIMARY KEY NOT NULL, point TEXT NOT NULL);
CREATE TABLE idea_receipts(id TEXT PRIMARY KEY NOT NULL,digest TEXT NOT NULL);
CREATE TABLE idea_queue_state(
    singleton INTEGER PRIMARY KEY CHECK(singleton=1),
    generation TEXT NOT NULL CHECK(length(generation)>0),
    needs_review INTEGER NOT NULL CHECK(needs_review IN (0,1))
);
CREATE TABLE idea_batches(
    session TEXT NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
    event TEXT NOT NULL,
    revision INTEGER NOT NULL,
    generation TEXT NOT NULL,
    state TEXT NOT NULL CHECK(state IN ('pending','failed','review','done')),
    PRIMARY KEY(session,event),
    FOREIGN KEY(session,event) REFERENCES session_history(session_id,event_id) ON DELETE CASCADE
);
CREATE INDEX idea_pending ON idea_batches(session,state);
