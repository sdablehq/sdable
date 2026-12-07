use crate::{ProjectId, project_storage::ProjectStorageError};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

mod accepted;
mod admission;
mod ancestors;
mod baseline;
mod checks;
mod construction_context;
mod drafts;
mod materials;
mod members;
pub(crate) mod readiness;
mod repository;
mod start;
mod views;

pub(crate) use accepted::{membership_for_plan_in, unlink_cancelled_member};
pub use accepted::{
    Initiative, InitiativeAbandonment, InitiativeAbandonmentResult, InitiativeCleanupItem,
    InitiativeConfirmation, InitiativeConfirmationMember, InitiativeEditBasis, InitiativeMember,
    InitiativeMemberMapping, InitiativeMembershipLink, InitiativeSource, InitiativeUpdate,
    InitiativeVersion, InitiativeVersionSummary, can_cleanup_member,
};
pub use admission::{
    InitiativeMemberAdmission, InitiativeMemberBasis, InitiativeMemberRegistration,
    admit_plan_member, member_bases, member_basis,
};
pub use ancestors::InitiativePlanAncestors;
pub use baseline::{
    BaselineGraph, BaselineSnapshot, BaselineSpec, InitiativeBaselineConflict,
    InitiativeBaselineContext, InitiativeBaselineMember, InitiativeBaselineSpec,
    InitiativePlanBaseline, baseline_fingerprint, merge_snapshots,
};
pub use checks::{
    CANVAS_CHECK_PREFIX, InitiativeCheckMemberResult, InitiativeCheckProgress,
    InitiativeCheckRecord, InitiativeCheckResult,
};
pub use construction_context::InitiativeConstructionContext;
pub use drafts::{
    InitiativePlanCreate, InitiativePlanDraft, InitiativePlanDraftSummary, InitiativePlanUpdate,
    InitiativePlanVersion, InitiativePlanVersionSummary,
};
pub use materials::InitiativeMemberMaterial;
pub use members::{
    InitiativeMemberInput, InitiativeMemberRef, InitiativeMemberRequest, InitiativePlanMember,
};
pub use repository::InitiativePlanRepository;
pub use start::InitiativeStartBasis;
pub(crate) use start::{ReadyInitiative, active_start_basis};
pub use views::{
    InitiativeChangeMaterial, InitiativeMaterial, InitiativePlanMemberMaterial,
    InitiativePlanProposalMaterial, InitiativePlanSessionMaterials, InitiativePlanVersionMaterial,
};

pub(crate) const INITIATIVE_ID_PREFIX: &str = "initiative:";

fn fail(value: impl Into<crate::error::ErrorInput>) -> ProjectStorageError {
    ProjectStorageError::invalid_input(value)
}

fn reject(message: &str, reason: &str, path: &str) -> crate::error::ErrorInput {
    crate::error::ErrorInput::source(crate::error::OperationRejection {
        message: message.to_owned(),
        data: Some(serde_json::json!({
            "reason": reason,
            "issues": [{"path": path, "message": message}],
        })),
        source: None,
    })
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum InitiativePlanTarget {
    Create,
    Revise { initiative_id: String },
}

impl InitiativePlanTarget {
    pub(crate) fn validate(&self) -> Result<(), ProjectStorageError> {
        match self {
            Self::Create => Ok(()),
            Self::Revise { initiative_id } if initiative_id.trim().is_empty() => Err(fail(reject(
                "A revision draft requires the initiative it revises",
                "initiative-target-missing",
                "target.initiativeId",
            ))),
            Self::Revise { .. } => Ok(()),
        }
    }
}

fn validate_title(title: &str) -> Result<&str, ProjectStorageError> {
    let title = title.trim();
    if title.is_empty() {
        return Err(fail(reject(
            "An initiative draft requires a nonempty goal title",
            "initiative-invalid-input",
            "title",
        )));
    }
    Ok(title)
}

fn draft_exists(db: &Connection, initiative: &str) -> Result<bool, ProjectStorageError> {
    db.query_row(
        "SELECT EXISTS(SELECT 1 FROM initiative_plan_drafts WHERE initiative_id=?1)",
        [initiative],
        |row| row.get(0),
    )
    .map_err(fail)
}

pub(crate) fn version_members(
    db: &Connection,
    version_id: &str,
) -> Result<Vec<InitiativePlanMember>, ProjectStorageError> {
    db.prepare(
        "SELECT member_key,member_kind,plan_id,plan_version_id,change_id,change_revision,
                definition_fingerprint,frozen_revision,frozen_fingerprint,
                definition_edit_revision,depends_json
         FROM initiative_plan_members WHERE version_id=?1 ORDER BY member_key",
    )
    .map_err(fail)?
    .query_map([version_id], members::member_from_row)
    .map_err(fail)?
    .collect::<rusqlite::Result<Vec<_>>>()
    .map_err(fail)
}

#[cfg(test)]
mod tests;
