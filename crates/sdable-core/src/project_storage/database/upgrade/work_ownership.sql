CREATE TABLE exploration_experiment_homes(
    experiment TEXT PRIMARY KEY NOT NULL REFERENCES exploration_experiments(id) ON DELETE CASCADE,
    space TEXT NOT NULL REFERENCES exploration_spaces(id)
);
CREATE INDEX exploration_home_experiments ON exploration_experiment_homes(space,experiment);
CREATE TABLE exploration_change_homes(
    change_id TEXT PRIMARY KEY NOT NULL REFERENCES changes(id) ON DELETE CASCADE,
    space TEXT NOT NULL REFERENCES exploration_spaces(id)
);
CREATE INDEX exploration_home_changes ON exploration_change_homes(space,change_id);
INSERT INTO exploration_experiment_homes
    SELECT experiment,min(space) FROM experiment_spaces GROUP BY experiment HAVING count(*)=1;
INSERT INTO exploration_change_homes
    SELECT change_id,min(space) FROM change_spaces WHERE linked GROUP BY change_id HAVING count(*)=1;

CREATE TABLE exploration_prior_changes(
    change_id TEXT NOT NULL REFERENCES changes(id) ON DELETE CASCADE,
    space TEXT NOT NULL REFERENCES exploration_spaces(id),
    PRIMARY KEY(change_id,space)
);
INSERT INTO exploration_prior_changes
    SELECT r.id,r.space FROM related_space_changes r JOIN changes c ON c.id=r.id
    WHERE NOT EXISTS (SELECT 1 FROM exploration_change_homes h WHERE h.change_id=r.id AND h.space=r.space);
DROP VIEW related_space_changes;

CREATE TABLE exploration_change_origins(
    change_id TEXT PRIMARY KEY NOT NULL REFERENCES changes(id) ON DELETE CASCADE,
    source TEXT,
    initial_space TEXT
);
INSERT INTO exploration_change_origins(change_id,source)
    SELECT c.change_id,min(t.session_id)
    FROM definition_plan_project_confirmations c
    JOIN changes x ON x.id=c.change_id
    JOIN definition_plan_project_receipts r ON r.version_id=c.version_id
    JOIN definition_plan_version_sources v ON v.request_id=r.request_id
    JOIN turns t ON t.id=v.turn_id
    GROUP BY c.change_id HAVING count(DISTINCT t.session_id)=1;
