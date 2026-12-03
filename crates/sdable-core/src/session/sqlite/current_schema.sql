BEGIN IMMEDIATE;
             CREATE TABLE sessions (
               id TEXT PRIMARY KEY,
               project_id TEXT NOT NULL,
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
             CREATE INDEX sessions_project_space ON sessions(project_id, session_space, status);
             CREATE INDEX sessions_subject ON sessions(project_id, subject_kind, subject_key);
             CREATE INDEX sessions_parent_order ON sessions(parent_session_id, delegated_order);

             CREATE TABLE session_context_changes (
               session_id TEXT NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
               ordinal INTEGER NOT NULL CHECK (ordinal >= 0),
               change_id TEXT NOT NULL,
               PRIMARY KEY (session_id, ordinal),
               UNIQUE (session_id, change_id)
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
               intent_snapshot TEXT
             );
             CREATE INDEX turns_session_started ON turns(session_id, started_at_ms);
             CREATE UNIQUE INDEX turns_one_active_per_session ON turns(session_id) WHERE outcome IS NULL;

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
             CREATE UNIQUE INDEX session_active_anchor_sequence
               ON session_anchors(session_id, sequence) WHERE active = 1;
             CREATE TABLE definition_proposals (
               event_id TEXT PRIMARY KEY REFERENCES session_anchors(event_id) ON DELETE CASCADE,
               session_id TEXT NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
               origin_turn_id TEXT,
               sequence INTEGER NOT NULL CHECK (sequence >= 0),
               review_json TEXT NOT NULL,
               fingerprint TEXT NOT NULL
             );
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
             CREATE TABLE delegated_facts (
               id TEXT PRIMARY KEY REFERENCES session_anchors(event_id) ON DELETE CASCADE,
               source_session_id TEXT NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
               source_turn_id TEXT NOT NULL,
               target_session_id TEXT NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
               sequence INTEGER NOT NULL CHECK (sequence >= 0),
               kind_json TEXT NOT NULL
             );
             CREATE TABLE pending_parent_deliveries (
               continuation_turn_id TEXT PRIMARY KEY,
               result_fact_id TEXT NOT NULL UNIQUE REFERENCES delegated_facts(id) ON DELETE CASCADE,
               content TEXT,
               claimed_by_turn_id TEXT,
               state TEXT NOT NULL
             );
             CREATE TABLE pending_delegated_messages (
               fact_id TEXT PRIMARY KEY REFERENCES delegated_facts(id) ON DELETE CASCADE,
               content TEXT,
               claimed_by_turn_id TEXT
             );

             CREATE TABLE command_receipts (
               id TEXT PRIMARY KEY,
               payload_hash TEXT NOT NULL,
               outcome_json TEXT NOT NULL
             );
             CREATE TABLE pending_action_receipts (
               turn_id TEXT PRIMARY KEY REFERENCES turns(id) ON DELETE CASCADE,
               action_execution_id TEXT NOT NULL UNIQUE
             );
             CREATE TABLE pending_delegated_followups (
               session_id TEXT PRIMARY KEY REFERENCES sessions(id) ON DELETE CASCADE,
               turn_id TEXT NOT NULL UNIQUE
             );
             CREATE TABLE session_message_queues (session_id TEXT PRIMARY KEY REFERENCES sessions(id) ON DELETE CASCADE, queue_json TEXT NOT NULL);
             CREATE TABLE storage_format_history (
               step_id TEXT PRIMARY KEY NOT NULL,
               source_version INTEGER NOT NULL,
               target_version INTEGER NOT NULL,
               checksum TEXT NOT NULL,
               record_kind TEXT NOT NULL CHECK(record_kind IN ('baseline','step'))
             ) STRICT;
             INSERT INTO storage_format_history(step_id,source_version,target_version,checksum,record_kind)
             VALUES('baseline',20,20,'baseline:sessions:20','baseline');
             PRAGMA user_version = 20;
             COMMIT;
