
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

CREATE TABLE definition_plan_projects (
    plan_id TEXT PRIMARY KEY NOT NULL,
    creation_sequence INTEGER NOT NULL UNIQUE CHECK(creation_sequence > 0),
    abandoned INTEGER NOT NULL CHECK(abandoned IN (0,1)),
    save_admitted INTEGER NOT NULL CHECK(save_admitted IN (0,1)),
    target_change_id TEXT
);
CREATE INDEX definition_plan_projects_target ON definition_plan_projects(target_change_id);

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
CREATE INDEX definition_plan_versions_intent ON definition_plan_project_versions(intent,plan_id);

CREATE TABLE definition_plan_project_receipts (
    request_id TEXT PRIMARY KEY NOT NULL,
    payload_digest TEXT NOT NULL,
    material_commit TEXT NOT NULL,
    version_id TEXT UNIQUE REFERENCES definition_plan_project_versions(version_id)
);

CREATE TABLE definition_plan_session_links (
    session_id TEXT NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
    plan_id TEXT NOT NULL REFERENCES definition_plan_projects(plan_id),
    PRIMARY KEY(session_id,plan_id)
);
CREATE INDEX definition_plan_session_links_plan ON definition_plan_session_links(plan_id);

CREATE TABLE definition_plan_project_confirmations (
    command_id TEXT PRIMARY KEY NOT NULL,
    plan_id TEXT NOT NULL REFERENCES definition_plan_projects(plan_id),
    version_id TEXT NOT NULL REFERENCES definition_plan_project_versions(version_id),
    action_execution_id TEXT NOT NULL UNIQUE,
    change_id TEXT,
    error_json TEXT CHECK(error_json IS NULL OR json_valid(error_json))
);
CREATE INDEX definition_plan_confirmations_version
    ON definition_plan_project_confirmations(version_id);
CREATE INDEX definition_plan_confirmations_plan
    ON definition_plan_project_confirmations(plan_id);

CREATE TABLE definition_plan_version_sources (
    request_id TEXT PRIMARY KEY NOT NULL REFERENCES definition_plan_project_receipts(request_id),
    turn_id TEXT NOT NULL REFERENCES turns(id) ON DELETE CASCADE,
    anchor_json TEXT CHECK(anchor_json IS NULL OR json_valid(anchor_json))
);
CREATE INDEX definition_plan_sources_turn ON definition_plan_version_sources(turn_id);

CREATE TABLE definition_plan_revision_decisions (
    command_id TEXT PRIMARY KEY NOT NULL,
    plan_id TEXT NOT NULL REFERENCES definition_plan_projects(plan_id),
    version_id TEXT NOT NULL UNIQUE REFERENCES definition_plan_project_versions(version_id),
    action TEXT NOT NULL CHECK(action IN ('accept','decline','cancel','withdraw')),
    result_json TEXT CHECK(result_json IS NULL OR json_valid(result_json))
);
CREATE INDEX definition_plan_revision_decisions_plan ON definition_plan_revision_decisions(plan_id);
