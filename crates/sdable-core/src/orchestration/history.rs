use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ContinueIntent {
    pub id: String,
    pub source_session_id: String,
    pub requested_at_ms: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AutoAdvance {
    #[serde(default)]
    pub stop_reason: Option<String>,
    #[serde(default)]
    pub last_operation: Option<String>,
    #[serde(default)]
    pub last_result: Option<serde_json::Value>,
}
