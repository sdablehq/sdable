CREATE TABLE authority_storage_meta (
    singleton INTEGER PRIMARY KEY CHECK(singleton = 1),
    source_sha256 TEXT NOT NULL,
    source_bytes INTEGER NOT NULL CHECK(source_bytes >= 0),
    imported INTEGER NOT NULL CHECK(imported IN (0,1)),
    published INTEGER NOT NULL DEFAULT 0 CHECK(published IN (0,1))
) STRICT;
CREATE TABLE changes (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL,
    title TEXT NOT NULL,
    description TEXT NOT NULL,
    stage TEXT NOT NULL CHECK(stage IN ('Draft','Running','Ready','Done','Cancelled')),
    execution_state TEXT NOT NULL CHECK(execution_state IN ('idle','active','awaitRun')),
    revision INTEGER NOT NULL CHECK(revision >= 0),
    current_attempt_id TEXT,
    created_at_ms INTEGER CHECK(created_at_ms >= 0),
    stage_entered_at_ms INTEGER CHECK(stage_entered_at_ms >= 0),
    stage_entry_times_json TEXT NOT NULL CHECK((json_valid(stage_entry_times_json) AND json_type(stage_entry_times_json)='object')),
    spec_keys_json TEXT NOT NULL CHECK((json_valid(spec_keys_json) AND json_type(spec_keys_json)='array')),
    principle_keys_json TEXT NOT NULL CHECK((json_valid(principle_keys_json) AND json_type(principle_keys_json)='array')),
    destination_ref TEXT,
    observation_json TEXT CHECK(observation_json IS NULL OR (json_valid(observation_json) AND json_type(observation_json)='object')),
    frozen_definition_json TEXT CHECK(frozen_definition_json IS NULL OR (json_valid(frozen_definition_json) AND json_type(frozen_definition_json)='object')),
    candidate_basis TEXT,
    open_spec_change_name TEXT,
    workspace_id TEXT NOT NULL,
    workspace_state TEXT NOT NULL CHECK(workspace_state IN ('planned','active','removed')),
    workspace_base_ref TEXT,
    workspace_base_head TEXT,
    workspace_revision INTEGER NOT NULL CHECK(workspace_revision >= 0),
    predecessor_change_id TEXT,
    definition_revision_json TEXT CHECK(definition_revision_json IS NULL OR (json_valid(definition_revision_json) AND json_type(definition_revision_json)='object')),
    UNIQUE(project_id, workspace_id),
    FOREIGN KEY(current_attempt_id, id) REFERENCES attempts(id, change_id)
      DEFERRABLE INITIALLY DEFERRED
) STRICT;
CREATE INDEX changes_project_id ON changes(project_id, id);
CREATE INDEX changes_project_stage ON changes(project_id, stage, id);
CREATE INDEX changes_restart ON changes(execution_state, stage, id);
CREATE TABLE change_definitions (
    change_id TEXT PRIMARY KEY NOT NULL REFERENCES changes(id),
    fingerprint TEXT,
    documents_json TEXT CHECK(documents_json IS NULL OR (json_valid(documents_json) AND json_type(documents_json)='object')),
    draft_originals_json TEXT CHECK(draft_originals_json IS NULL OR (json_valid(draft_originals_json) AND json_type(draft_originals_json)='array')),
    worker_discussion_json TEXT CHECK(worker_discussion_json IS NULL OR (json_valid(worker_discussion_json) AND json_type(worker_discussion_json)='object')),
    delivery_json TEXT CHECK(delivery_json IS NULL OR (json_valid(delivery_json) AND json_type(delivery_json)='object')),
    spec_impacts_json TEXT NOT NULL CHECK((json_valid(spec_impacts_json) AND json_type(spec_impacts_json)='array'))
) STRICT;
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
CREATE TABLE attempts (
    id TEXT PRIMARY KEY NOT NULL,
    change_id TEXT NOT NULL REFERENCES changes(id) DEFERRABLE INITIALLY DEFERRED,
    target_ref TEXT NOT NULL,
    state TEXT NOT NULL CHECK(state IN ('Allocating','Bound','Failed','Retired')),
    UNIQUE(id, change_id)
) STRICT;
CREATE INDEX attempts_change ON attempts(change_id, id);
CREATE TABLE command_receipts (
    domain TEXT NOT NULL CHECK(domain IN ('authority','review')),
    command_id TEXT NOT NULL,
    payload_basis TEXT NOT NULL,
    outcome_kind TEXT NOT NULL,
    outcome_json TEXT NOT NULL CHECK((json_valid(outcome_json) AND json_type(outcome_json)='object')),
    PRIMARY KEY(domain, command_id)
) STRICT;
CREATE TABLE change_reviews (
    change_id TEXT NOT NULL,
    kind TEXT NOT NULL CHECK(kind IN ('draft','submitted')),
    ordinal INTEGER NOT NULL CHECK(ordinal >= 0 AND (kind <> 'draft' OR ordinal = 0)),
    candidate_basis TEXT NOT NULL,
    revision INTEGER NOT NULL CHECK(revision >= 0),
    comments_json TEXT NOT NULL CHECK((json_valid(comments_json) AND json_type(comments_json)='object')),
    PRIMARY KEY(change_id, kind, ordinal)
) STRICT;
CREATE TABLE project_effect_state (
    project_id TEXT PRIMARY KEY NOT NULL,
    epoch INTEGER CHECK(epoch >= 0),
    lease_json TEXT CHECK(lease_json IS NULL OR (json_valid(lease_json) AND json_type(lease_json)='object')),
    CHECK(epoch IS NOT NULL OR lease_json IS NOT NULL)
) STRICT;
CREATE TABLE effect_receipts (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL,
    change_id TEXT,
    lease_json TEXT NOT NULL CHECK((json_valid(lease_json) AND json_type(lease_json)='object')),
    description TEXT NOT NULL,
    state TEXT NOT NULL CHECK(state IN ('Prepared','Settled','Failed')),
    result TEXT
) STRICT;
CREATE INDEX effect_receipts_scope ON effect_receipts(project_id, change_id, state);
CREATE TABLE change_accept_progress (
    change_id TEXT PRIMARY KEY NOT NULL REFERENCES changes(id) DEFERRABLE INITIALLY DEFERRED,
    revision INTEGER NOT NULL CHECK(revision >= 0),
    command_id TEXT NOT NULL,
    failed INTEGER NOT NULL CHECK(failed IN (0,1)),
    done INTEGER NOT NULL CHECK(done IN (0,1)),
    failure TEXT,
    presented_basis_json TEXT CHECK(presented_basis_json IS NULL OR (json_valid(presented_basis_json) AND json_type(presented_basis_json)='object')),
    finalization_started_at_ms INTEGER CHECK(finalization_started_at_ms >= 0),
    steps_json TEXT NOT NULL CHECK((json_valid(steps_json) AND json_type(steps_json)='array'))
) STRICT;
CREATE TABLE change_context_links (
    change_id TEXT NOT NULL REFERENCES changes(id) DEFERRABLE INITIALLY DEFERRED,
    context_change_id TEXT NOT NULL REFERENCES changes(id) DEFERRABLE INITIALLY DEFERRED,
    ordinal INTEGER NOT NULL CHECK(ordinal >= 0),
    PRIMARY KEY(change_id, context_change_id),
    UNIQUE(change_id, ordinal),
    CHECK(change_id <> context_change_id)
) STRICT;
CREATE INDEX change_context_reverse ON change_context_links(context_change_id, change_id);
CREATE TABLE change_cleanup_progress (
 request_key TEXT PRIMARY KEY NOT NULL,
 project_id TEXT NOT NULL,
 change_id TEXT NOT NULL,
 expected_revision INTEGER NOT NULL CHECK(expected_revision>=0),
 kind TEXT NOT NULL CHECK(kind IN ('delete','remove')),
 completed_json TEXT NOT NULL CHECK(json_valid(completed_json) AND json_type(completed_json)='array'),
 failure TEXT,
 result_json TEXT CHECK(result_json IS NULL OR (json_valid(result_json) AND json_type(result_json)='object')),
 UNIQUE(project_id,change_id,expected_revision,kind)
) STRICT;
CREATE UNIQUE INDEX one_pending_cleanup_per_change ON change_cleanup_progress(change_id) WHERE result_json IS NULL;
CREATE INDEX cleanup_by_change ON change_cleanup_progress(change_id);
CREATE INDEX cleanup_by_project ON change_cleanup_progress(project_id,change_id);

CREATE TABLE storage_format_history (
    step_id TEXT PRIMARY KEY NOT NULL,
    source_version INTEGER NOT NULL,
    target_version INTEGER NOT NULL,
    checksum TEXT NOT NULL,
    record_kind TEXT NOT NULL CHECK(record_kind IN ('baseline','step'))
) STRICT;
INSERT INTO storage_format_history(step_id,source_version,target_version,checksum,record_kind)
VALUES('baseline',6,6,'baseline:authority:6','baseline');
PRAGMA user_version = 6;
