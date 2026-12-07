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
