use super::*;
use crate::git_material::{OwnedWorkspaceCleanup, WorkspaceCleanupBasis};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ChangeWorkspaceCleanup {
    Owned(OwnedWorkspaceCleanup),
    Exact(WorkspaceCleanupBasis),
}

impl From<WorkspaceCleanupBasis> for ChangeWorkspaceCleanup {
    fn from(basis: WorkspaceCleanupBasis) -> Self {
        Self::Exact(basis)
    }
}

impl ChangeWorkspaceCleanup {
    pub fn workspace_id(&self) -> &str {
        match self {
            Self::Owned(basis) => &basis.workspace_id,
            Self::Exact(basis) => &basis.workspace_id,
        }
    }

    pub(crate) fn validate(&self) -> Result<(), String> {
        match self {
            Self::Exact(basis) => basis.validate(),
            Self::Owned(basis) => {
                if basis.workspace_id.is_empty()
                    || !basis.common_directory.is_absolute()
                    || (basis.workspace.is_some() && basis.registration.is_none())
                    || (basis.branch_head.is_some() && basis.registration.is_none())
                {
                    return Err("Invalid original workspace resource identity".into());
                }
                Ok(())
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CleanupKind {
    Delete,
    Remove,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CleanupRequestIdentity {
    pub project_id: ProjectId,
    pub change_id: ChangeId,
    pub expected_revision: Revision,
    pub request_key: String,
    pub kind: CleanupKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum OrdinaryMutationOperation {
    Update,
    Definition,
    Stage,
    Execution,
    Review,
    WorkspaceRecovery,
    StartAcceptFinalization,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RecoveryOperation {
    SettleChangeEffect,
    SettleAcceptStep,
    SetAcceptProgress,
    FailAcceptProgress,
    ResumeAcceptFinalization,
    CompleteAcceptFinalization,
    RecoverAcceptFinalization,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CleanupOwnerOperation {
    Begin,
    RecordWorkspace,
    DeferWorkspace,
    AcknowledgeStep,
    Fail,
    Complete,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "class", content = "operation", rename_all = "camelCase")]
pub enum CleanupConflictAttempt {
    OrdinaryMutation(OrdinaryMutationOperation),
    OriginalRecovery(RecoveryOperation),
    CleanupOwner(CleanupOwnerOperation),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CleanupStep {
    SessionsStopped,
    RuntimeBindings,
    Workspace,
    Sessions,
    Materials,
}

impl CleanupStep {
    pub const ORDER: [Self; 5] = [
        Self::SessionsStopped,
        Self::RuntimeBindings,
        Self::Workspace,
        Self::Sessions,
        Self::Materials,
    ];
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CleanupResult {
    pub project_id: ProjectId,
    pub change_id: ChangeId,
    pub revision: Revision,
    pub kind: CleanupKind,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CleanupProgress {
    pub project_id: ProjectId,
    pub change_id: ChangeId,
    pub expected_revision: Revision,
    pub kind: CleanupKind,
    pub completed: Vec<CleanupStep>,
    pub workspace_cleanup: Option<ChangeWorkspaceCleanup>,
    pub failure: Option<String>,
    pub result: Option<CleanupResult>,
}

impl CleanupProgress {
    pub fn key(&self) -> String {
        Self::request_key(
            &self.project_id,
            &self.change_id,
            self.expected_revision,
            self.kind,
        )
    }

    pub fn request_key(
        project: &ProjectId,
        change: &ChangeId,
        revision: Revision,
        kind: CleanupKind,
    ) -> String {
        stable_id(
            "cleanup",
            &serde_json::to_string(&(project, change, revision, kind))
                .expect("serializable identity"),
        )
    }

    pub fn identity(&self) -> CleanupRequestIdentity {
        CleanupRequestIdentity {
            project_id: self.project_id.clone(),
            change_id: self.change_id.clone(),
            expected_revision: self.expected_revision,
            request_key: self.key(),
            kind: self.kind,
        }
    }

    pub fn conflict(
        &self,
        attempt: CleanupConflictAttempt,
        diagnostic: impl Into<String>,
    ) -> AuthorityError {
        AuthorityError::CleanupConflict {
            request: self.identity(),
            attempt,
            diagnostic: diagnostic.into(),
        }
    }

    pub fn next_step(&self) -> Option<CleanupStep> {
        CleanupStep::ORDER.into_iter().find(|step| {
            !self.completed.contains(step)
                && (*step != CleanupStep::Workspace || self.remaining_workspace_failure().is_none())
        })
    }

    pub fn remaining_workspace_failure(
        &self,
    ) -> Option<&crate::error::diagnostic_contract::DiagnosticEnvelope> {
        match &self.workspace_cleanup {
            Some(ChangeWorkspaceCleanup::Owned(workspace)) => workspace.remaining_failure.as_ref(),
            _ => None,
        }
    }

    fn ordered_steps(&self) -> impl Iterator<Item = CleanupStep> + '_ {
        CleanupStep::ORDER.into_iter().filter(|step| {
            *step != CleanupStep::Workspace || self.remaining_workspace_failure().is_none()
        })
    }

    pub fn validate(&self) -> Result<(), AuthorityError> {
        if let Some(basis) = &self.workspace_cleanup {
            basis.validate().map_err(|error| {
                AuthorityError::Persistence(format!("Workspace cleanup basis is invalid: {error}"))
            })?;
        }
        if !self
            .completed
            .iter()
            .copied()
            .eq(self.ordered_steps().take(self.completed.len()))
            || (self.remaining_workspace_failure().is_some()
                && !self.completed.contains(&CleanupStep::RuntimeBindings))
        {
            return Err(AuthorityError::Persistence(
                "cleanup completion is not an ordered prefix".into(),
            ));
        }
        if let Some(result) = &self.result {
            if self.next_step().is_some()
                || self.failure.is_some()
                || result.project_id != self.project_id
                || result.change_id != self.change_id
                || result.kind != self.kind
                || result.revision < self.expected_revision
            {
                return Err(AuthorityError::Persistence(
                    "cleanup result does not match its completed request".into(),
                ));
            }
        }
        Ok(())
    }
}

fn request_not_found(key: &str) -> AuthorityError {
    AuthorityError::CleanupRequestNotFound(key.into())
}

impl AuthorityStore {
    pub fn cleanup_request(&self, key: &str) -> Option<CleanupProgress> {
        self.cleanup_progress.get(key).cloned()
    }

    pub fn pending_cleanup(&self, id: &ChangeId) -> Option<&CleanupProgress> {
        self.cleanup_progress
            .values()
            .find(|p| &p.change_id == id && p.result.is_none())
    }

    pub(crate) fn retained_workspace_cleanup(&self, id: &ChangeId) -> Option<&CleanupProgress> {
        self.cleanup_progress.values().find(|progress| {
            &progress.change_id == id
                && progress.result.is_some()
                && progress.remaining_workspace_failure().is_some()
        })
    }

    pub(super) fn ensure_cleanup_identity_unused(
        &self,
        id: &ChangeId,
    ) -> Result<(), AuthorityError> {
        if let Some(progress) = self
            .cleanup_progress
            .values()
            .find(|progress| &progress.change_id == id)
        {
            return Err(progress.conflict(
                CleanupConflictAttempt::CleanupOwner(CleanupOwnerOperation::Begin),
                "A retired Change identity cannot be reused; allocate a new identity",
            ));
        }
        Ok(())
    }

    pub(crate) fn ensure_not_cleaning(
        &self,
        id: &ChangeId,
        attempt: CleanupConflictAttempt,
    ) -> Result<(), AuthorityError> {
        if let Some(progress) = self.pending_cleanup(id) {
            return Err(progress.conflict(
                attempt,
                "Change cleanup is pending; retry deletion before modifying it",
            ));
        }
        Ok(())
    }

    pub(crate) fn handoff_command(cleanup: &CleanupProgress, accept: &AcceptProgress) -> CommandId {
        CommandId::from(format!("{}:accept:{}", cleanup.key(), accept.command_id))
    }

    pub fn require_cleanup_handoff(
        &self,
        accept: &AcceptProgress,
        operation: RecoveryOperation,
    ) -> Result<(), AuthorityError> {
        let Some(cleanup) = self.pending_cleanup(&accept.change_id) else {
            return Ok(());
        };
        let command = Self::handoff_command(cleanup, accept);
        if matches!(self.command_outcomes.get(&command), Some(CommandOutcome::Change(record))
            if record.id == accept.change_id && record.project_id == accept.project_id
                && record.revision == cleanup.expected_revision)
            && self.command_payloads.get(&command) == Some(&stable_id("payload", &cleanup.key()))
        {
            return Ok(());
        }
        Err(cleanup.conflict(
            CleanupConflictAttempt::OriginalRecovery(operation),
            "Existing deletion and acceptance requests require a Human decision; both records have been retained",
        ))
    }

    fn require_original_cleanup_owner(
        &self,
        cleanup: &CleanupProgress,
    ) -> Result<(), AuthorityError> {
        if cleanup.result.is_none()
            && let Some(accept) = self.accept_progress.get(&cleanup.change_id)
            && crate::change_runtime::accept_progress_requires_recovery(accept, |id| {
                Ok(self.effect_receipt(id))
            })
            .map_err(|error| {
                cleanup
                    .conflict(
                        CleanupConflictAttempt::OriginalRecovery(
                            RecoveryOperation::RecoverAcceptFinalization,
                        ),
                        "Cannot read original acceptance receipts",
                    )
                    .with_cause(error)
            })?
        {
            self.require_cleanup_handoff(accept, RecoveryOperation::RecoverAcceptFinalization)?;
        }
        Ok(())
    }

    pub fn begin_cleanup(
        &mut self,
        project: &ProjectId,
        id: &ChangeId,
        revision: Revision,
        kind: CleanupKind,
    ) -> Result<CleanupProgress, AuthorityError> {
        let key = CleanupProgress::request_key(project, id, revision, kind);
        if let Some(progress) = self.cleanup_progress.get(&key) {
            progress.validate()?;
            self.require_original_cleanup_owner(progress)?;
            return Ok(progress.clone());
        }
        if let Some(pending) = self.pending_cleanup(id) {
            if &pending.project_id == project && pending.kind == kind {
                self.require_original_cleanup_owner(pending)?;
                return Ok(pending.clone());
            }
            return Err(pending.conflict(
                CleanupConflictAttempt::CleanupOwner(CleanupOwnerOperation::Begin),
                "Change has a conflicting cleanup request",
            ));
        }
        let change = self
            .changes
            .get(id)
            .ok_or_else(|| AuthorityError::ChangeNotFound(id.clone()))?;
        if &change.project_id != project {
            return Err(AuthorityError::ProjectMismatch);
        }
        if change.stage == Stage::Done {
            return Err(AuthorityError::InvalidTransition {
                from: Stage::Done,
                to: Stage::Cancelled,
            });
        }
        let allowed = match kind {
            CleanupKind::Delete => {
                matches!(change.stage, Stage::Draft | Stage::Running | Stage::Ready)
            }
            CleanupKind::Remove => change.stage == Stage::Cancelled,
        };
        if !allowed {
            return Err(AuthorityError::InvalidTransition {
                from: change.stage,
                to: Stage::Cancelled,
            });
        }
        let progress = CleanupProgress {
            project_id: project.clone(),
            change_id: id.clone(),
            expected_revision: revision,
            kind,
            completed: Vec::new(),
            workspace_cleanup: None,
            failure: None,
            result: None,
        };
        if let Some(accept) = self.accept_progress.get(id).filter(|accept| !accept.done) {
            let command = Self::handoff_command(&progress, accept);
            self.record_command(command, &key, CommandOutcome::Change(change.clone()));
        }
        self.cleanup_progress.insert(key, progress.clone());
        Ok(progress)
    }

    pub fn record_cleanup_workspace(
        &mut self,
        key: &str,
        basis: impl Into<ChangeWorkspaceCleanup>,
    ) -> Result<CleanupProgress, AuthorityError> {
        let progress = self
            .cleanup_progress
            .get(key)
            .ok_or_else(|| request_not_found(key))?;
        let basis = basis.into();
        basis.validate().map_err(|error| {
            progress.conflict(
                CleanupConflictAttempt::CleanupOwner(CleanupOwnerOperation::RecordWorkspace),
                format!("Workspace cleanup basis is invalid: {error}"),
            )
        })?;
        if progress.next_step() != Some(CleanupStep::Workspace) || progress.result.is_some() {
            return Err(progress.conflict(
                CleanupConflictAttempt::CleanupOwner(CleanupOwnerOperation::RecordWorkspace),
                "Workspace cleanup basis belongs to another step",
            ));
        }
        let change = self
            .changes
            .get(&progress.change_id)
            .ok_or_else(|| AuthorityError::ChangeNotFound(progress.change_id.clone()))?;
        if change.project_id != progress.project_id
            || change.workspace.id.as_ref().map(|id| id.as_str()) != Some(basis.workspace_id())
        {
            return Err(progress.conflict(
                CleanupConflictAttempt::CleanupOwner(CleanupOwnerOperation::RecordWorkspace),
                "Workspace cleanup basis differs from the Change binding",
            ));
        }
        let progress = self.cleanup_progress.get_mut(key).expect("checked cleanup");
        if progress
            .workspace_cleanup
            .as_ref()
            .is_some_and(|prior| prior != &basis)
        {
            return Err(progress.conflict(
                CleanupConflictAttempt::CleanupOwner(CleanupOwnerOperation::RecordWorkspace),
                "Workspace cleanup already has a different original basis",
            ));
        }
        progress.workspace_cleanup = Some(basis);
        Ok(progress.clone())
    }

    pub fn defer_cleanup_workspace(
        &mut self,
        key: &str,
        diagnostic: crate::error::diagnostic_contract::DiagnosticEnvelope,
    ) -> Result<bool, AuthorityError> {
        let progress = self
            .cleanup_progress
            .get_mut(key)
            .ok_or_else(|| request_not_found(key))?;
        let Some(ChangeWorkspaceCleanup::Owned(workspace)) = &mut progress.workspace_cleanup else {
            return Ok(false);
        };
        if !progress.completed.contains(&CleanupStep::RuntimeBindings)
            || progress.completed.contains(&CleanupStep::Workspace)
        {
            return Err(progress.conflict(
                CleanupConflictAttempt::CleanupOwner(CleanupOwnerOperation::DeferWorkspace),
                "Workspace cleanup cannot be deferred at this step",
            ));
        }
        workspace.remaining_failure = Some(diagnostic);
        Ok(true)
    }

    pub fn acknowledge_cleanup_step(
        &mut self,
        key: &str,
        step: CleanupStep,
    ) -> Result<CleanupProgress, AuthorityError> {
        let progress = self
            .cleanup_progress
            .get_mut(key)
            .ok_or_else(|| request_not_found(key))?;
        if progress.completed.contains(&step) {
            return Ok(progress.clone());
        }
        if step == CleanupStep::Workspace && progress.remaining_workspace_failure().is_some() {
            let Some(ChangeWorkspaceCleanup::Owned(workspace)) = &mut progress.workspace_cleanup
            else {
                unreachable!("deferred workspace has original owned identity");
            };
            workspace.remaining_failure = None;
            progress.completed.insert(2, step);
        } else {
            if progress.next_step() != Some(step) {
                return Err(progress.conflict(
                    CleanupConflictAttempt::CleanupOwner(CleanupOwnerOperation::AcknowledgeStep),
                    "cleanup step is out of order",
                ));
            }
            progress.completed.push(step);
            progress.failure = None;
        }
        Ok(progress.clone())
    }

    pub fn fail_cleanup(
        &mut self,
        key: &str,
        step: CleanupStep,
        message: String,
    ) -> Result<(), AuthorityError> {
        let progress = self
            .cleanup_progress
            .get_mut(key)
            .ok_or_else(|| request_not_found(key))?;
        if progress.result.is_some() || progress.next_step() != Some(step) {
            return Err(progress.conflict(
                CleanupConflictAttempt::CleanupOwner(CleanupOwnerOperation::Fail),
                "cleanup failure belongs to an obsolete step",
            ));
        }
        progress.failure = Some(message.chars().take(2048).collect());
        Ok(())
    }

    pub fn finish_cleanup(&mut self, key: &str) -> Result<CleanupResult, AuthorityError> {
        let progress = self
            .cleanup_request(key)
            .ok_or_else(|| request_not_found(key))?;
        progress.validate()?;
        if let Some(result) = progress.result {
            return Ok(result);
        }
        if progress.next_step().is_some() {
            return Err(progress.conflict(
                CleanupConflictAttempt::CleanupOwner(CleanupOwnerOperation::Complete),
                "cleanup has unfinished steps",
            ));
        }
        self.cleanup_progress.remove(key);
        let result = match progress.kind {
            CleanupKind::Delete => self.delete_change(&progress.project_id, &progress.change_id),
            CleanupKind::Remove => self.remove_change(&progress.project_id, &progress.change_id),
        };
        let result = result.map(|record| CleanupResult {
            project_id: progress.project_id.clone(),
            change_id: progress.change_id.clone(),
            revision: record.revision,
            kind: progress.kind,
        });
        let mut progress = progress;
        if let Ok(result) = &result {
            progress.result = Some(result.clone());
            progress.failure = None;
        }
        self.cleanup_progress.insert(key.into(), progress);
        result
    }
}

#[cfg(test)]
mod tests;
