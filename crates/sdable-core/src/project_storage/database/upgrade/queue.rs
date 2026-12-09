use super::*;
use crate::authority_storage::read::PROJECT_OWNER;

/// Recognizes the frozen version-seven layout before the waiting queue table exists.
pub(super) fn inspect_v7(db: &Connection, project: &ProjectId) -> Result<()> {
    validate_owner(db, project)?;
    super::super::schema::verify_v7(db)?;
    validate_configurations(db, project)?;
    orchestration::inspect_current(db, project)
}

/// Adds the waiting queue and seeds it from the version-seven candidate order.
pub(super) fn add_prepared_queue(db: &Connection, project: &ProjectId) -> Result<()> {
    inspect_v7(db, project)?;
    db.execute_batch(super::QUEUE_LAYOUT).map_err(failure)?;
    initialize(db, project)
}

fn initialize(db: &Connection, project: &ProjectId) -> Result<()> {
    let mut position = 0i64;
    let independent = {
        let mut statement = db
            .prepare(&format!(
                "SELECT c.id FROM changes c JOIN change_prepared p ON p.change_id=c.id
                 WHERE {PROJECT_OWNER}=?1 AND c.stage='Draft' AND p.marked=1
                   AND NOT EXISTS(
                     SELECT 1 FROM initiative_membership m WHERE m.change_id=c.id
                   )
                   AND NOT EXISTS(
                     SELECT 1 FROM orchestration_subscriptions s
                     WHERE s.project_id=?1 AND s.change_id=c.id
                       AND (s.active=1 OR s.source_key=p.operation_id)
                   )
                   AND NOT EXISTS(
                     SELECT 1 FROM change_prepared_commands r
                     WHERE r.id=('initiative-withdrawal:' || json_array(p.change_id,p.operation_id))
                   )
                 ORDER BY c.created_at_ms IS NULL,c.created_at_ms ASC,c.id ASC"
            ))
            .map_err(failure)?;
        statement
            .query_map([project.as_str()], |row| row.get::<_, String>(0))
            .map_err(failure)?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(failure)?
    };
    for id in independent {
        position += 1;
        insert(db, project, "change", &id, position)?;
    }
    let initiatives = {
        let mut statement = db
            .prepare(
                "SELECT i.initiative_id FROM initiatives i
                 WHERE i.abandoned=0
                   AND EXISTS(
                     SELECT 1 FROM initiative_membership m
                     WHERE m.initiative_id=i.initiative_id
                   )
                   AND NOT EXISTS(
                     SELECT 1 FROM initiative_membership m
                     LEFT JOIN changes c ON c.id=m.change_id
                     LEFT JOIN change_prepared p ON p.change_id=m.change_id
                     WHERE m.initiative_id=i.initiative_id
                       AND NOT (CASE
                         WHEN c.stage='Draft' THEN COALESCE(p.marked,0)=1
                         WHEN c.stage IN ('Running','Ready','Done') THEN 1
                         ELSE 0 END)
                   )
                   AND EXISTS(
                     SELECT 1 FROM initiative_membership m
                     JOIN changes c ON c.id=m.change_id
                     JOIN change_prepared p ON p.change_id=m.change_id
                     WHERE m.initiative_id=i.initiative_id
                       AND c.stage='Draft' AND p.marked=1
                       AND NOT EXISTS(
                         SELECT 1 FROM orchestration_subscriptions s
                         WHERE s.project_id=?1 AND s.change_id=c.id AND s.active=1
                       )
                   )
                 ORDER BY i.creation_sequence ASC,i.initiative_id ASC",
            )
            .map_err(failure)?;
        statement
            .query_map([project.as_str()], |row| row.get::<_, String>(0))
            .map_err(failure)?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(failure)?
    };
    for id in initiatives {
        position += 1;
        insert(db, project, "initiative", &id, position)?;
    }
    Ok(())
}

fn insert(db: &Connection, project: &ProjectId, kind: &str, id: &str, position: i64) -> Result<()> {
    db.execute(
        "INSERT INTO orchestration_queue_entries(project_id,object_kind,object_id,position,state)
         VALUES(?1,?2,?3,?4,'waiting')",
        (project.as_str(), kind, id, position),
    )
    .map_err(failure)?;
    Ok(())
}
