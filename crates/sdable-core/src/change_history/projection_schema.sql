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
CREATE UNIQUE INDEX change_history_open_group ON change_history_nodes(project_id,change_id,group_key) WHERE sealed=0;
CREATE INDEX change_history_main_order ON change_history_nodes(project_id,change_id,order_sequence,order_slot,node_id) WHERE order_sequence IS NOT NULL;
CREATE INDEX change_history_execution ON change_history_nodes(project_id,change_id,execution_id,first_sequence);
CREATE TABLE change_history_node_events (
    event_id TEXT PRIMARY KEY NOT NULL REFERENCES change_history_events(event_id) ON DELETE CASCADE,
    node_id TEXT NOT NULL REFERENCES change_history_nodes(node_id) ON DELETE CASCADE,
    project_id TEXT NOT NULL,
    change_id TEXT NOT NULL,
    sequence INTEGER NOT NULL CHECK(sequence>0),
    execution_id TEXT
) STRICT;
CREATE INDEX change_history_node_members ON change_history_node_events(project_id,change_id,node_id,sequence);
CREATE INDEX change_history_execution_members ON change_history_node_events(project_id,change_id,execution_id,sequence);
CREATE TABLE change_history_node_steps (
    step_id TEXT PRIMARY KEY NOT NULL,
    node_id TEXT NOT NULL REFERENCES change_history_nodes(node_id) ON DELETE CASCADE,
    first_event_id TEXT NOT NULL REFERENCES change_history_events(event_id) ON DELETE CASCADE,
    first_sequence INTEGER NOT NULL CHECK(first_sequence>0),
    step_key TEXT NOT NULL,
    started_at_ms INTEGER CHECK(started_at_ms>=0),
    summary_json TEXT NOT NULL CHECK(json_valid(summary_json) AND json_type(summary_json)='object')
) STRICT;
CREATE INDEX change_history_steps_order ON change_history_node_steps(node_id,first_sequence,step_id);
CREATE INDEX change_history_step_cycle ON change_history_node_steps(node_id,step_key,started_at_ms);
