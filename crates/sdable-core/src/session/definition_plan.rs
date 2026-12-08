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
pub use project_confirmation::{ProjectPlanConfirmation, ProjectPlanConfirmationRoute};
pub use project_plans::{
    ProjectPlanEntry, ProjectPlanInitiativeRequest, ProjectPlanReceipt, ProjectPlanReplayInput,
    ProjectPlanSubmission, ProjectPlanVersion,
};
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

fn require_plan_turn_admission(
    db: &Connection,
    source_session: Option<&str>,
    source_turn: Option<&super::TurnId>,
) -> Result<(), ProjectStorageError> {
    let (Some(session), Some(turn)) = (source_session, source_turn) else {
        return Ok(());
    };
    let status: Option<String> = db
        .query_row(
            "SELECT status FROM turns WHERE id=?1 AND session_id=?2",
            (turn.as_str(), session),
            |row| row.get(0),
        )
        .optional()
        .map_err(fail)?;
    // An authenticated submission may outlive a deleted source Session.
    let Some(status) = status else {
        return Ok(());
    };
    let status: super::AgentTurnStatus = serde_json::from_str(&status).map_err(fail)?;
    if status != super::AgentTurnStatus::Running {
        return Err(fail(crate::error::ErrorInput::source(
            crate::error::OperationRejection {
                message: "The source Turn is no longer active for Plan registration".into(),
                data: Some(serde_json::json!({
                    "reason":"plan-turn-not-active",
                    "turnId":turn,
                    "turnStatus":status,
                })),
                source: None,
            },
        )));
    }
    Ok(())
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
