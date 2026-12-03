CREATE TABLE change_history_streams (
    change_id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL,
    history_version INTEGER NOT NULL CHECK(history_version>0),
    last_sequence INTEGER NOT NULL CHECK(last_sequence>=0),
    complete_from_sequence INTEGER CHECK(complete_from_sequence>0),
    has_earlier_gap INTEGER NOT NULL CHECK(has_earlier_gap IN (0,1))
) STRICT;
CREATE TABLE change_history_events (
    event_id TEXT PRIMARY KEY NOT NULL,
    change_id TEXT NOT NULL REFERENCES change_history_streams(change_id) ON DELETE CASCADE,
    project_id TEXT NOT NULL,
    sequence INTEGER NOT NULL CHECK(sequence>0),
    kind TEXT NOT NULL,
    schema_version INTEGER NOT NULL CHECK(schema_version>0),
    source_json TEXT NOT NULL CHECK(json_valid(source_json) AND json_type(source_json)='object'),
    occurred_at_ms INTEGER CHECK(occurred_at_ms>=0),
    recorded_at_ms INTEGER NOT NULL CHECK(recorded_at_ms>=0),
    payload_json TEXT NOT NULL CHECK(json_valid(payload_json) AND json_type(payload_json)='object'),
    UNIQUE(change_id,sequence)
) STRICT;
CREATE INDEX change_history_scope ON change_history_events(project_id,change_id,sequence);
CREATE TABLE change_history_imports (
    source_id TEXT PRIMARY KEY NOT NULL,
    event_id TEXT NOT NULL REFERENCES change_history_events(event_id) ON DELETE CASCADE,
    fact_json TEXT NOT NULL CHECK(json_valid(fact_json))
) STRICT;
