use super::*;
use crate::action::{ActionExecution, ActionStoreError};
mod query;
pub use query::HumanDecisionRecord;

pub(crate) fn validate_action_decision_update(
    current: Option<&ActionExecution>,
    next: &ActionExecution,
) -> Result<(), ActionStoreError> {
    let projection = |action: &ActionExecution| {
        action
            .result_summary
            .as_ref()
            .and_then(|v| v.get("humanDecision"))
            .cloned()
    };
    let original = current.and_then(projection);
    if original != projection(next)
        || (original.is_some()
            && current.is_some_and(|prior| {
                prior.project_id != next.project_id || prior.change_id != next.change_id
            }))
    {
        return Err(ActionStoreError::InvalidExecution(
            "Human decision is immutable; submit through the decision owner".into(),
        ));
    }
    Ok(())
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HumanDecision {
    pub execution_id: String,
    pub execution_revision: u64,
    pub resolution: String,
    pub original_reason: Option<String>,
    pub original_blockers: Vec<crate::change_history::HistoricalHumanBlocker>,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AttentionResolution {
    pub command_id: CommandId,
    pub change: ChangeRecord,
    pub decision: HumanDecision,
}
impl AuthorityStore {
    pub fn commit_rework(
        &mut self,
        project: &ProjectId,
        id: &ChangeId,
        command: CommandId,
        revision: Revision,
    ) -> Result<ChangeRecord, AuthorityError> {
        self.transition(
            project,
            id,
            command,
            revision,
            Stage::Running,
            TransitionOwner::W1,
        )
    }
}
#[cfg(test)]
mod tests;
