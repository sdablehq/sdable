CREATE TABLE project_upgrade_archive (
    source TEXT NOT NULL,
    record_id TEXT NOT NULL,
    payload_json TEXT NOT NULL CHECK(json_valid(payload_json)),
    original_digest TEXT,
    PRIMARY KEY(source,record_id)
) STRICT;

INSERT INTO project_upgrade_archive
    SELECT 'definition',change_id,delivery_json,fingerprint FROM change_definitions WHERE delivery_json IS NOT NULL;
INSERT INTO project_upgrade_archive
    SELECT 'discussion',change_id,worker_discussion_json,NULL FROM change_definitions WHERE worker_discussion_json IS NOT NULL;
INSERT INTO project_upgrade_archive
    SELECT 'requirement',id,json_object('changeId',change_id,'ordinal',ordinal,'content',content,
        'spec',spec,'operation',operation,'scenarios',json(scenarios_json)),content_fingerprint
    FROM change_requirements WHERE kind='outcome';
INSERT INTO project_upgrade_archive
    SELECT 'proposal',version_id,review_json,fingerprint FROM definition_plan_project_versions
    WHERE json_type(review_json,'$.delivery') IS NOT NULL;
INSERT INTO project_upgrade_archive
    SELECT 'command',command_id,outcome_json,payload_basis FROM authority_command_receipts
    WHERE domain='authority' AND outcome_kind IN ('Change','Changes')
    AND (instr(outcome_json,'"delivery"') OR instr(outcome_json,'"legacyScope"') OR instr(outcome_json,'"outcome"'));

ALTER TABLE change_definitions DROP COLUMN worker_discussion_json;
ALTER TABLE change_definitions DROP COLUMN delivery_json;
ALTER TABLE change_requirements RENAME TO legacy_requirements;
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
INSERT INTO change_requirements(id,change_id,ordinal,kind,spec,operation,content,scenarios_json,content_fingerprint)
SELECT id,change_id,row_number() OVER (PARTITION BY change_id ORDER BY ordinal)-1,kind,spec,operation,content,scenarios_json,content_fingerprint FROM legacy_requirements WHERE kind!='outcome';
DROP TABLE legacy_requirements;
