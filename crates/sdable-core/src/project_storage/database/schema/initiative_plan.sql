CREATE TABLE initiative_plan_drafts (
    initiative_id TEXT PRIMARY KEY NOT NULL,
    creation_sequence INTEGER NOT NULL UNIQUE CHECK(creation_sequence > 0),
    abandoned INTEGER NOT NULL CHECK(abandoned IN (0,1)),
    target_kind TEXT NOT NULL CHECK(target_kind IN ('create','revise')),
    target_initiative_id TEXT REFERENCES initiative_plan_drafts(initiative_id),
    destination_ref TEXT NOT NULL,
    base_commit TEXT NOT NULL,
    CHECK (
        (target_kind = 'create' AND target_initiative_id IS NULL)
        OR (target_kind = 'revise' AND target_initiative_id IS NOT NULL)
    )
);
CREATE INDEX initiative_plan_drafts_target
    ON initiative_plan_drafts(target_initiative_id);

CREATE TABLE initiative_plan_versions (
    version_id TEXT PRIMARY KEY NOT NULL,
    initiative_id TEXT NOT NULL REFERENCES initiative_plan_drafts(initiative_id),
    sequence INTEGER NOT NULL CHECK(sequence > 0),
    title TEXT NOT NULL,
    description TEXT NOT NULL,
    fingerprint TEXT NOT NULL,
    UNIQUE(initiative_id,sequence)
);

CREATE TABLE initiative_plan_members (
    version_id TEXT NOT NULL REFERENCES initiative_plan_versions(version_id),
    member_key TEXT NOT NULL,
    member_kind TEXT NOT NULL CHECK(member_kind IN ('plan','change')),
    plan_id TEXT,
    plan_version_id TEXT,
    change_id TEXT,
    change_revision INTEGER,
    definition_fingerprint TEXT,
    frozen_revision INTEGER,
    frozen_fingerprint TEXT,
    definition_edit_revision INTEGER,
    depends_json TEXT NOT NULL CHECK(json_valid(depends_json) AND json_type(depends_json)='array'),
    PRIMARY KEY(version_id,member_key),
    CHECK (
        (member_kind = 'plan' AND plan_id IS NOT NULL AND plan_version_id IS NOT NULL
            AND change_id IS NULL AND change_revision IS NULL
            AND definition_fingerprint IS NULL AND frozen_revision IS NULL
            AND frozen_fingerprint IS NULL AND definition_edit_revision IS NULL)
        OR (member_kind = 'change' AND change_id IS NOT NULL AND change_revision IS NOT NULL
            AND definition_edit_revision IS NOT NULL
            AND plan_id IS NULL AND plan_version_id IS NULL)
    )
);
CREATE INDEX initiative_plan_members_change
    ON initiative_plan_members(change_id);

CREATE TABLE initiative_plan_receipts (
    request_id TEXT PRIMARY KEY NOT NULL,
    payload_digest TEXT NOT NULL,
    version_id TEXT UNIQUE REFERENCES initiative_plan_versions(version_id)
);

CREATE TABLE initiative_plan_session_links (
    session_id TEXT NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
    initiative_id TEXT NOT NULL REFERENCES initiative_plan_drafts(initiative_id),
    PRIMARY KEY(session_id,initiative_id)
);
CREATE INDEX initiative_plan_session_links_draft
    ON initiative_plan_session_links(initiative_id);

CREATE TABLE initiative_plan_member_bases (
    version_id TEXT NOT NULL REFERENCES initiative_plan_versions(version_id),
    member_key TEXT NOT NULL,
    basis_json TEXT NOT NULL CHECK(json_valid(basis_json) AND json_type(basis_json)='object'),
    PRIMARY KEY(version_id,member_key)
);

CREATE TABLE initiatives (
    initiative_id TEXT PRIMARY KEY NOT NULL,
    creation_sequence INTEGER NOT NULL UNIQUE CHECK(creation_sequence > 0),
    title TEXT NOT NULL,
    description TEXT NOT NULL,
    abandoned INTEGER NOT NULL CHECK(abandoned IN (0,1)),
    source_json TEXT NOT NULL CHECK(json_valid(source_json) AND json_type(source_json)='object')
);

CREATE TABLE initiative_members (
    initiative_id TEXT NOT NULL REFERENCES initiatives(initiative_id),
    change_id TEXT NOT NULL,
    depends_json TEXT NOT NULL CHECK(json_valid(depends_json) AND json_type(depends_json)='array'),
    PRIMARY KEY(initiative_id,change_id)
);
CREATE INDEX initiative_members_change ON initiative_members(change_id);

CREATE TABLE initiative_membership (
    change_id TEXT PRIMARY KEY NOT NULL,
    initiative_id TEXT NOT NULL REFERENCES initiatives(initiative_id)
);
CREATE INDEX initiative_membership_initiative ON initiative_membership(initiative_id);

CREATE TABLE initiative_versions (
    version_id TEXT PRIMARY KEY NOT NULL,
    initiative_id TEXT NOT NULL REFERENCES initiatives(initiative_id),
    sequence INTEGER NOT NULL CHECK(sequence > 0),
    title TEXT NOT NULL,
    description TEXT NOT NULL,
    fingerprint TEXT NOT NULL,
    members_json TEXT NOT NULL CHECK(json_valid(members_json) AND json_type(members_json)='array'),
    draft_version_id TEXT NOT NULL,
    draft_fingerprint TEXT NOT NULL,
    UNIQUE(initiative_id,sequence)
);

CREATE TABLE initiative_member_mappings (
    initiative_id TEXT NOT NULL REFERENCES initiatives(initiative_id),
    plan_id TEXT NOT NULL,
    plan_version_id TEXT NOT NULL,
    change_id TEXT NOT NULL,
    PRIMARY KEY(initiative_id,plan_id)
);
CREATE INDEX initiative_member_mappings_change
    ON initiative_member_mappings(initiative_id,change_id);

CREATE TABLE initiative_command_receipts (
    command_id TEXT PRIMARY KEY NOT NULL,
    initiative_id TEXT NOT NULL REFERENCES initiatives(initiative_id),
    operation TEXT NOT NULL CHECK(operation IN ('update','abandon','confirm')),
    payload_digest TEXT NOT NULL,
    result_json TEXT NOT NULL CHECK(json_valid(result_json) AND json_type(result_json)='object')
);

CREATE TABLE initiative_checks (
    check_id TEXT PRIMARY KEY NOT NULL,
    initiative_id TEXT NOT NULL REFERENCES initiative_plan_drafts(initiative_id),
    version_id TEXT NOT NULL REFERENCES initiative_plan_versions(version_id),
    target_commit TEXT NOT NULL,
    destination_ref TEXT NOT NULL,
    workflow TEXT NOT NULL,
    fingerprint TEXT NOT NULL,
    status TEXT NOT NULL CHECK(status IN ('passed','conflict')),
    diagnostics_json TEXT NOT NULL CHECK(json_valid(diagnostics_json)),
    progress_json TEXT NOT NULL CHECK(json_valid(progress_json) AND json_type(progress_json)='object'),
    creation_sequence INTEGER NOT NULL UNIQUE CHECK(creation_sequence > 0),
    UNIQUE(initiative_id,fingerprint)
);

CREATE TABLE initiative_check_members (
    check_id TEXT NOT NULL REFERENCES initiative_checks(check_id),
    initiative_id TEXT NOT NULL,
    member_key TEXT NOT NULL,
    basis_fingerprint TEXT NOT NULL,
    status TEXT NOT NULL CHECK(status IN ('passed','conflict','notExecuted')),
    reused INTEGER NOT NULL CHECK(reused IN (0,1)),
    diagnostics_json TEXT NOT NULL CHECK(json_valid(diagnostics_json)),
    PRIMARY KEY(check_id,member_key)
);
CREATE INDEX initiative_check_members_basis
    ON initiative_check_members(initiative_id,basis_fingerprint);
