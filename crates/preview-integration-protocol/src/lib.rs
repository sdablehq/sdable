use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub const PREVIEW_INTEGRATION_PROTOCOL_VERSION: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PreviewIntegrationRequest {
    pub protocol_version: u32,
    pub project_root: PathBuf,
    pub working_directory: String,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PreviewIntegrationChange {
    pub path: String,
    pub operation: String,
    pub patch: String,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PreviewIntegrationPlan {
    pub status: String,
    pub revision: String,
    pub additions: Vec<String>,
    pub changes: Vec<PreviewIntegrationChange>,
    pub reason: Option<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PreviewIntegrationMutation {
    pub path: String,
    pub before: Option<String>,
    pub after: String,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PreviewIntegrationResponse {
    pub protocol_version: u32,
    pub plan: PreviewIntegrationPlan,
    pub mutations: Vec<PreviewIntegrationMutation>,
}

#[cfg(test)]
mod tests;
