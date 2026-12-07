-- ProjectDatabase::create at release e2a67b02a, exported from sqlite_schema.
CREATE TABLE accept_preparation_requests (
 command_id TEXT PRIMARY KEY,
 project_id TEXT NOT NULL,
 request_json TEXT NOT NULL CHECK(json_valid(request_json)),
 state_json TEXT NOT NULL CHECK(json_valid(state_json))
);
CREATE TABLE attempts (
    id TEXT PRIMARY KEY NOT NULL,
    change_id TEXT NOT NULL REFERENCES changes(id) DEFERRABLE INITIALLY DEFERRED,
    target_ref TEXT NOT NULL,
    state TEXT NOT NULL CHECK(state IN ('Allocating','Bound','Failed','Retired')),
    UNIQUE(id, change_id)
) STRICT;
CREATE TABLE authority_command_receipts (
    domain TEXT NOT NULL CHECK(domain IN ('authority','review')),
    command_id TEXT NOT NULL,
    payload_basis TEXT NOT NULL,
    outcome_kind TEXT NOT NULL,
    outcome_json TEXT NOT NULL CHECK((json_valid(outcome_json) AND json_type(outcome_json)='object')),
    PRIMARY KEY(domain, command_id)
) STRICT;
CREATE TABLE authority_storage_meta (
    singleton INTEGER PRIMARY KEY CHECK(singleton = 1),
    source_sha256 TEXT NOT NULL,
    source_bytes INTEGER NOT NULL CHECK(source_bytes >= 0),
    imported INTEGER NOT NULL CHECK(imported IN (0,1)),
    published INTEGER NOT NULL DEFAULT 0 CHECK(published IN (0,1))
) STRICT;
CREATE TABLE change_accept_progress (
    change_id TEXT PRIMARY KEY NOT NULL REFERENCES changes(id) DEFERRABLE INITIALLY DEFERRED,
    revision INTEGER NOT NULL CHECK(revision >= 0),
    command_id TEXT NOT NULL,
    failed INTEGER NOT NULL CHECK(failed IN (0,1)),
    done INTEGER NOT NULL CHECK(done IN (0,1)),
    failure TEXT,
    presented_basis_json TEXT CHECK(presented_basis_json IS NULL OR (json_valid(presented_basis_json) AND json_type(presented_basis_json)='object')),
    finalization_started_at_ms INTEGER CHECK(finalization_started_at_ms >= 0),
    steps_json TEXT NOT NULL CHECK((json_valid(steps_json) AND json_type(steps_json)='array')),
    closing_json TEXT
) STRICT;
CREATE TABLE change_cleanup_progress (
    request_key TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL,
    change_id TEXT NOT NULL,
    expected_revision INTEGER NOT NULL CHECK(expected_revision>=0),
    kind TEXT NOT NULL CHECK(kind IN ('delete','remove')),
    completed_json TEXT NOT NULL CHECK(json_valid(completed_json) AND json_type(completed_json)='array'),
    failure TEXT,
    result_json TEXT CHECK(result_json IS NULL OR (json_valid(result_json) AND json_type(result_json)='object')),
    workspace_cleanup_json TEXT
        CHECK(workspace_cleanup_json IS NULL OR
            (json_valid(workspace_cleanup_json) AND json_type(workspace_cleanup_json)='object')),
    UNIQUE(project_id,change_id,expected_revision,kind)
) STRICT;
CREATE TABLE change_context_links (
    change_id TEXT NOT NULL REFERENCES changes(id) DEFERRABLE INITIALLY DEFERRED,
    context_change_id TEXT NOT NULL REFERENCES changes(id) DEFERRABLE INITIALLY DEFERRED,
    ordinal INTEGER NOT NULL CHECK(ordinal >= 0),
    PRIMARY KEY(change_id, context_change_id),
    UNIQUE(change_id, ordinal),
    CHECK(change_id <> context_change_id)
) STRICT;
CREATE TABLE change_definitions (
    change_id TEXT PRIMARY KEY NOT NULL REFERENCES changes(id),
    fingerprint TEXT,
    documents_json TEXT CHECK(documents_json IS NULL OR (json_valid(documents_json) AND json_type(documents_json)='object')),
    spec_impacts_json TEXT NOT NULL CHECK((json_valid(spec_impacts_json) AND json_type(spec_impacts_json)='array'))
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
CREATE TABLE change_history_imports (
    source_id TEXT PRIMARY KEY NOT NULL,
    event_id TEXT NOT NULL REFERENCES change_history_events(event_id) ON DELETE CASCADE,
    fact_json TEXT NOT NULL CHECK(json_valid(fact_json))
) STRICT;
CREATE TABLE change_history_node_events (
    event_id TEXT PRIMARY KEY NOT NULL REFERENCES change_history_events(event_id) ON DELETE CASCADE,
    node_id TEXT NOT NULL REFERENCES change_history_nodes(node_id) ON DELETE CASCADE,
    project_id TEXT NOT NULL,
    change_id TEXT NOT NULL,
    sequence INTEGER NOT NULL CHECK(sequence>0),
    execution_id TEXT
) STRICT;
CREATE TABLE change_history_node_steps (
    step_id TEXT PRIMARY KEY NOT NULL,
    node_id TEXT NOT NULL REFERENCES change_history_nodes(node_id) ON DELETE CASCADE,
    first_event_id TEXT NOT NULL REFERENCES change_history_events(event_id) ON DELETE CASCADE,
    first_sequence INTEGER NOT NULL CHECK(first_sequence>0),
    step_key TEXT NOT NULL,
    started_at_ms INTEGER CHECK(started_at_ms>=0),
    summary_json TEXT NOT NULL CHECK(json_valid(summary_json) AND json_type(summary_json)='object')
) STRICT;
CREATE TABLE change_history_nodes (
    node_id TEXT PRIMARY KEY NOT NULL,
    change_id TEXT NOT NULL REFERENCES change_history_streams(change_id) ON DELETE CASCADE,
    project_id TEXT NOT NULL,
    history_version INTEGER NOT NULL CHECK(history_version>0),
    group_key TEXT NOT NULL,
    first_event_id TEXT NOT NULL REFERENCES change_history_events(event_id) ON DELETE CASCADE,
    first_sequence INTEGER NOT NULL CHECK(first_sequence>0),
    start_event_id TEXT REFERENCES change_history_events(event_id),
    action_key TEXT,
    execution_id TEXT,
    order_sequence INTEGER CHECK(order_sequence>0),
    order_slot INTEGER CHECK(order_slot IN (0,1)),
    anchor_event_id TEXT NOT NULL REFERENCES change_history_events(event_id) ON DELETE CASCADE,
    sealed INTEGER NOT NULL CHECK(sealed IN (0,1)),
    summary_json TEXT NOT NULL CHECK(json_valid(summary_json) AND json_type(summary_json)='object'),
    CHECK((order_sequence IS NULL)=(order_slot IS NULL)),
    UNIQUE(change_id,group_key,first_sequence)
) STRICT;
CREATE TABLE change_history_streams (
    change_id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL,
    history_version INTEGER NOT NULL CHECK(history_version>0),
    last_sequence INTEGER NOT NULL CHECK(last_sequence>=0),
    complete_from_sequence INTEGER CHECK(complete_from_sequence>0),
    has_earlier_gap INTEGER NOT NULL CHECK(has_earlier_gap IN (0,1))
) STRICT;
CREATE TABLE change_prepared (
 change_id TEXT PRIMARY KEY REFERENCES changes(id) ON DELETE CASCADE,
 marked INTEGER NOT NULL CHECK(marked IN (0,1)),
 operation_id TEXT NOT NULL,
 revision INTEGER NOT NULL CHECK(revision >= 1)
);
CREATE TABLE change_prepared_commands (
 id TEXT PRIMARY KEY, project_id TEXT NOT NULL, payload TEXT NOT NULL, result_json TEXT NOT NULL CHECK(json_valid(result_json))
);
CREATE TABLE change_requirements (
    id TEXT PRIMARY KEY NOT NULL,
    change_id TEXT NOT NULL REFERENCES changes(id),
    ordinal INTEGER NOT NULL CHECK(ordinal >= 0),
    kind TEXT NOT NULL CHECK(kind IN ('openSpec','visualResult')),
    spec TEXT NOT NULL,
    operation TEXT NOT NULL CHECK(operation IN ('added','modified','removed')),
    content TEXT NOT NULL,
    scenarios_json TEXT NOT NULL CHECK((json_valid(scenarios_json) AND json_type(scenarios_json)='array')),
    content_fingerprint TEXT NOT NULL,
    UNIQUE(change_id, ordinal)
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
CREATE TABLE changes (
    id TEXT PRIMARY KEY NOT NULL,
    creation_key TEXT UNIQUE,
    title TEXT NOT NULL,
    description TEXT NOT NULL,
    stage TEXT NOT NULL CHECK(stage IN ('Draft','Running','Ready','Done','Cancelled')),
    execution_state TEXT NOT NULL CHECK(execution_state IN ('idle','active')),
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
    definition_edit_revision INTEGER NOT NULL DEFAULT 0 CHECK(definition_edit_revision >= 0),
    review_revision INTEGER NOT NULL DEFAULT 0 CHECK(review_revision >= 0),
    UNIQUE(workspace_id),
    FOREIGN KEY(current_attempt_id, id) REFERENCES attempts(id, change_id)
      DEFERRABLE INITIALLY DEFERRED
) STRICT;
CREATE TABLE configuration_values (
        kind TEXT PRIMARY KEY NOT NULL,
        envelope BLOB NOT NULL,
        checksum TEXT NOT NULL
    ) STRICT;
CREATE TABLE definition_material_generations (
    owner TEXT PRIMARY KEY NOT NULL,
    generation TEXT NOT NULL UNIQUE,
    request_id TEXT NOT NULL,
    phase TEXT NOT NULL CHECK(phase IN ('registered','active','closing','cleanup_proven')),
    source TEXT NOT NULL,
    common TEXT NOT NULL,
    commit_id TEXT NOT NULL,
    record_published INTEGER NOT NULL CHECK(record_published IN (0,1)),
    cleanup_request TEXT,
    CHECK ((phase IN ('registered','active') AND cleanup_request IS NULL) OR (phase IN ('closing','cleanup_proven') AND cleanup_request IS NOT NULL)),
    CHECK ((phase != 'registered' OR record_published=0) AND (phase != 'active' OR record_published=1))
);
CREATE TABLE definition_plan_project_confirmations (
    command_id TEXT PRIMARY KEY NOT NULL,
    plan_id TEXT NOT NULL REFERENCES definition_plan_projects(plan_id),
    version_id TEXT NOT NULL REFERENCES definition_plan_project_versions(version_id),
    action_execution_id TEXT NOT NULL UNIQUE,
    change_id TEXT,
    error_json TEXT CHECK(error_json IS NULL OR json_valid(error_json))
);
CREATE TABLE definition_plan_project_receipts (
    request_id TEXT PRIMARY KEY NOT NULL,
    payload_digest TEXT NOT NULL,
    material_commit TEXT NOT NULL,
    version_id TEXT UNIQUE REFERENCES definition_plan_project_versions(version_id)
);
CREATE TABLE definition_plan_project_versions (
    version_id TEXT PRIMARY KEY NOT NULL,
    plan_id TEXT NOT NULL REFERENCES definition_plan_projects(plan_id),
    sequence INTEGER NOT NULL CHECK(sequence > 0),
    review_json TEXT NOT NULL CHECK(json_valid(review_json) AND json_type(review_json)='object'),
    fingerprint TEXT NOT NULL,
    material_commit TEXT,
    source_ref TEXT,
    verified INTEGER NOT NULL CHECK(verified IN (0,1)),
    intent TEXT NOT NULL DEFAULT 'create' CHECK(intent IN ('create','revision')),
    revision_json TEXT CHECK(revision_json IS NULL OR (json_valid(revision_json) AND json_type(revision_json)='object')),
    UNIQUE(plan_id,sequence)
);
CREATE TABLE definition_plan_projects (
    plan_id TEXT PRIMARY KEY NOT NULL,
    creation_sequence INTEGER NOT NULL UNIQUE CHECK(creation_sequence > 0),
    abandoned INTEGER NOT NULL CHECK(abandoned IN (0,1)),
    save_admitted INTEGER NOT NULL CHECK(save_admitted IN (0,1)),
    target_change_id TEXT
);
CREATE TABLE definition_plan_revision_decisions (
    command_id TEXT PRIMARY KEY NOT NULL,
    plan_id TEXT NOT NULL REFERENCES definition_plan_projects(plan_id),
    version_id TEXT NOT NULL UNIQUE REFERENCES definition_plan_project_versions(version_id),
    action TEXT NOT NULL CHECK(action IN ('accept','decline','cancel','withdraw')),
    result_json TEXT CHECK(result_json IS NULL OR json_valid(result_json))
);
CREATE TABLE definition_plan_session_links (
    session_id TEXT NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
    plan_id TEXT NOT NULL REFERENCES definition_plan_projects(plan_id),
    PRIMARY KEY(session_id,plan_id)
);
CREATE TABLE definition_plan_version_sources (
    request_id TEXT PRIMARY KEY NOT NULL REFERENCES definition_plan_project_receipts(request_id),
    turn_id TEXT NOT NULL REFERENCES turns(id) ON DELETE CASCADE,
    anchor_json TEXT CHECK(anchor_json IS NULL OR json_valid(anchor_json))
);
CREATE TABLE definition_preparation_reservations (
    session_id TEXT NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
    turn_id TEXT NOT NULL REFERENCES turns(id) ON DELETE CASCADE,
    request_id TEXT NOT NULL,
    preparation_json TEXT NOT NULL CHECK(json_valid(preparation_json)),
    expected_json TEXT NOT NULL CHECK(json_valid(expected_json)),
    completed INTEGER NOT NULL CHECK(completed IN (0,1)),
    sequence INTEGER NOT NULL CHECK(sequence>0),
    PRIMARY KEY (session_id, turn_id, request_id),
    UNIQUE(session_id, turn_id, sequence)
);
CREATE TABLE definition_preparations (
    turn_id TEXT PRIMARY KEY REFERENCES turns(id) ON DELETE CASCADE,
    session_id TEXT NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
    material_commit TEXT NOT NULL,
    preparation_json TEXT CHECK(preparation_json IS NULL OR (json_valid(preparation_json) AND json_type(preparation_json)='object'))
);
CREATE TABLE definition_proposal_materials (
    event_id TEXT PRIMARY KEY REFERENCES definition_proposals(event_id) ON DELETE CASCADE,
    session_id TEXT NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
    material_commit TEXT NOT NULL
);
CREATE TABLE definition_proposals (
    event_id TEXT PRIMARY KEY REFERENCES session_anchors(event_id) ON DELETE CASCADE,
    session_id TEXT NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
    origin_turn_id TEXT,
    sequence INTEGER NOT NULL CHECK (sequence >= 0),
    review_json TEXT NOT NULL,
    fingerprint TEXT NOT NULL
);
CREATE TABLE definition_review_facts (
    event_id TEXT PRIMARY KEY REFERENCES session_anchors(event_id) ON DELETE CASCADE,
    session_id TEXT NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
    fact_json TEXT NOT NULL
);
CREATE TABLE definition_save_commands (
    command_id TEXT PRIMARY KEY,
    session_id TEXT NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
    command_json TEXT NOT NULL
);
CREATE TABLE delegated_facts (
    id TEXT PRIMARY KEY REFERENCES session_anchors(event_id) ON DELETE CASCADE,
    source_session_id TEXT NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
    source_turn_id TEXT NOT NULL,
    target_session_id TEXT NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
    sequence INTEGER NOT NULL CHECK (sequence >= 0),
    kind_json TEXT NOT NULL
);
CREATE TABLE effect_receipts (
    id TEXT PRIMARY KEY NOT NULL,
    project_id TEXT NOT NULL,
    change_id TEXT,
    lease_json TEXT NOT NULL CHECK((json_valid(lease_json) AND json_type(lease_json)='object')),
    description TEXT NOT NULL,
    state TEXT NOT NULL CHECK(state IN ('Prepared','Settled','Failed')),
    result TEXT
) STRICT;
CREATE TABLE interaction_responses (
    request_id TEXT PRIMARY KEY,
    session_id TEXT NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
    turn_id TEXT REFERENCES turns(id) ON DELETE SET NULL,
    event_id TEXT NOT NULL UNIQUE REFERENCES session_anchors(event_id),
    sequence INTEGER NOT NULL CHECK (sequence >= 0),
    kind TEXT NOT NULL,
    response_json TEXT NOT NULL,
    display_after_event_id TEXT,
    display_after_part_id TEXT
);
CREATE TABLE orchestration_authorizations (
 id TEXT PRIMARY KEY, project_id TEXT NOT NULL, record_json TEXT NOT NULL CHECK(json_valid(record_json))
);
CREATE TABLE orchestration_operations (
 id TEXT PRIMARY KEY,
 subscription_id TEXT NOT NULL REFERENCES orchestration_subscriptions(id),
 record_json TEXT NOT NULL CHECK(json_valid(record_json))
);
CREATE TABLE orchestration_projects (
 project_id TEXT PRIMARY KEY,
 record_json TEXT NOT NULL CHECK(json_valid(record_json))
);
CREATE TABLE orchestration_subscriptions (
 id TEXT PRIMARY KEY,
 project_id TEXT NOT NULL,
 change_id TEXT NOT NULL,
 source_key TEXT NOT NULL,
 active INTEGER NOT NULL CHECK(active IN (0,1)),
 record_json TEXT NOT NULL CHECK(json_valid(record_json)),
 UNIQUE(project_id,change_id,source_key)
);
CREATE TABLE pending_action_receipts (
    turn_id TEXT PRIMARY KEY REFERENCES turns(id) ON DELETE CASCADE,
    action_execution_id TEXT NOT NULL UNIQUE
);
CREATE TABLE pending_delegated_followups (
    session_id TEXT PRIMARY KEY REFERENCES sessions(id) ON DELETE CASCADE,
    turn_id TEXT NOT NULL UNIQUE
);
CREATE TABLE pending_delegated_messages (
    fact_id TEXT PRIMARY KEY REFERENCES delegated_facts(id) ON DELETE CASCADE,
    content TEXT,
    claimed_by_turn_id TEXT
);
CREATE TABLE pending_parent_deliveries (
    continuation_turn_id TEXT PRIMARY KEY,
    result_fact_id TEXT NOT NULL UNIQUE REFERENCES delegated_facts(id) ON DELETE CASCADE,
    content TEXT,
    claimed_by_turn_id TEXT,
    state TEXT NOT NULL
);
CREATE TABLE project_effect_state (
    project_id TEXT PRIMARY KEY NOT NULL,
    epoch INTEGER CHECK(epoch >= 0),
    lease_json TEXT CHECK(lease_json IS NULL OR (json_valid(lease_json) AND json_type(lease_json)='object')),
    CHECK(epoch IS NOT NULL OR lease_json IS NOT NULL)
) STRICT;
CREATE TABLE project_storage_owner (
           singleton INTEGER PRIMARY KEY CHECK(singleton=1),
           owner_project_id TEXT NOT NULL CHECK(length(owner_project_id)>0)
         );
CREATE TABLE session_anchors (
    event_id TEXT PRIMARY KEY,
    session_id TEXT NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
    sequence INTEGER NOT NULL CHECK (sequence >= 0),
    turn_id TEXT,
    kind TEXT NOT NULL,
    source TEXT,
    provider_turn_id TEXT,
    interrupted INTEGER NOT NULL CHECK (interrupted IN (0, 1)),
    replaces_event_id TEXT,
    active INTEGER NOT NULL CHECK (active IN (0, 1))
);
CREATE TABLE session_command_receipts (
    id TEXT PRIMARY KEY,
    payload_hash TEXT NOT NULL,
    outcome_json TEXT NOT NULL
);
CREATE TABLE session_context_changes (
    session_id TEXT NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
    ordinal INTEGER NOT NULL CHECK (ordinal >= 0),
    change_id TEXT NOT NULL,
    PRIMARY KEY (session_id, ordinal),
    UNIQUE (session_id, change_id)
);
CREATE TABLE session_interactions (
    id TEXT PRIMARY KEY NOT NULL,
    session_id TEXT,
    change_id TEXT,
    record_json TEXT NOT NULL
);
CREATE TABLE session_message_queues (
    session_id TEXT PRIMARY KEY REFERENCES sessions(id) ON DELETE CASCADE,
    queue_json TEXT NOT NULL
);
CREATE TABLE session_part_categories (
    turn_id TEXT NOT NULL REFERENCES turns(id) ON DELETE CASCADE,
    part_id TEXT NOT NULL CHECK(length(part_id)>0),
    category_json TEXT NOT NULL,
    ordinal INTEGER CHECK(ordinal >= 0),
    PRIMARY KEY(turn_id, part_id)
) STRICT;
CREATE TABLE sessions (
    id TEXT PRIMARY KEY,
    session_space TEXT,
    subject_kind TEXT,
    subject_key TEXT,
    created_stage TEXT,
    attempt_id TEXT,
    adapter TEXT NOT NULL,
    title TEXT,
    input_model TEXT,
    input_reasoning_effort TEXT,
    input_service_tier TEXT,
    status TEXT NOT NULL,
    revision INTEGER NOT NULL CHECK (revision >= 0),
    last_error TEXT,
    provider_session_id TEXT,
    provider_workspace TEXT,
    last_read_sequence INTEGER CHECK (last_read_sequence IS NULL OR last_read_sequence >= 0),
    intent_trigger TEXT,
    parent_session_id TEXT REFERENCES sessions(id) ON DELETE CASCADE,
    delegated_from_turn_id TEXT,
    delegated_task TEXT,
    delegated_order INTEGER CHECK (delegated_order IS NULL OR delegated_order > 0),
    delegated_workspace TEXT,
    CHECK ((subject_kind IS NULL) = (subject_key IS NULL)),
    CHECK ((parent_session_id IS NULL) = (delegated_from_turn_id IS NULL)),
    CHECK ((parent_session_id IS NULL) = (delegated_task IS NULL)),
    CHECK ((parent_session_id IS NULL) = (delegated_order IS NULL)),
    CHECK (delegated_workspace IS NULL OR parent_session_id IS NOT NULL),
    CHECK ((provider_session_id IS NULL) = (provider_workspace IS NULL))
);
CREATE TABLE turns (
    id TEXT PRIMARY KEY,
    session_id TEXT NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
    input_model TEXT,
    input_reasoning_effort TEXT,
    input_service_tier TEXT,
    permission_mode TEXT,
    input_fingerprint TEXT,
    action_execution_id TEXT,
    event_id TEXT NOT NULL UNIQUE,
    status TEXT NOT NULL,
    phase TEXT NOT NULL,
    outcome TEXT,
    provider_turn_id TEXT,
    started_at_ms INTEGER NOT NULL CHECK (started_at_ms >= 0),
    finished_at_ms INTEGER CHECK (finished_at_ms IS NULL OR finished_at_ms >= 0),
    error TEXT,
    revision INTEGER NOT NULL CHECK (revision >= 0),
    confirmed_definition_event_id TEXT,
    definition_confirmation_basis TEXT,
    intent_snapshot TEXT,
    definition_draft_basis TEXT,
    native_provider_session_id TEXT,
    provider_turns_json TEXT NOT NULL DEFAULT '[]',
    provider_duration_ms INTEGER CHECK(provider_duration_ms IS NULL OR provider_duration_ms >= 0)
);
CREATE TABLE work_actions (
    id TEXT NOT NULL CHECK(length(id)>0),
    change_id TEXT,
    action_id TEXT,
    session_id TEXT,
    record_json TEXT NOT NULL CHECK(json_valid(record_json)),
    PRIMARY KEY(id)
) STRICT;
CREATE TABLE work_bindings (
    id TEXT NOT NULL CHECK(length(id)>0),
    change_id TEXT,
    action_id TEXT,
    session_id TEXT,
    record_json TEXT NOT NULL CHECK(json_valid(record_json)),
    PRIMARY KEY(id)
) STRICT;
CREATE TABLE work_candidate_commands (
    id TEXT NOT NULL CHECK(length(id)>0),
    change_id TEXT,
    action_id TEXT,
    session_id TEXT,
    record_json TEXT NOT NULL CHECK(json_valid(record_json)),
    PRIMARY KEY(id)
) STRICT;
CREATE TABLE work_candidates (
    id TEXT NOT NULL CHECK(length(id)>0),
    change_id TEXT,
    action_id TEXT,
    session_id TEXT,
    record_json TEXT NOT NULL CHECK(json_valid(record_json)),
    PRIMARY KEY(id)
) STRICT;
CREATE TABLE work_evidence (
    id TEXT NOT NULL CHECK(length(id)>0),
    change_id TEXT,
    action_id TEXT,
    session_id TEXT,
    record_json TEXT NOT NULL CHECK(json_valid(record_json)),
    PRIMARY KEY(id)
) STRICT;
CREATE TABLE work_evidence_commands (
    id TEXT NOT NULL CHECK(length(id)>0),
    change_id TEXT,
    action_id TEXT,
    session_id TEXT,
    record_json TEXT NOT NULL CHECK(json_valid(record_json)),
    PRIMARY KEY(id)
) STRICT;
CREATE TABLE work_gate_configuration (
    id TEXT NOT NULL CHECK(length(id)>0),
    change_id TEXT,
    action_id TEXT,
    session_id TEXT,
    record_json TEXT NOT NULL CHECK(json_valid(record_json)),
    PRIMARY KEY(id)
) STRICT;
CREATE TABLE work_gate_results (
    ordinal INTEGER NOT NULL CHECK(ordinal>=0),
    change_id TEXT NOT NULL,
    action_id TEXT NOT NULL,
    record_json TEXT NOT NULL CHECK(json_valid(record_json)),
    PRIMARY KEY(ordinal)
) STRICT;
CREATE TABLE work_gate_sequence (
    singleton INTEGER PRIMARY KEY CHECK(singleton=1),
    next_ordinal INTEGER NOT NULL CHECK(next_ordinal>=0)
) STRICT;
CREATE TABLE work_pending_commits (
    id TEXT NOT NULL CHECK(length(id)>0),
    change_id TEXT,
    action_id TEXT,
    session_id TEXT,
    record_json TEXT NOT NULL CHECK(json_valid(record_json)),
    PRIMARY KEY(id)
) STRICT;
CREATE TABLE work_ready_requests (
    id TEXT NOT NULL CHECK(length(id)>0),
    change_id TEXT,
    action_id TEXT,
    session_id TEXT,
    record_json TEXT NOT NULL CHECK(json_valid(record_json)),
    PRIMARY KEY(id)
) STRICT;
CREATE TABLE work_review_git (
    review_id TEXT PRIMARY KEY NOT NULL REFERENCES work_reviews(id) ON DELETE CASCADE,
    head TEXT,
    target_head TEXT
) STRICT;
CREATE TABLE work_reviews (
    id TEXT NOT NULL CHECK(length(id)>0),
    change_id TEXT,
    action_id TEXT,
    session_id TEXT,
    record_json TEXT NOT NULL CHECK(json_valid(record_json)),
    PRIMARY KEY(id)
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
CREATE TABLE work_round_handoffs (
    id TEXT NOT NULL CHECK(length(id)>0),
    change_id TEXT,
    action_id TEXT,
    session_id TEXT,
    record_json TEXT NOT NULL CHECK(json_valid(record_json)),
    PRIMARY KEY(id)
) STRICT;
CREATE TABLE work_round_submissions (
    id TEXT NOT NULL CHECK(length(id)>0),
    change_id TEXT,
    action_id TEXT,
    session_id TEXT,
    record_json TEXT NOT NULL CHECK(json_valid(record_json)),
    PRIMARY KEY(id)
) STRICT;
CREATE TABLE work_round_workflows (
    change_id TEXT NOT NULL CHECK(length(change_id)>0),
    playing INTEGER NOT NULL CHECK(playing IN (0,1)),
    reason TEXT,
    updated_at_ms INTEGER NOT NULL CHECK(updated_at_ms>=0),
    PRIMARY KEY(change_id)
) STRICT;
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
CREATE INDEX attempts_change ON attempts(change_id, id);
CREATE INDEX change_context_reverse ON change_context_links(context_change_id, change_id);
CREATE INDEX change_history_execution ON change_history_nodes(project_id,change_id,execution_id,first_sequence);
CREATE INDEX change_history_execution_members ON change_history_node_events(project_id,change_id,execution_id,sequence);
CREATE INDEX change_history_main_order ON change_history_nodes(project_id,change_id,order_sequence,order_slot,node_id) WHERE order_sequence IS NOT NULL;
CREATE INDEX change_history_node_members ON change_history_node_events(project_id,change_id,node_id,sequence);
CREATE UNIQUE INDEX change_history_open_group ON change_history_nodes(project_id,change_id,group_key) WHERE sealed=0;
CREATE INDEX change_history_scope ON change_history_events(project_id,change_id,sequence);
CREATE INDEX change_history_step_cycle ON change_history_node_steps(node_id,step_key,started_at_ms);
CREATE INDEX change_history_steps_order ON change_history_node_steps(node_id,first_sequence,step_id);
CREATE INDEX changes_active_time ON changes((stage NOT IN ('Done','Cancelled')), COALESCE(-stage_entered_at_ms,1), id);
CREATE INDEX changes_created ON changes(created_at_ms DESC, id ASC);
CREATE INDEX changes_restart ON changes(execution_state, stage, id);
CREATE INDEX changes_stage ON changes(stage, id);
CREATE INDEX changes_stage_time ON changes(stage, COALESCE(-stage_entered_at_ms,1), id);
CREATE INDEX changes_time ON changes(COALESCE(-stage_entered_at_ms,1), id);
CREATE INDEX cleanup_by_change ON change_cleanup_progress(change_id);
CREATE INDEX cleanup_by_project ON change_cleanup_progress(project_id,change_id);
CREATE INDEX definition_plan_confirmations_plan
    ON definition_plan_project_confirmations(plan_id);
CREATE INDEX definition_plan_confirmations_version
    ON definition_plan_project_confirmations(version_id);
CREATE INDEX definition_plan_projects_target ON definition_plan_projects(target_change_id);
CREATE INDEX definition_plan_revision_decisions_plan ON definition_plan_revision_decisions(plan_id);
CREATE INDEX definition_plan_session_links_plan ON definition_plan_session_links(plan_id);
CREATE INDEX definition_plan_sources_turn ON definition_plan_version_sources(turn_id);
CREATE INDEX definition_plan_versions_intent ON definition_plan_project_versions(intent,plan_id);
CREATE INDEX effect_receipts_scope ON effect_receipts(project_id, change_id, state);
CREATE UNIQUE INDEX one_pending_cleanup_per_change ON change_cleanup_progress(change_id) WHERE result_json IS NULL;
CREATE UNIQUE INDEX orchestration_active_subscription
 ON orchestration_subscriptions(project_id,change_id)
 WHERE active=1 AND json_extract(record_json,'$.handedOver')=0;
CREATE UNIQUE INDEX session_active_anchor_sequence
    ON session_anchors(session_id, sequence) WHERE active = 1;
CREATE INDEX session_interactions_change ON session_interactions(change_id);
CREATE INDEX session_interactions_source ON session_interactions(session_id);
CREATE INDEX sessions_parent_order ON sessions(parent_session_id, delegated_order);
CREATE INDEX sessions_space ON sessions(session_space, status);
CREATE INDEX sessions_subject ON sessions(subject_kind, subject_key);
CREATE UNIQUE INDEX turns_one_active_per_session ON turns(session_id) WHERE outcome IS NULL;
CREATE INDEX turns_session_started ON turns(session_id, started_at_ms);
CREATE INDEX work_actions_action ON work_actions(action_id,id);
CREATE INDEX work_actions_change ON work_actions(change_id,id);
CREATE INDEX work_actions_session ON work_actions(session_id,id);
CREATE INDEX work_actions_source_command
    ON work_actions(json_extract(record_json,'$.sourceCommandId'),id)
    WHERE json_extract(record_json,'$.sourceCommandId') IS NOT NULL;
CREATE INDEX work_bindings_action ON work_bindings(action_id,id);
CREATE INDEX work_bindings_change ON work_bindings(change_id,id);
CREATE INDEX work_bindings_session ON work_bindings(session_id,id);
CREATE INDEX work_candidate_commands_action ON work_candidate_commands(action_id,id);
CREATE INDEX work_candidate_commands_change ON work_candidate_commands(change_id,id);
CREATE INDEX work_candidate_commands_session ON work_candidate_commands(session_id,id);
CREATE INDEX work_candidates_action ON work_candidates(action_id,id);
CREATE INDEX work_candidates_change ON work_candidates(change_id,id);
CREATE INDEX work_candidates_session ON work_candidates(session_id,id);
CREATE INDEX work_evidence_action ON work_evidence(action_id,id);
CREATE INDEX work_evidence_change ON work_evidence(change_id,id);
CREATE INDEX work_evidence_commands_action ON work_evidence_commands(action_id,id);
CREATE INDEX work_evidence_commands_change ON work_evidence_commands(change_id,id);
CREATE INDEX work_evidence_commands_session ON work_evidence_commands(session_id,id);
CREATE INDEX work_evidence_session ON work_evidence(session_id,id);
CREATE INDEX work_gate_configuration_action ON work_gate_configuration(action_id,id);
CREATE INDEX work_gate_configuration_change ON work_gate_configuration(change_id,id);
CREATE INDEX work_gate_configuration_session ON work_gate_configuration(session_id,id);
CREATE INDEX work_gate_results_change ON work_gate_results(change_id,ordinal);
CREATE INDEX work_pending_commits_action ON work_pending_commits(action_id,id);
CREATE INDEX work_pending_commits_change ON work_pending_commits(change_id,id);
CREATE INDEX work_pending_commits_session ON work_pending_commits(session_id,id);
CREATE INDEX work_ready_requests_action ON work_ready_requests(action_id,id);
CREATE INDEX work_ready_requests_change ON work_ready_requests(change_id,id);
CREATE INDEX work_ready_requests_session ON work_ready_requests(session_id,id);
CREATE INDEX work_reviews_action ON work_reviews(action_id,id);
CREATE INDEX work_reviews_change ON work_reviews(change_id,id);
CREATE INDEX work_reviews_session ON work_reviews(session_id,id);
CREATE INDEX work_round_blockers_round
    ON work_round_blockers(change_id, attempt_id, round_id, report_id, ordinal);
CREATE INDEX work_round_handoffs_action ON work_round_handoffs(action_id,id);
CREATE INDEX work_round_handoffs_change ON work_round_handoffs(change_id,id);
CREATE INDEX work_round_handoffs_session ON work_round_handoffs(session_id,id);
CREATE INDEX work_round_submissions_action ON work_round_submissions(action_id,id);
CREATE INDEX work_round_submissions_change ON work_round_submissions(change_id,id);
CREATE INDEX work_round_submissions_session ON work_round_submissions(session_id,id);
CREATE INDEX work_rounds_action ON work_rounds(action_id,id);
CREATE INDEX work_rounds_change ON work_rounds(change_id,id);
CREATE INDEX work_rounds_navigation
    ON work_rounds(change_id,round_ordinal DESC,id DESC,session_id,review_session_id);
CREATE INDEX work_rounds_open_attempt
    ON work_rounds(change_id,attempt_id,round_ordinal DESC,id DESC)
    WHERE round_outcome IS NULL;
CREATE INDEX work_rounds_reviewer_session ON work_rounds(review_session_id)
    WHERE review_session_id IS NOT NULL;
CREATE INDEX work_rounds_session ON work_rounds(session_id,id);
