CREATE TABLE initiative_plan_view_sources (
    request_id TEXT PRIMARY KEY NOT NULL,
    initiative_id TEXT NOT NULL REFERENCES initiative_plan_drafts(initiative_id),
    version_id TEXT NOT NULL REFERENCES initiative_plan_versions(version_id),
    turn_id TEXT NOT NULL REFERENCES turns(id) ON DELETE CASCADE,
    anchor_json TEXT CHECK(anchor_json IS NULL OR json_valid(anchor_json))
);
CREATE INDEX initiative_plan_view_sources_turn
    ON initiative_plan_view_sources(turn_id);
