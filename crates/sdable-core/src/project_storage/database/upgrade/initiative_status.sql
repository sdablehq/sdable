CREATE TABLE initiatives_status_migrated (
    initiative_id TEXT PRIMARY KEY NOT NULL,
    creation_sequence INTEGER NOT NULL UNIQUE CHECK(creation_sequence > 0),
    title TEXT NOT NULL,
    description TEXT NOT NULL,
    status TEXT NOT NULL CHECK(status IN ('Active','Done','Abandoned')),
    source_json TEXT NOT NULL CHECK(json_valid(source_json) AND json_type(source_json)='object')
);

INSERT INTO initiatives_status_migrated
    (initiative_id,creation_sequence,title,description,status,source_json)
SELECT initiative_id,creation_sequence,title,description,
       CASE
         WHEN abandoned=1 THEN 'Abandoned'
         WHEN EXISTS(
           SELECT 1 FROM initiative_members m
           WHERE m.initiative_id=initiatives.initiative_id
         ) AND NOT EXISTS(
           SELECT 1 FROM initiative_members m
           LEFT JOIN changes c ON c.id=m.change_id
           WHERE m.initiative_id=initiatives.initiative_id AND c.stage IS NOT 'Done'
         ) THEN 'Done'
         ELSE 'Active'
       END,
       source_json
FROM initiatives;

DROP TABLE initiatives;
ALTER TABLE initiatives_status_migrated RENAME TO initiatives;

DELETE FROM initiative_membership
 WHERE initiative_id IN (
   SELECT initiative_id FROM initiatives WHERE status IN ('Done','Abandoned')
 );

DELETE FROM orchestration_queue_entries
 WHERE object_kind='initiative'
   AND object_id IN (
     SELECT initiative_id FROM initiatives WHERE status IN ('Done','Abandoned')
   );
