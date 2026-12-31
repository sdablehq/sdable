CREATE TABLE idea_threads(
    point TEXT PRIMARY KEY NOT NULL REFERENCES idea_points(id) ON DELETE CASCADE,
    parent TEXT REFERENCES idea_points(id) ON DELETE SET NULL,
    manual_body INTEGER NOT NULL CHECK(manual_body IN (0,1)),
    manual_parent INTEGER NOT NULL CHECK(manual_parent IN (0,1)),
    source_offset INTEGER NOT NULL DEFAULT 0,
    CHECK(point <> parent)
);
CREATE INDEX idea_replies ON idea_threads(parent);
INSERT INTO idea_threads(point,manual_body,manual_parent)
SELECT id, recorder='Human' OR prior<>'[]', 0 FROM idea_points;

CREATE TABLE idea_exclusions(
    point TEXT NOT NULL REFERENCES idea_points(id) ON DELETE CASCADE,
    topic TEXT NOT NULL REFERENCES idea_topics(id) ON DELETE CASCADE,
    PRIMARY KEY(point,topic)
);
