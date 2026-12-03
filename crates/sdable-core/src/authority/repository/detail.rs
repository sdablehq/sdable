use super::*;
use crate::{
    action::{ActionExecution, ActionStore},
    candidate::CandidateStore,
    error::ErrorInput,
    evidence::EvidenceStore,
    work_storage::{RecordSelection, ReviewSelection, read_owned_domain_filtered},
};

pub struct RecordedProofs {
    pub actions: ActionStore,
    pub evidence: EvidenceStore,
    pub candidates: CandidateStore,
}

impl RecordedProofs {
    pub fn read_recorded_projection(
        &self,
        runtime: &crate::change_runtime::ChangeRuntime,
        authority: &AuthorityStore,
    ) -> (
        crate::change_read_projection::ChangeReadProjection,
        Option<crate::error::ScopedError>,
    ) {
        ReviewSelection::new(&self.actions, &self.evidence, &self.candidates)
            .read_recorded_projection(runtime, authority, &Default::default())
    }
}

impl AuthorityRepository {
    pub fn accept_recovery_target(
        &self,
        project: &ProjectId,
        change: &ChangeId,
    ) -> Result<Option<(Stage, u64)>, ErrorInput> {
        let row: Option<(String, i64)> = self
            .db
            .query_row(
                &format!(
                    "SELECT stage,revision FROM changes WHERE {}=?1 AND id=?2",
                    read::PROJECT_OWNER
                ),
                (project.as_str(), change.as_str()),
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?;
        row.map(|(stage, revision)| {
            Ok((
                serde_json::from_value(Value::String(stage))?,
                u64::try_from(revision).map_err(ErrorInput::source)?,
            ))
        })
        .transpose()
    }

    pub fn change_verification_snapshot(
        &self,
        project: &ProjectId,
        change: &ChangeId,
        expected_revision: u64,
    ) -> Result<(AuthorityStore, RecordedProofs), ErrorInput> {
        self.with_read_snapshot(|repository| {
            let authority =
                hydrate::verification(&repository.db, project, change, expected_revision)?;
            let selection = RecordSelection::Change(change.clone());
            let proofs = RecordedProofs {
                actions: read_owned_domain_filtered(
                    &repository.db,
                    project,
                    &selection,
                    true,
                    &["work_actions", "work_round_submissions"],
                )?,
                evidence: read_owned_domain_filtered(
                    &repository.db,
                    project,
                    &selection,
                    true,
                    &["work_evidence", "work_bindings", "work_reviews"],
                )?,
                candidates: read_owned_domain_filtered(
                    &repository.db,
                    project,
                    &selection,
                    true,
                    &["work_candidates"],
                )?,
            };
            Ok((authority, proofs))
        })
    }

    pub fn change_detail_snapshot(
        &self,
        project: &ProjectId,
        change: &ChangeId,
    ) -> Result<(AuthorityStore, ActionStore), ErrorInput> {
        self.with_read_snapshot(|repository| {
            let authority = hydrate::change_detail(&repository.db, project, change)?;
            let record = authority.changes.get(change)
                .ok_or_else(|| AuthorityError::ChangeNotFound(change.clone()))?;
            if &record.project_id != project {
                return Err(AuthorityError::ProjectMismatch.into());
            }
            let mut statement = repository.db.prepare(
                "SELECT id,record_json FROM work_actions WHERE change_id=?1 AND (
                    (json_extract(record_json,'$.kind') IN ('approveAndRun','resumeChange')
                       AND json_extract(record_json,'$.status')<>'completed')
                    OR (json_extract(record_json,'$.kind')='implementChange'
                       AND json_extract(record_json,'$.status')='active')
                    OR (json_extract(record_json,'$.kind')='acceptChange'
                       AND (json_extract(record_json,'$.status') IN ('active','needsInput')
                         OR json_extract(record_json,'$.sourceCommandId')=(SELECT command_id FROM change_accept_progress WHERE change_id=?1)
                         OR json_extract(record_json,'$.resultSummary.acceptCommandId')=(SELECT command_id FROM change_accept_progress WHERE change_id=?1)))
                )",
            )?;
            let rows = statement.query_map([change.as_str()], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })?;
            Ok((authority, hydrate_actions(project, change, rows)?))
        })
    }

    pub fn discussion_context_snapshot(
        &self,
        project: &ProjectId,
        change: &ChangeId,
    ) -> Result<(AuthorityStore, ActionStore), ErrorInput> {
        self.with_read_snapshot(|repository| {
            let mut authority = hydrate::change_detail(&repository.db, project, change)?;
            let record = authority.changes.get(change)
                .ok_or_else(|| AuthorityError::ChangeNotFound(change.clone()))?;
            if &record.project_id != project {
                return Err(AuthorityError::ProjectMismatch.into());
            }
            hydrate::human_decisions(&repository.db, &mut authority, change)?;
            let decision_actions = serde_json::to_string(
                &authority.command_outcomes.values().filter_map(|outcome| match outcome {
                    CommandOutcome::AttentionResolution(receipt) => Some(&receipt.decision.execution_id),
                    _ => None,
                }).collect::<Vec<_>>(),
            )?;
            let mut statement = repository.db.prepare(
                "SELECT id,record_json FROM work_actions WHERE change_id=?1 AND (
                    (json_extract(record_json,'$.kind')='implementChange'
                        AND json_extract(record_json,'$.status')='active')
                    OR json_type(record_json,'$.resultSummary.humanDecision') IS NOT NULL
                    OR id IN (SELECT value FROM json_each(?2))
                    OR json_extract(record_json,'$.supersedesExecutionId') IN (SELECT value FROM json_each(?2))
                )",
            )?;
            let rows = statement.query_map((change.as_str(), decision_actions), |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })?;
            Ok((authority, hydrate_actions(project, change, rows)?))
        })
    }
}

fn hydrate_actions(
    project: &ProjectId,
    change: &ChangeId,
    rows: impl Iterator<Item = rusqlite::Result<(String, String)>>,
) -> Result<ActionStore, ErrorInput> {
    let mut actions = ActionStore::default();
    for row in rows {
        let (id, json) = row?;
        let action: ActionExecution = serde_json::from_str(&json)?;
        if action.id.as_str() != id
            || &action.project_id != project
            || action.change_id.as_ref() != Some(change)
        {
            return Err("Change lifecycle Action differs from its indexed scope".into());
        }
        actions.executions.insert(action.id.clone(), action);
    }
    Ok(actions)
}
