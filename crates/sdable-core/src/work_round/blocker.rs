use crate::{
    authority::{AttemptId, ChangeId},
    session::TurnId,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HumanBlockerInput {
    pub title: String,
    pub explanation: String,
    pub human_action: String,
}

impl HumanBlockerInput {
    pub fn validate(&self) -> Result<(), crate::error::ErrorInput> {
        for (name, value, limit) in [
            ("title", self.title.as_str(), 120),
            ("explanation", self.explanation.as_str(), 1200),
            ("humanAction", self.human_action.as_str(), 600),
        ] {
            if value.trim().is_empty() || value.chars().count() > limit {
                return Err(crate::error::ErrorScope::named("changeAuthorityRejected")
                    .rejection(format!("{name} must contain 1 to {limit} characters")).into());
            }
        }
        Ok(())
    }
    pub fn validate_submission(items: &[Self]) -> Result<(), crate::error::ErrorInput> {
        if items.is_empty() || items.len() > 8 {
            return Err(crate::error::ErrorScope::named("changeAuthorityRejected")
                .rejection("Provide 1 to 8 Human blocker items").into());
        }
        for item in items {
            item.validate()?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PendingWorkRoundBlockers {
    pub count: usize,
    pub first_id: String,
    pub first_title: String,
    pub worker_session_id: crate::session::SessionId,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkRoundBlockerScope {
    pub change_id: ChangeId,
    pub attempt_id: AttemptId,
    pub round_id: String,
}

impl From<&super::WorkRound> for WorkRoundBlockerScope {
    fn from(round: &super::WorkRound) -> Self {
        Self {
            change_id: round.change_id.clone(),
            attempt_id: round.attempt_id.clone(),
            round_id: round.round_id.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum WorkRoundBlockerDecision {
    Handled { resolution: String },
    Ignored,
}

impl WorkRoundBlockerDecision {
    pub(crate) fn validate(&self) -> Result<(), crate::error::ErrorInput> {
        if let Self::Handled { resolution } = self
            && (resolution.trim().is_empty() || resolution.chars().count() > 4_000)
        {
            return Err(crate::error::ErrorScope::named("changeAuthorityRejected")
                .rejection("A blocker answer must contain 1 to 4000 characters")
                .into());
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkRoundBlocker {
    pub id: String,
    #[serde(flatten)]
    pub scope: WorkRoundBlockerScope,
    pub origin_turn_id: TurnId,
    pub content: HumanBlockerInput,
    pub revision: u64,
    pub decision: Option<WorkRoundBlockerDecision>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeWorkRoundBlocker {
    #[serde(flatten)]
    pub item: WorkRoundBlocker,
    pub turn_started_at_ms: Option<u64>,
    pub actionable: bool,
}
