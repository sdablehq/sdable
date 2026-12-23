use super::*;
use crate::error::ErrorInput;
use crate::{
    change_runtime::{ChangeRuntimeCapabilities, ChangeRuntimeIntegrity, ChangeRuntimeState},
    session::ChangeSessionFacts,
};

#[cfg(test)]
use crate::session::SessionSummarySource;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangeListRecord {
    pub has_description: bool,
    pub id: ChangeId,
    pub project_id: ProjectId,
    pub title: String,
    pub stage: Stage,
    pub created_at_ms: Option<u64>,
    pub stage_entered_at_ms: Option<u64>,
    pub stage_entry_times: std::collections::BTreeMap<String, u64>,
    pub execution_state: ExecutionState,
    pub revision: Revision,
    pub attempt_id: Option<AttemptId>,
    pub spec_keys: Vec<String>,
    pub requirement_keys: Vec<String>,
    pub principle_keys: Vec<String>,
    pub context_change_ids: Vec<ChangeId>,
    pub destination_ref: Option<String>,
    pub observation: Option<DraftGitObservation>,
    pub frozen_definition: Option<FrozenDefinition>,
    pub candidate_basis: Option<String>,
    pub open_spec_change_name: Option<String>,
    pub workspace: WorkspaceRecord,
    pub definition_fingerprint: Option<String>,
    pub predecessor_change_id: Option<ChangeId>,
}
impl From<ChangeRecord> for ChangeListRecord {
    fn from(c: ChangeRecord) -> Self {
        Self {
            has_description: change_has_saved_content(&c.description),
            id: c.id,
            project_id: c.project_id,
            title: c.title,
            stage: c.stage,
            created_at_ms: c.created_at_ms,
            stage_entered_at_ms: c.stage_entered_at_ms,
            stage_entry_times: c.stage_entry_times,
            execution_state: c.execution_state,
            revision: c.revision,
            attempt_id: c.attempt_id,
            spec_keys: c.spec_keys,
            requirement_keys: c.requirement_keys,
            principle_keys: c.principle_keys,
            context_change_ids: c.context_change_ids,
            destination_ref: c.destination_ref,
            observation: c.observation,
            frozen_definition: c.frozen_definition,
            candidate_basis: c.candidate_basis,
            open_spec_change_name: c.open_spec_change_name,
            workspace: c.workspace,
            definition_fingerprint: c.definition_fingerprint,
            predecessor_change_id: c.predecessor_change_id,
        }
    }
}
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangeListProjection {
    pub change: ChangeListRecord,
    pub state: ChangeRuntimeState,
    pub integrity: ChangeRuntimeIntegrity,
    pub capabilities: ChangeRuntimeCapabilities,
    pub accept_execution: Option<crate::acceptance::AcceptExecution>,
    pub cleanup_progress: Option<crate::authority::cleanup::CleanupProgress>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub workspace_path: Option<String>,
    pub work_round: Option<crate::work_round::WorkRoundListSummary>,
}

impl AuthorityRepository {
    #[cfg(test)]
    pub fn change_summaries(
        &self,
        project: &ProjectId,
        ids: &[ChangeId],
        sessions: &dyn SessionSummarySource,
    ) -> Result<ChangeSummaryBatch, ErrorInput> {
        self.change_summaries_in(project, ids, sessions)
    }

    pub fn existing_change_ids(
        &self,
        project: &ProjectId,
        ids: &[ChangeId],
    ) -> Result<std::collections::BTreeSet<ChangeId>, ErrorInput> {
        if ids.len() > 100 {
            return Err(ErrorInput::from("Change summary batch exceeds limit"));
        }
        if ids.is_empty() {
            return Ok(Default::default());
        }
        let marks = vec!["?"; ids.len()].join(",");
        let mut values = vec![SqlValue::Text(project.as_str().to_owned())];
        values.extend(ids.iter().map(|id| SqlValue::Text(id.as_str().to_owned())));
        let present = self
            .db
            .prepare(&format!(
                "SELECT id FROM changes WHERE {}=? AND id IN ({marks})",
                read::PROJECT_OWNER
            ))
            .map_err(ErrorInput::from)?
            .query_map(rusqlite::params_from_iter(values), |row| {
                row.get::<_, String>(0).map(ChangeId::from)
            })
            .map_err(ErrorInput::from)?
            .collect::<Result<_, _>>()
            .map_err(ErrorInput::from)?;
        Ok(present)
    }

    #[cfg(test)]
    fn change_summaries_in(
        &self,
        project: &ProjectId,
        ids: &[ChangeId],
        sessions: &dyn SessionSummarySource,
    ) -> Result<ChangeSummaryBatch, ErrorInput> {
        if ids.len() > 100 {
            return Err(ErrorInput::from("Change summary batch exceeds limit"));
        }
        let requested: std::collections::BTreeSet<_> = ids.iter().cloned().collect();
        if requested.is_empty() {
            return Ok(ChangeSummaryBatch::default());
        }
        let tx = crate::project_storage::read_transaction(&self.db).map_err(ErrorInput::from)?;
        let present = self.existing_change_ids(project, ids)?;
        let missing = requested.difference(&present).cloned().collect();
        let present: Vec<_> = present.into_iter().collect();
        let items = self.change_list_in_transaction(&tx, project, present, sessions)?;
        tx.commit().map_err(ErrorInput::from)?;
        Ok(ChangeSummaryBatch { items, missing })
    }
}

#[derive(Debug, Default)]
pub struct ChangeSummaryBatch {
    pub items: Vec<ChangeListProjection>,
    pub missing: Vec<ChangeId>,
}

impl AuthorityRepository {
    #[cfg(test)]
    pub(super) fn change_list_in_transaction(
        &self,
        tx: &rusqlite::Connection,
        project: &ProjectId,
        ids: Vec<ChangeId>,
        sessions: &dyn SessionSummarySource,
    ) -> Result<Vec<ChangeListProjection>, ErrorInput> {
        let activity = sessions.read_change_activity(
            project,
            &ids,
            crate::session::ChangeSessionRead::Card,
        )?;
        self.change_list_from_activity(tx, project, ids, activity)
    }

    #[cfg(test)]
    pub(super) fn change_list_from_activity(
        &self,
        tx: &rusqlite::Connection,
        project: &ProjectId,
        ids: Vec<ChangeId>,
        activity: ChangeSessionFacts,
    ) -> Result<Vec<ChangeListProjection>, ErrorInput> {
        let facts = super::board_facts::BoardFacts::load(tx, project, &ids)?;
        self.project_change_list(ids, activity, facts)
    }

    pub(super) fn project_change_list(
        &self,
        ids: Vec<ChangeId>,
        mut activity: ChangeSessionFacts,
        facts: super::board_facts::BoardFacts,
    ) -> Result<Vec<ChangeListProjection>, ErrorInput> {
        let mut result = Vec::with_capacity(ids.len());
        for id in ids {
            let change = facts
                .changes
                .get(&id)
                .cloned()
                .ok_or_else(|| error("Change disappeared"))?;
            let has_description = facts.has_description.contains(&id);
            let cleanup_progress = facts.cleanup.get(&id).cloned();
            let (state, integrity, capabilities) = facts.runtime(
                &change,
                activity.active_sessions.remove(&id).unwrap_or_default(),
                activity
                    .pending_interactions
                    .remove(&id)
                    .unwrap_or_default(),
            )?;
            let mut summary: ChangeListRecord = change.into();
            summary.has_description = has_description;
            let work_round = facts
                .rounds
                .summary(&id, |session_id| activity.active_turns.contains(session_id))
                .or_else(|| {
                    facts.workflow.get(&id).map(|(playing, reason)| {
                        crate::work_round::WorkRoundListSummary {
                            playing: *playing,
                            pause_reason: if *playing { None } else { reason.clone() },
                            executor_wait: if *playing {
                                reason
                                    .as_deref()
                                    .and_then(crate::work_round::WorkRoundExecutorWait::from_reason)
                            } else {
                                None
                            },
                            working: false,
                            awaiting_human: false,
                            pending_blockers: None,
                            round: None,
                            latest_review: None,
                            latest_session_id: None,
                            worker_session_id: None,
                            last_active_session_id: None,
                            bound_session_ids: Vec::new(),
                        }
                    })
                });
            result.push(ChangeListProjection {
                change: summary,
                state,
                integrity,
                capabilities,
                accept_execution: None,
                cleanup_progress,
                workspace_path: None,
                work_round,
            });
        }
        Ok(result)
    }
}
