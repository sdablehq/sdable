-- Each experiment is project-scoped. Origin is historical context and
-- access provenance. Removing a navigation link must never rewrite it.
CREATE TABLE experiment_spaces(
    experiment TEXT NOT NULL REFERENCES exploration_experiments(id) ON DELETE CASCADE,
    space TEXT NOT NULL REFERENCES exploration_spaces(id) ON DELETE CASCADE,
    PRIMARY KEY(experiment,space)
);
CREATE INDEX experiments_by_space ON experiment_spaces(space,experiment);
INSERT INTO experiment_spaces SELECT id,space FROM exploration_experiments;
DROP INDEX exploration_experiment_space;
ALTER TABLE exploration_experiments ADD COLUMN origin_space TEXT;
UPDATE exploration_experiments SET origin_space=space;
ALTER TABLE exploration_experiments DROP COLUMN space;

-- An explicit exclusion hides a derived suggestion without destroying its source.
CREATE TABLE change_spaces(
    change_id TEXT NOT NULL REFERENCES changes(id) ON DELETE CASCADE,
    space TEXT NOT NULL REFERENCES exploration_spaces(id) ON DELETE CASCADE,
    linked INTEGER NOT NULL CHECK(linked IN (0,1)),
    PRIMARY KEY(change_id,space)
);
CREATE INDEX changes_by_space ON change_spaces(space,linked,change_id);
CREATE TABLE experiment_changes(
    experiment TEXT NOT NULL REFERENCES exploration_experiments(id) ON DELETE CASCADE,
    change_id TEXT NOT NULL REFERENCES changes(id) ON DELETE CASCADE,
    PRIMARY KEY(experiment,change_id)
);
CREATE INDEX experiments_by_change ON experiment_changes(change_id,experiment);

-- A fresh preview dispatch may be made from a project conversation.
ALTER TABLE exploration_dispatches RENAME TO old_dispatches;
CREATE TABLE exploration_dispatches(
    session TEXT PRIMARY KEY NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
    origin TEXT NOT NULL
);
INSERT INTO exploration_dispatches SELECT session,origin FROM old_dispatches;
DROP TABLE old_dispatches;

-- A derived link is a suggestion. The explicit choice wins, in both directions.
CREATE VIEW related_space_changes(space,id) AS
    WITH inferred(space,id) AS (
        SELECT x.space,substr(h.owner,length('definition:')+1)
              FROM experiment_spaces x
              JOIN exploration_works w ON w.experiment=x.experiment
              JOIN exploration_editions e ON e.artifact=w.id
              JOIN exploration_holds h ON h.version=e.id
             WHERE h.owner GLOB 'definition:*'
            UNION
            SELECT l.space,c.change_id FROM exploration_sessions l
              JOIN definition_plan_session_links p ON p.session_id=l.session
              JOIN definition_plan_project_confirmations c ON c.plan_id=p.plan_id
             WHERE c.error_json IS NULL AND c.change_id IS NOT NULL
            UNION
            SELECT s.space,m.change_id FROM exploration_sessions s
              JOIN initiative_plan_session_links l ON l.session_id=s.session
              JOIN initiative_plan_drafts d ON d.initiative_id=l.initiative_id
              JOIN initiative_membership m ON m.initiative_id=coalesce(d.target_initiative_id,d.initiative_id)
             WHERE (d.target_kind='create' OR EXISTS (
                 SELECT 1 FROM initiative_versions v JOIN initiative_plan_versions p ON p.version_id=v.draft_version_id
                 WHERE v.initiative_id=m.initiative_id AND p.initiative_id=d.initiative_id
             ))
    )
    SELECT space,change_id FROM change_spaces WHERE linked
    UNION
    SELECT space,id FROM inferred i WHERE NOT EXISTS (
        SELECT 1 FROM change_spaces c WHERE c.space=i.space AND c.change_id=i.id
    );
