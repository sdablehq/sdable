use crate::{
    ProjectId,
    error::ErrorScope,
    project_storage::{ActivationManifest, ProjectStorageError},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const SCOPE: ErrorScope = ErrorScope::named("projectPreparation");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CompatibilityClass {
    Current,
    Upgradeable,
    Future,
    Unknown,
    Corrupt,
    Pending,
    Missing,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoreFinding {
    pub store: String,
    pub class: CompatibilityClass,
    pub source_version: Option<String>,
    pub target_version: String,
    pub detail: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub diagnostics: Option<Value>,
    #[serde(skip)]
    pub(crate) cause: Option<ProjectStorageError>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectCompatibilityReport {
    pub project_id: ProjectId,
    pub class: CompatibilityClass,
    pub activation: Option<ActivationManifest>,
    pub stores: Vec<StoreFinding>,
}

pub(super) fn finding(
    name: &str,
    class: CompatibilityClass,
    source: Option<String>,
    target: impl ToString,
    detail: impl ToString,
) -> StoreFinding {
    StoreFinding {
        store: name.into(),
        class,
        source_version: source,
        target_version: target.to_string(),
        detail: detail.to_string(),
        diagnostics: None,
        cause: None,
    }
}

pub(super) fn finding_error(
    name: &str,
    class: CompatibilityClass,
    source: Option<String>,
    target: impl ToString,
    cause: impl Into<ProjectStorageError>,
) -> StoreFinding {
    let cause = cause.into();
    let mut failure = SCOPE.source(cause.clone());
    if let ProjectStorageError::MaintenancePending { request_id, phase } = &cause {
        failure.context = json!({ "requestId": request_id, "phase": phase });
    }
    StoreFinding {
        store: name.into(),
        class,
        source_version: source,
        target_version: target.to_string(),
        detail: cause.to_string(),
        diagnostics: Some(json!({
            "code": failure.code,
            "data": failure.diagnostic_data(),
            "message": failure.technical_detail,
        })),
        cause: Some(cause),
    }
}
