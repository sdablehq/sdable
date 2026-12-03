use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckFailure {
    pub code: u32,
    pub data: Value,
    pub message: String,
}
impl From<&crate::error::ScopedError> for CheckFailure {
    fn from(error: &crate::error::ScopedError) -> Self {
        Self {
            code: error.code.get(),
            data: error.diagnostic_data(),
            message: error.technical_detail.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum CheckDetail {
    Comparison {
        label: String,
        expected: String,
        actual: String,
    },
    Paths {
        label: String,
        paths: Vec<String>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckReason {
    pub code: String,
    pub message: String,
    pub details: Vec<CheckDetail>,
}
impl CheckReason {
    pub fn new(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
            details: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "camelCase")]
pub enum CheckState {
    NotRun {
        reason: CheckReason,
        dependencies: Vec<String>,
    },
    Running,
    Settled {
        conclusion: CheckConclusion,
    },
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum CheckConclusion {
    Passed,
    Blocked { reason: CheckReason },
    Failed { error: CheckFailure },
    NotApplicable { reason: CheckReason },
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckItem {
    pub id: String,
    pub title: String,
    pub state: CheckState,
}
