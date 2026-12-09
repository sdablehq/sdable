use super::*;
use crate::{
    authority::{CURRENT_DEFINITION_SQL, SAVED_CHANGE_CONTENT_SQL, Stage},
    authority_storage::read::PROJECT_OWNER,
    initiative_plan::{InitiativeStartBasis, ReadyInitiative, readiness},
};
use rusqlite::OptionalExtension;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreparedDraftCandidate {
    pub id: ChangeId,
    pub revision: u64,
    pub reference: Option<String>,
    pub initiative: Option<InitiativeStartBasis>,
    pub(super) marker: PreparedMarker,
    retry_of: Option<String>,
}

impl PreparedDraftCandidate {
    pub(super) fn initiative_start_key(&self) -> Result<Option<String>, AuthorityError> {
        self.initiative
            .as_ref()
            .map(|initiative| {
                let basis =
                    serde_json::to_string(&(&self.marker.operation_id, self.revision, initiative))
                        .map_err(error)?;
                Ok(format!("initiative-start:{basis}"))
            })
            .transpose()
    }

    pub(super) fn source_key(&self) -> Result<String, AuthorityError> {
        let Some(start) = self.initiative_start_key()? else {
            return Ok(self.marker.operation_id.clone());
        };
        Ok(match &self.retry_of {
            Some(operation) => format!("{start}:{operation}"),
            None => start,
        })
    }
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AdoptionCandidate {
    pub id: ChangeId,
    pub title: String,
    pub stage: Stage,
    pub revision: u64,
}

pub(super) enum CandidateScope<'a> {
    /// The next object in the saved project waiting order.
    Queue,
    /// One explicit top-level Change requested by the user.
    Change(&'a str),
    /// The next member of one explicit Initiative requested by the user.
    Initiative(&'a str),
}

pub(super) fn next_prepared_candidate(
    db: &Connection,
    project: &ProjectId,
) -> Result<Option<PreparedDraftCandidate>, AuthorityError> {
    prepared_candidate(db, project, CandidateScope::Queue)
}

pub(super) fn prepared_candidate(
    db: &Connection,
    project: &ProjectId,
    scope: CandidateScope<'_>,
) -> Result<Option<PreparedDraftCandidate>, AuthorityError> {
    use readiness::WITHDRAWN_MARKER_KEY;
    let queue_order = matches!(scope, CandidateScope::Queue);
    let (join, filter, extra) = match scope {
        CandidateScope::Queue => (
            "JOIN orchestration_queue_entries q
               ON q.project_id=?1 AND q.state='waiting'
              AND ((m.initiative_id IS NULL AND q.object_kind='change' AND q.object_id=c.id)
                OR (m.initiative_id IS NOT NULL AND q.object_kind='initiative'
                    AND q.object_id=m.initiative_id))",
            "",
            Vec::new(),
        ),
        CandidateScope::Change(id) => ("", " AND m.initiative_id IS NULL AND c.id=?2", vec![id]),
        CandidateScope::Initiative(id) => ("", " AND m.initiative_id=?2", vec![id]),
    };
    let order = if queue_order { "q.position," } else { "" };
    let mut statement = db.prepare(
        &format!(
            "SELECT c.id,c.revision,
                    CASE WHEN m.initiative_id IS NULL THEN json_extract(c.observation_json,'$.refName')
                         ELSE c.destination_ref END,p.operation_id,p.revision,
                    m.initiative_id
             FROM changes c JOIN change_prepared p ON p.change_id=c.id
             JOIN change_definitions d ON d.change_id=c.id
             LEFT JOIN initiative_membership m ON m.change_id=c.id
             {join}
             WHERE {PROJECT_OWNER}=?1 AND c.stage='Draft' AND p.marked=1
               AND ({SAVED_CHANGE_CONTENT_SQL})
               AND ({CURRENT_DEFINITION_SQL})
               AND (m.initiative_id IS NOT NULL OR NOT EXISTS(
                   SELECT 1 FROM change_prepared_commands r WHERE r.id=({WITHDRAWN_MARKER_KEY})
               ))
               AND NOT EXISTS(
                   SELECT 1 FROM orchestration_subscriptions s WHERE s.project_id=?1
                   AND s.change_id=c.id AND (s.active=1 OR (m.initiative_id IS NULL AND s.source_key=p.operation_id))
               ){filter}
             ORDER BY {order}
                      c.created_at_ms IS NULL,c.created_at_ms ASC,c.id ASC"
        ),
    ).map_err(error)?;
    let args = || {
        rusqlite::params_from_iter(std::iter::once(project.as_str()).chain(extra.iter().copied()))
    };
    let mut rows = statement.query(args()).map_err(error)?;
    let mut group: Option<(String, Option<ReadyInitiative>)> = None;
    while let Some(row) = rows.next().map_err(error)? {
        let initiative_id = row.get::<_, Option<String>>(5).map_err(error)?;
        let id = ChangeId::from(row.get::<_, String>(0).map_err(error)?);
        let initiative = if let Some(initiative_id) = initiative_id {
            if group
                .as_ref()
                .is_none_or(|(previous, _)| previous != &initiative_id)
            {
                group = Some((
                    initiative_id.clone(),
                    ReadyInitiative::read(db, initiative_id.clone()).map_err(error)?,
                ));
            }
            let Some((_, Some(ready))) = &group else {
                continue;
            };
            let Some(basis) = ready.start_basis(db, &id).map_err(error)? else {
                continue;
            };
            Some(basis)
        } else {
            None
        };
        let mut candidate = PreparedDraftCandidate {
            marker: PreparedMarker {
                change_id: id.clone(),
                marked: true,
                operation_id: row.get(3).map_err(error)?,
                revision: row.get::<_, i64>(4).map_err(error)? as u64,
            },
            id,
            revision: row.get::<_, i64>(1).map_err(error)? as u64,
            reference: row.get(2).map_err(error)?,
            initiative,
            retry_of: None,
        };
        if let Some(start) = candidate.initiative_start_key()? {
            let previous = db
                .query_row(
                    "SELECT o.id,json_extract(s.record_json,'$.settledReason')
                 FROM orchestration_subscriptions s JOIN orchestration_operations o ON o.id=s.id
                 WHERE s.project_id=?1 AND s.change_id=?2
                   AND json_extract(o.record_json,'$.basis.initiativeStartKey')=?3
                 ORDER BY s.rowid DESC LIMIT 1",
                    (project.as_str(), candidate.id.as_str(), start),
                    |row| Ok((row.get::<_, String>(0)?, row.get::<_, Option<String>>(1)?)),
                )
                .optional()
                .map_err(error)?;
            if let Some((id, reason)) = previous {
                if reason.as_deref() != Some("initiativeStartChanged") {
                    continue;
                }
                candidate.retry_of = Some(id);
            }
        }
        return Ok(Some(candidate));
    }
    Ok(None)
}

pub(super) fn adoption_candidates(
    db: &Connection,
    project: &ProjectId,
) -> Result<Vec<AdoptionCandidate>, AuthorityError> {
    let mut statement = db
        .prepare(&format!(
            "SELECT c.id,c.title,c.stage,c.revision FROM changes c
             WHERE {PROJECT_OWNER}=?1 AND c.stage IN ('Running','Ready')
               AND NOT EXISTS(SELECT 1 FROM initiative_membership m WHERE m.change_id=c.id)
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
