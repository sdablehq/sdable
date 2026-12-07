use crate::{ProjectId, project_storage::ProjectStorageError};
use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
mod material;
mod project_confirmation;
mod reader_entry;
pub use reader_entry::{
    InitiativePlanAnchorSummary, ProjectPlanAnchorSummary, ProjectPlanReaderEntry,
};
mod project_plans;
mod repository;
mod revision_plans;
pub use project_confirmation::ProjectPlanConfirmation;
pub use project_plans::{ProjectPlanEntry, ProjectPlanSubmission, ProjectPlanVersion};
pub use repository::DefinitionPlanRepository;
pub use revision_plans::{
    RevisionIntent, RevisionPlanContent, RevisionPlanSubmission, RevisionPlanVersion,
};

fn fail(value: impl Into<crate::error::ErrorInput>) -> ProjectStorageError {
    ProjectStorageError::invalid_input(value)
}

fn reject_plan(message: &str, reason: &str) -> crate::error::ErrorInput {
    crate::error::ErrorInput::source(crate::error::OperationRejection {
        message: message.into(),
        data: Some(
            serde_json::json!({"reason":reason,"issues":[{"path":"planId","message":message}]}),
        ),
        source: None,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DefinitionMaterialPhase {
    Registered,
    Active,
    Closing,
    CleanupProven,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DefinitionMaterialGeneration {
    pub owner: String,
    pub generation: String,
    pub request_id: String,
    pub phase: DefinitionMaterialPhase,
    pub basis: DefinitionMaterialBasis,
    pub cleanup_request: Option<String>,
    pub record_published: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DefinitionMaterialBasis {
    pub source: PathBuf,
    pub common: PathBuf,
    pub commit: String,
}

#[cfg(test)]
mod tests;
