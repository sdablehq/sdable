use super::*;
use crate::action::{ActionExecutionId, ActionStore};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HumanDecisionRecord {
    pub resolution: AttentionResolution,
    pub effective: bool,
}

impl HumanDecisionRecord {
    pub fn context_projection(&self) -> serde_json::Value {
        projection(&self.resolution)
    }
}

fn projection(receipt: &AttentionResolution) -> serde_json::Value {
    serde_json::json!({
        "resolution": receipt.decision.resolution,
        "originalReason": receipt.decision.original_reason,
        "originalBlockers": receipt.decision.original_blockers,
        "definitionRevision": receipt.change.frozen_definition.as_ref().map(|d| d.revision),
        "commandId": receipt.command_id,
    })
}

impl AuthorityStore {
    pub fn human_decisions(
        &self,
        change: &ChangeRecord,
        actions: &ActionStore,
    ) -> Result<Vec<HumanDecisionRecord>, AuthorityError> {
        for (command, outcome) in &self.command_outcomes {
            if let CommandOutcome::AttentionResolution(receipt) = outcome {
                if receipt.change.id == change.id
                    && (receipt.command_id != *command
                        || receipt.change.project_id != change.project_id)
                {
                    return Err(AuthorityError::Persistence(
                        "Human decision command identity mismatch".into(),
                    ));
                }
            }
        }
        let records = self.decision_records(change, actions);
        let scoped = actions.executions_for_project(&change.project_id);
        for action in scoped
            .iter()
            .filter(|a| a.change_id.as_ref() == Some(&change.id))
        {
            let summary = action
                .result_summary
                .as_ref()
                .and_then(|v| v.get("humanDecision"));
            let matching: Vec<_> = records
                .iter()
                .filter(|r| r.resolution.decision.execution_id == action.id.as_str())
                .collect();
            match (summary, matching.as_slice()) {
                (None, []) => {}
                (Some(value), [record]) if value == &projection(&record.resolution) => {}
                _ => {
                    return Err(AuthorityError::Persistence(format!(
                        "Human decision source mismatch for Action {}",
                        action.id.as_str()
                    )));
                }
            }
        }
        for record in &records {
            let receipt = &record.resolution;
            let action = actions
                .execution(&ActionExecutionId::from(
                    receipt.decision.execution_id.clone(),
                ))
                .ok_or_else(|| {
                    AuthorityError::Persistence("Human decision Action is missing".into())
                })?;
            if action.project_id != change.project_id
                || action.change_id.as_ref() != Some(&change.id)
            {
                return Err(AuthorityError::ProjectMismatch);
            }
        }
        Ok(records)
    }

    pub(crate) fn decision_records(
        &self,
        change: &ChangeRecord,
        actions: &ActionStore,
    ) -> Vec<HumanDecisionRecord> {
        let receipts: Vec<_> = self
            .command_outcomes
            .iter()
            .filter_map(|(command, outcome)| match outcome {
                CommandOutcome::AttentionResolution(receipt)
                    if receipt.change.project_id == change.project_id
                        && receipt.change.id == change.id
                        && &receipt.command_id == command =>
                {
                    Some(receipt)
                }
                _ => None,
            })
            .collect();
        let replaced: BTreeSet<_> = actions
            .executions_for_project(&change.project_id)
            .into_iter()
            .filter(|action| action.change_id.as_ref() == Some(&change.id))
            .filter_map(|action| action.supersedes_execution_id)
            .collect();
        let revision = change.frozen_definition.as_ref().map(|d| d.revision);
        let mut records: Vec<_> = receipts
            .into_iter()
            .map(|receipt| HumanDecisionRecord {
                effective: receipt
                    .change
                    .frozen_definition
                    .as_ref()
                    .map(|d| d.revision)
                    == revision
                    && !replaced.contains(&ActionExecutionId::from(
                        receipt.decision.execution_id.clone(),
                    )),
                resolution: receipt.clone(),
            })
            .collect();
        records.sort_by_key(|record| {
            (
                record.resolution.change.revision,
                record.resolution.command_id.clone(),
            )
        });
        records
    }
}
