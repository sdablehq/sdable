CREATE INDEX work_actions_source_command
    ON work_actions(json_extract(record_json,'$.sourceCommandId'),id)
    WHERE json_extract(record_json,'$.sourceCommandId') IS NOT NULL;

CREATE TABLE next_work_gate_results (
    ordinal INTEGER NOT NULL CHECK(ordinal>=0),
    change_id TEXT NOT NULL,
    action_id TEXT NOT NULL,
    record_json TEXT NOT NULL CHECK(json_valid(record_json)),
    PRIMARY KEY(ordinal)
) STRICT;
INSERT INTO next_work_gate_results SELECT ordinal,change_id,action_id,record_json FROM work_gate_results;
DROP TABLE work_gate_results;
ALTER TABLE next_work_gate_results RENAME TO work_gate_results;
CREATE INDEX work_gate_results_change ON work_gate_results(change_id,ordinal);

CREATE TABLE next_work_gate_sequence (
    singleton INTEGER PRIMARY KEY CHECK(singleton=1),
    next_ordinal INTEGER NOT NULL CHECK(next_ordinal>=0)
) STRICT;
INSERT INTO next_work_gate_sequence SELECT 1,next_ordinal FROM work_gate_sequence;
DROP TABLE work_gate_sequence;
ALTER TABLE next_work_gate_sequence RENAME TO work_gate_sequence;
