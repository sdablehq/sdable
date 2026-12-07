use crate::authority::{ChangeId, Stage};
use rusqlite::Connection;

pub(crate) const WITHDRAWN_MARKER_KEY: &str =
    "'initiative-withdrawal:' || json_array(p.change_id,p.operation_id)";

pub(crate) fn withdraw_automatic_markers(
    db: &Connection,
    project: &crate::ProjectId,
    initiative: &str,
) -> Result<(), crate::error::ErrorInput> {
    db.execute(
        &format!(
            "INSERT INTO change_prepared_commands(id,project_id,payload,result_json)
             SELECT {WITHDRAWN_MARKER_KEY},?1,
                    json_array(?1,p.change_id,p.revision,json('true')),
                    json_object('changeId',p.change_id,'marked',json('true'),
                                'operationId',p.operation_id,'revision',p.revision)
             FROM initiative_membership m JOIN change_prepared p USING(change_id)
             WHERE m.initiative_id=?2 AND p.marked=1 ON CONFLICT(id) DO NOTHING",
        ),
        (project.as_str(), initiative),
    )?;
    Ok(())
}

pub(crate) struct MemberReadiness {
    pub change_id: ChangeId,
    pub stage: Option<Stage>,
    pub marked: bool,
    pub editable: bool,
}

pub(crate) fn members(
    db: &Connection,
    initiative: &str,
) -> Result<Vec<MemberReadiness>, crate::error::ErrorInput> {
    let mut statement = db.prepare(
        "SELECT m.change_id,c.stage,coalesce(p.marked,0),
                NOT EXISTS(SELECT 1 FROM change_cleanup_progress q
                           WHERE q.change_id=m.change_id AND q.result_json IS NULL)
         FROM initiative_membership m
         LEFT JOIN changes c ON c.id=m.change_id
         LEFT JOIN change_prepared p ON p.change_id=m.change_id
         WHERE m.initiative_id=?1 ORDER BY m.change_id",
    )?;
    let rows = statement.query_map([initiative], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, Option<String>>(1)?,
            row.get(2)?,
            row.get::<_, bool>(3)?,
        ))
    })?;
    rows.map(|row| {
        let (id, stage, marked, writable) = row?;
        let stage = stage
            .map(|stage| serde_json::from_value(serde_json::Value::String(stage)))
            .transpose()?;
        Ok(MemberReadiness {
            change_id: ChangeId::from(id),
            stage,
            marked,
            editable: stage == Some(Stage::Draft) && writable,
        })
    })
    .collect()
}

pub(crate) fn ready(members: &[MemberReadiness]) -> bool {
    !members.is_empty()
        && members.iter().all(|member| match member.stage {
            Some(Stage::Draft) => member.marked,
            Some(Stage::Running | Stage::Ready | Stage::Done) => true,
            Some(Stage::Cancelled) | None => false,
        })
}
