ALTER TABLE change_definitions ADD COLUMN worker_discussion_json TEXT CHECK(worker_discussion_json IS NULL OR (json_valid(worker_discussion_json) AND json_type(worker_discussion_json)='object'));
ALTER TABLE change_definitions ADD COLUMN delivery_json TEXT CHECK(delivery_json IS NULL OR (json_valid(delivery_json) AND json_type(delivery_json)='object'));
ALTER TABLE change_requirements RENAME TO legacy_requirements;
CREATE TABLE change_requirements (
    id TEXT PRIMARY KEY NOT NULL,
    change_id TEXT NOT NULL REFERENCES changes(id),
    ordinal INTEGER NOT NULL CHECK(ordinal >= 0),
    kind TEXT NOT NULL CHECK(kind IN ('openSpec','visualResult','outcome')),
    spec TEXT NOT NULL,
    operation TEXT NOT NULL CHECK(operation IN ('added','modified','removed')),
    content TEXT NOT NULL,
    scenarios_json TEXT NOT NULL CHECK((json_valid(scenarios_json) AND json_type(scenarios_json)='array')),
    content_fingerprint TEXT NOT NULL,
    UNIQUE(change_id, ordinal)
) STRICT;
INSERT INTO change_requirements(id,change_id,ordinal,kind,spec,operation,content,scenarios_json,content_fingerprint)
SELECT id,change_id,ordinal,kind,spec,operation,content,scenarios_json,content_fingerprint FROM legacy_requirements;
DROP TABLE legacy_requirements;
