ALTER TABLE work_rounds ADD COLUMN attempt_id TEXT AS (json_extract(record_json,'$.attemptId')) VIRTUAL;
ALTER TABLE work_rounds ADD COLUMN round_ordinal INTEGER AS (json_extract(record_json,'$.ordinal')) VIRTUAL;
ALTER TABLE work_rounds ADD COLUMN round_outcome TEXT AS (json_extract(record_json,'$.outcome')) VIRTUAL;
ALTER TABLE work_rounds ADD COLUMN review_session_id TEXT AS (json_extract(record_json,'$.reviewSessionId')) VIRTUAL;

CREATE INDEX work_rounds_open_attempt
    ON work_rounds(change_id,attempt_id,round_ordinal DESC,id DESC)
    WHERE round_outcome IS NULL;
CREATE INDEX work_rounds_navigation
    ON work_rounds(change_id,round_ordinal DESC,id DESC,session_id,review_session_id);
CREATE INDEX work_rounds_reviewer_session ON work_rounds(review_session_id)
    WHERE review_session_id IS NOT NULL;

CREATE TABLE next_work_round_workflows (
    change_id TEXT NOT NULL CHECK(length(change_id)>0),
    playing INTEGER NOT NULL CHECK(playing IN (0,1)),
    reason TEXT,
    updated_at_ms INTEGER NOT NULL CHECK(updated_at_ms>=0),
    PRIMARY KEY(change_id)
) STRICT;
INSERT INTO next_work_round_workflows
    SELECT change_id,playing,reason,updated_at_ms FROM work_round_workflows;
DROP TABLE work_round_workflows;
ALTER TABLE next_work_round_workflows RENAME TO work_round_workflows;

CREATE TABLE next_work_round_blockers (
    id TEXT NOT NULL,
    change_id TEXT NOT NULL REFERENCES changes(id) ON DELETE CASCADE,
    attempt_id TEXT NOT NULL,
    round_id TEXT NOT NULL,
    report_id TEXT NOT NULL,
    ordinal INTEGER NOT NULL CHECK (ordinal >= 0),
    record_json TEXT CHECK (record_json IS NULL OR json_valid(record_json)),
    decision_command_id TEXT,
    PRIMARY KEY(id),
    UNIQUE(round_id, report_id, ordinal),
    UNIQUE(decision_command_id)
) STRICT;
INSERT INTO next_work_round_blockers
    SELECT id,change_id,attempt_id,round_id,report_id,ordinal,record_json,decision_command_id
    FROM work_round_blockers;
DROP TABLE work_round_blockers;
ALTER TABLE next_work_round_blockers RENAME TO work_round_blockers;
CREATE INDEX work_round_blockers_round
    ON work_round_blockers(change_id, attempt_id, round_id, report_id, ordinal);
