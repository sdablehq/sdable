
CREATE TABLE work_actions (
    id TEXT NOT NULL CHECK(length(id)>0),
    change_id TEXT,
    action_id TEXT,
    session_id TEXT,
    record_json TEXT NOT NULL CHECK(json_valid(record_json)),
    PRIMARY KEY(id)
) STRICT;
CREATE INDEX work_actions_change ON work_actions(change_id,id);
CREATE INDEX work_actions_action ON work_actions(action_id,id);
CREATE INDEX work_actions_session ON work_actions(session_id,id);
CREATE INDEX work_actions_source_command
    ON work_actions(json_extract(record_json,'$.sourceCommandId'),id)
    WHERE json_extract(record_json,'$.sourceCommandId') IS NOT NULL;

CREATE TABLE work_round_submissions (
    id TEXT NOT NULL CHECK(length(id)>0),
    change_id TEXT,
    action_id TEXT,
    session_id TEXT,
    record_json TEXT NOT NULL CHECK(json_valid(record_json)),
    PRIMARY KEY(id)
) STRICT;
CREATE INDEX work_round_submissions_change ON work_round_submissions(change_id,id);
CREATE INDEX work_round_submissions_action ON work_round_submissions(action_id,id);
CREATE INDEX work_round_submissions_session ON work_round_submissions(session_id,id);

CREATE TABLE work_pending_commits (
    id TEXT NOT NULL CHECK(length(id)>0),
    change_id TEXT,
    action_id TEXT,
    session_id TEXT,
    record_json TEXT NOT NULL CHECK(json_valid(record_json)),
    PRIMARY KEY(id)
) STRICT;
CREATE INDEX work_pending_commits_change ON work_pending_commits(change_id,id);
CREATE INDEX work_pending_commits_action ON work_pending_commits(action_id,id);
CREATE INDEX work_pending_commits_session ON work_pending_commits(session_id,id);

CREATE TABLE work_rounds (
    id TEXT NOT NULL CHECK(length(id)>0),
    change_id TEXT,
    action_id TEXT,
    session_id TEXT,
    record_json TEXT NOT NULL CHECK(json_valid(record_json)),
    attempt_id TEXT AS (json_extract(record_json,'$.attemptId')) VIRTUAL,
    round_ordinal INTEGER AS (json_extract(record_json,'$.ordinal')) VIRTUAL,
    round_outcome TEXT AS (json_extract(record_json,'$.outcome')) VIRTUAL,
    review_session_id TEXT AS (json_extract(record_json,'$.reviewSessionId')) VIRTUAL,
    PRIMARY KEY(id)
) STRICT;
CREATE INDEX work_rounds_change ON work_rounds(change_id,id);
CREATE INDEX work_rounds_action ON work_rounds(action_id,id);
CREATE INDEX work_rounds_session ON work_rounds(session_id,id);
CREATE INDEX work_rounds_open_attempt
    ON work_rounds(change_id,attempt_id,round_ordinal DESC,id DESC)
    WHERE round_outcome IS NULL;
CREATE INDEX work_rounds_navigation
    ON work_rounds(change_id,round_ordinal DESC,id DESC,session_id,review_session_id);
CREATE INDEX work_rounds_reviewer_session ON work_rounds(review_session_id)
    WHERE review_session_id IS NOT NULL;

CREATE TABLE work_round_handoffs (
    id TEXT NOT NULL CHECK(length(id)>0),
    change_id TEXT,
    action_id TEXT,
    session_id TEXT,
    record_json TEXT NOT NULL CHECK(json_valid(record_json)),
    PRIMARY KEY(id)
) STRICT;
CREATE INDEX work_round_handoffs_change ON work_round_handoffs(change_id,id);
CREATE INDEX work_round_handoffs_action ON work_round_handoffs(action_id,id);
CREATE INDEX work_round_handoffs_session ON work_round_handoffs(session_id,id);

CREATE TABLE work_evidence (
    id TEXT NOT NULL CHECK(length(id)>0),
    change_id TEXT,
    action_id TEXT,
    session_id TEXT,
    record_json TEXT NOT NULL CHECK(json_valid(record_json)),
    PRIMARY KEY(id)
) STRICT;
CREATE INDEX work_evidence_change ON work_evidence(change_id,id);
CREATE INDEX work_evidence_action ON work_evidence(action_id,id);
CREATE INDEX work_evidence_session ON work_evidence(session_id,id);

CREATE TABLE work_bindings (
    id TEXT NOT NULL CHECK(length(id)>0),
    change_id TEXT,
    action_id TEXT,
    session_id TEXT,
    record_json TEXT NOT NULL CHECK(json_valid(record_json)),
    PRIMARY KEY(id)
) STRICT;
CREATE INDEX work_bindings_change ON work_bindings(change_id,id);
CREATE INDEX work_bindings_action ON work_bindings(action_id,id);
CREATE INDEX work_bindings_session ON work_bindings(session_id,id);

CREATE TABLE work_reviews (
    id TEXT NOT NULL CHECK(length(id)>0),
    change_id TEXT,
    action_id TEXT,
    session_id TEXT,
    record_json TEXT NOT NULL CHECK(json_valid(record_json)),
    PRIMARY KEY(id)
) STRICT;
CREATE INDEX work_reviews_change ON work_reviews(change_id,id);
CREATE INDEX work_reviews_action ON work_reviews(action_id,id);
CREATE INDEX work_reviews_session ON work_reviews(session_id,id);

CREATE TABLE work_evidence_commands (
    id TEXT NOT NULL CHECK(length(id)>0),
    change_id TEXT,
    action_id TEXT,
    session_id TEXT,
    record_json TEXT NOT NULL CHECK(json_valid(record_json)),
    PRIMARY KEY(id)
) STRICT;
CREATE INDEX work_evidence_commands_change ON work_evidence_commands(change_id,id);
CREATE INDEX work_evidence_commands_action ON work_evidence_commands(action_id,id);
CREATE INDEX work_evidence_commands_session ON work_evidence_commands(session_id,id);

CREATE TABLE work_candidates (
    id TEXT NOT NULL CHECK(length(id)>0),
    change_id TEXT,
    action_id TEXT,
    session_id TEXT,
    record_json TEXT NOT NULL CHECK(json_valid(record_json)),
    PRIMARY KEY(id)
) STRICT;
CREATE INDEX work_candidates_change ON work_candidates(change_id,id);
CREATE INDEX work_candidates_action ON work_candidates(action_id,id);
CREATE INDEX work_candidates_session ON work_candidates(session_id,id);

CREATE TABLE work_candidate_commands (
    id TEXT NOT NULL CHECK(length(id)>0),
    change_id TEXT,
    action_id TEXT,
    session_id TEXT,
    record_json TEXT NOT NULL CHECK(json_valid(record_json)),
    PRIMARY KEY(id)
) STRICT;
CREATE INDEX work_candidate_commands_change ON work_candidate_commands(change_id,id);
CREATE INDEX work_candidate_commands_action ON work_candidate_commands(action_id,id);
CREATE INDEX work_candidate_commands_session ON work_candidate_commands(session_id,id);

CREATE TABLE work_gate_configuration (
    id TEXT NOT NULL CHECK(length(id)>0),
    change_id TEXT,
    action_id TEXT,
    session_id TEXT,
    record_json TEXT NOT NULL CHECK(json_valid(record_json)),
    PRIMARY KEY(id)
) STRICT;
CREATE INDEX work_gate_configuration_change ON work_gate_configuration(change_id,id);
CREATE INDEX work_gate_configuration_action ON work_gate_configuration(action_id,id);
CREATE INDEX work_gate_configuration_session ON work_gate_configuration(session_id,id);

CREATE TABLE work_ready_requests (
    id TEXT NOT NULL CHECK(length(id)>0),
    change_id TEXT,
    action_id TEXT,
    session_id TEXT,
    record_json TEXT NOT NULL CHECK(json_valid(record_json)),
    PRIMARY KEY(id)
) STRICT;
CREATE INDEX work_ready_requests_change ON work_ready_requests(change_id,id);
CREATE INDEX work_ready_requests_action ON work_ready_requests(action_id,id);
CREATE INDEX work_ready_requests_session ON work_ready_requests(session_id,id);

CREATE TABLE work_round_workflows (
    change_id TEXT NOT NULL CHECK(length(change_id)>0),
    playing INTEGER NOT NULL CHECK(playing IN (0,1)),
    reason TEXT,
    updated_at_ms INTEGER NOT NULL CHECK(updated_at_ms>=0),
    PRIMARY KEY(change_id)
) STRICT;

CREATE TABLE work_round_blockers (
    id TEXT NOT NULL,
    change_id TEXT NOT NULL REFERENCES changes(id) ON DELETE CASCADE,
    attempt_id TEXT NOT NULL,
    round_id TEXT NOT NULL,
    report_id TEXT NOT NULL,
    ordinal INTEGER NOT NULL CHECK (ordinal >= 0),
    record_json TEXT NOT NULL CHECK (json_valid(record_json)),
    decision_command_id TEXT,
    PRIMARY KEY(id),
    UNIQUE(round_id, report_id, ordinal),
    UNIQUE(decision_command_id)
) STRICT;
CREATE INDEX work_round_blockers_round
    ON work_round_blockers(change_id, attempt_id, round_id, report_id, ordinal);

CREATE TABLE work_gate_results (
    ordinal INTEGER NOT NULL CHECK(ordinal>=0),
    change_id TEXT NOT NULL,
    action_id TEXT NOT NULL,
    record_json TEXT NOT NULL CHECK(json_valid(record_json)),
    PRIMARY KEY(ordinal)
) STRICT;
CREATE INDEX work_gate_results_change ON work_gate_results(change_id,ordinal);

CREATE TABLE work_gate_sequence (
    singleton INTEGER PRIMARY KEY CHECK(singleton=1),
    next_ordinal INTEGER NOT NULL CHECK(next_ordinal>=0)
) STRICT;

CREATE TABLE work_review_git (
    review_id TEXT PRIMARY KEY NOT NULL REFERENCES work_reviews(id) ON DELETE CASCADE,
    head TEXT,
    target_head TEXT
) STRICT;
