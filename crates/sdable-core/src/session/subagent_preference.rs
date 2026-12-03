use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SubagentModelPreference {
    Cost,
    #[default]
    Balanced,
    Capability,
}

impl SubagentModelPreference {
    pub fn guidance(self) -> &'static str {
        match self {
            Self::Cost => {
                "Select the lowest-cost available model capable of completing the delegated task reliably, including likely rework cost. Explicit user model choices take priority."
            }
            Self::Balanced => {
                "Match the model to task uncertainty, scope, verifiability and rework cost. Use economical models for explicit mechanical work, capable models for normal implementation, and stronger models when difficult judgment warrants it. Explicit user model choices take priority."
            }
            Self::Capability => {
                "Prioritize reliable task completion and difficult judgment when selecting an available model. Use stronger capabilities where they improve success, without treating every simple task as complex. Explicit user model choices take priority."
            }
        }
    }
}
