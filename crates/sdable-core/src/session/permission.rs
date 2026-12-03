use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AgentPermissionMode {
    RequestApproval,
    ApproveForMe,
    FullAccess,
}

impl Default for AgentPermissionMode {
    fn default() -> Self {
        Self::ApproveForMe
    }
}

impl AgentPermissionMode {
    pub const ALL: [Self; 3] = [Self::RequestApproval, Self::ApproveForMe, Self::FullAccess];
}

#[cfg(test)]
mod tests;
