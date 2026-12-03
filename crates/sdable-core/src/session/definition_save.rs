use super::*;
use crate::action::ActionExecutionId;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DefinitionSaveCommand {
    pub command_id: String,
    pub event_id: String,
    pub session_id: SessionId,
    pub proposal: DefinitionProposal,
    pub basis: DefinitionConfirmationBasis,
    pub action_execution_id: ActionExecutionId,
    pub change_id: Option<ChangeId>,
    pub last_error: Option<serde_json::Value>,
}
