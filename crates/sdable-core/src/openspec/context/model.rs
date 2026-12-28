use crate::error::ErrorInput;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ContextDiagnostic {
    pub code: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<PathBuf>,
}

impl ContextDiagnostic {
    pub fn definition_rejection_data(&self) -> Option<serde_json::Value> {
        if self.code != "contextMapInvalid" {
            return None;
        }
        let path = self
            .path
            .as_deref()
            .unwrap_or_else(|| std::path::Path::new("openspec/specs"));
        Some(serde_json::json!({
            "reason": self.code,
            "issues": [{"path":path.to_string_lossy().replace(std::path::MAIN_SEPARATOR, "/"),"message":self.message}],
        }))
    }
}

impl std::fmt::Display for ContextDiagnostic {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if let Some(path) = &self.path {
            write!(
                formatter,
                "{}: {} ({})",
                self.code,
                self.message,
                path.display()
            )
        } else {
            write!(formatter, "{}: {}", self.code, self.message)
        }
    }
}

impl std::error::Error for ContextDiagnostic {}

impl From<ContextDiagnostic> for ErrorInput {
    fn from(error: ContextDiagnostic) -> Self {
        ErrorInput::source(error)
    }
}
