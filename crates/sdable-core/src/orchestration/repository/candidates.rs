use super::*;
use crate::{
    authority::{CURRENT_DEFINITION_SQL, SAVED_CHANGE_CONTENT_SQL, Stage},
    authority_storage::read::PROJECT_OWNER,
};
use rusqlite::OptionalExtension;

#[derive(Debug, PartialEq, Eq)]
pub struct PreparedDraftCandidate {
    pub id: ChangeId,
    pub revision: u64,
    pub reference: Option<String>,
    pub(super) marker: PreparedMarker,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AdoptionCandidate {
    pub id: ChangeId,
    pub title: String,
    pub stage: Stage,
    pub revision: u64,
}

pub(super) fn next_prepared_candidate(
    db: &Connection,
    project: &ProjectId,
) -> Result<Option<PreparedDraftCandidate>, AuthorityError> {
    db.query_row(
        &format!(
            "SELECT c.id,c.revision,json_extract(c.observation_json,'$.refName'),p.operation_id,p.revision
             FROM changes c JOIN change_prepared p ON p.change_id=c.id
             JOIN change_definitions d ON d.change_id=c.id
             WHERE {PROJECT_OWNER}=?1 AND c.stage='Draft' AND p.marked=1
               AND ({SAVED_CHANGE_CONTENT_SQL})
               AND ({CURRENT_DEFINITION_SQL})
               AND NOT EXISTS(
                   SELECT 1 FROM orchestration_subscriptions s WHERE s.project_id=?1
                   AND s.change_id=c.id AND (s.active=1 OR s.source_key=p.operation_id)
               )
             ORDER BY c.created_at_ms IS NULL,c.created_at_ms ASC,c.id ASC LIMIT 1"
        ),
        [project.as_str()],
        |row| {
            let id = ChangeId::from(row.get::<_, String>(0)?);
            Ok(PreparedDraftCandidate {
                marker: PreparedMarker {
                    change_id: id.clone(),
                    marked: true,
                    operation_id: row.get(3)?,
                    revision: row.get::<_, i64>(4)? as u64,
                },
                id,
                revision: row.get::<_, i64>(1)? as u64,
                reference: row.get(2)?,
            })
        },
    )
    .optional()
    .map_err(error)
}

pub(super) fn adoption_candidates(
    db: &Connection,
    project: &ProjectId,
) -> Result<Vec<AdoptionCandidate>, AuthorityError> {
    let mut statement = db
        .prepare(&format!(
            "SELECT c.id,c.title,c.stage,c.revision FROM changes c
             WHERE {PROJECT_OWNER}=?1 AND c.stage IN ('Running','Ready')
               AND NOT EXISTS(
                   SELECT 1 FROM orchestration_subscriptions s WHERE s.project_id=?1
                   AND s.change_id=c.id AND s.active=1 AND json_extract(s.record_json,'$.handedOver')=0
               )
             ORDER BY c.stage DESC,c.stage_entered_at_ms DESC,c.id ASC"
        ))
        .map_err(error)?;
    let rows = statement
        .query_map([project.as_str()], |row| {
            Ok((
                ChangeId::from(row.get::<_, String>(0)?),
                row.get(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, i64>(3)? as u64,
            ))
        })
        .map_err(error)?;
    rows.map(|row| {
        let (id, title, stage, revision) = row.map_err(error)?;
        let stage = serde_json::from_value(serde_json::Value::String(stage)).map_err(error)?;
        Ok(AdoptionCandidate {
            id,
            title,
            stage,
            revision,
        })
    })
    .collect()
}
