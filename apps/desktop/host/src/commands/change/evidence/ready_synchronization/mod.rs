use super::*;
use sdable_core::action::ready_request::ReadyRequest;
use sdable_core::error::ErrorInput;
use std::{path::Path, sync::Arc};

pub(super) fn synchronize(
    app: &tauri::AppHandle,
    request: &ReadyRequest,
    project: &ProjectId,
    workspace: &crate::git::VerifiedWorkspace,
    target: &str,
) -> Result<serde_json::Value, ErrorInput> {
    let state = app.state::<RegistryState>();
    let session = request
        .requester_session_id
        .clone()
        .ok_or("Ready has no requester Session")?;
    request
        .requester_turn_id
        .as_ref()
        .ok_or("Ready has no requester Turn")?;
    let record = state
        .sessions
        .read_session(&session)?
        .session(&session)
        .ok_or("Ready requester Session is unavailable")?;
    let change = record
        .change_id()
        .cloned()
        .ok_or("Ready requires a Change")?;
    let runtime = load_bound_running_runtime(&state, project, &change)?;
    let attempt = runtime
        .attempt
        .as_ref()
        .ok_or("Ready Attempt is unavailable")?;
    let basis = match state.git.execute_sync(|native| {
        match native.synchronization_basis(workspace, target) {
            Ok(basis) => Ok(Ok(basis)),
            Err(error) => Ok(Err(observation_failure_outcome(error, &workspace.path)?)),
        }
    })? {
        Ok(basis) => basis,
        Err(result) => return Ok(result),
    };
    let cancellation = agents::current_tool_request();
    let request_check = RequestCheck {
        gate: state.change.authority.reader(project)?,
        path: state.change.authority.path(project)?,
        request: request.clone(),
        project: project.clone(),
        change: change.clone(),
        sessions: state.sessions.clone(),
        registry: state.execution_registry.clone(),
        workspace: basis.workspace.clone(),
        cancellation: cancellation.clone(),
        expected_revision: runtime.change.revision,
        expected_attempt: runtime.attempt.as_ref().map(|attempt| attempt.id.clone()),
        expected_definition_revision: runtime
            .change
            .frozen_definition
            .as_ref()
            .map(|definition| definition.revision),
        expected_definition_fingerprint: runtime
            .change
            .frozen_definition
            .as_ref()
            .map(|definition| definition.semantic_fingerprint.clone()),
    };
    let workspace_path = basis.workspace.clone();
    let verify_business = || -> Result<(), ErrorInput> {
        request_check.check()?;
        let root = state
            .project_preview_runtime(project)
            .map_err(ErrorInput::message)?;
        require_owned_resources_settled(
            crate::resource_owner::observations_for_attempt(&root, project, &attempt.id)?,
            &workspace_path,
        )
    };
    verify_business()?;
    let cancellation_for_git = cancellation.clone();
    let git_check = Arc::new(move || {
        if let Some(cancellation) = &cancellation_for_git {
            cancellation.check()?;
        }
        Ok(())
    }) as Arc<dyn Fn() -> Result<(), ErrorInput> + Send + Sync>;
    let result = state.git.execute_sync(|native| {
        let git = native
            .with_business_scope(project.clone(), Some(change.clone()))
            .with_operation("readySynchronization")
            .with_executor(crate::control_plane::process::command_executor_for_request(
                cancellation.map(|token| token.into_control()),
                git_check.clone(),
            ))
            .with_request_check(git_check.clone());
        request_check.synchronize_workspace(&git, &basis)
    })?;
    verify_business()?;
    Ok(result)
}

struct RequestCheck {
    gate: crate::control_plane::project_handle::ProjectHandle<()>,
    path: std::path::PathBuf,
    request: ReadyRequest,
    project: ProjectId,
    change: sdable_core::authority::ChangeId,
    sessions: Arc<agent_runtime::SessionController>,
    registry: Arc<Mutex<ExecutionRegistry>>,
    workspace: std::path::PathBuf,
    cancellation: Option<agents::ToolRequestCancellation>,
    expected_revision: u64,
    expected_attempt: Option<sdable_core::authority::AttemptId>,
    expected_definition_revision: Option<u64>,
    expected_definition_fingerprint: Option<String>,
}
impl RequestCheck {
    fn check(&self) -> Result<(), ErrorInput> {
        if let Some(cancellation) = &self.cancellation {
            cancellation.check()?;
        }
        let request = &self.request;
        if !request.has_request_identity() {
            return Err(agents::tool_rejection(
                "Ready preparation request identity changed",
            ));
        }
        self.gate.check_available()?;
        let change = sdable_core::authority_storage::read_owned(
            &self.path,
            &self.project,
            sdable_core::authority_storage::READ_DEADLINE,
            |repository| {
                repository.with_read_snapshot(|repository| {
                    let change = repository.change(&self.project, &self.change)?;
                    let session = request
                        .requester_session_id
                        .as_ref()
                        .ok_or("Ready has no requester Session")?;
                    let round = repository.current_work_round(&self.project, &self.change)?;
                    let actions = repository.actions_for_session(&self.project, session)?;
                    if round.is_none_or(|round| {
                        round.round_id.as_str() != request.round_id.as_deref().unwrap_or("")
                            || &round.worker_session_id != session
                            || round.submission_id.is_some()
                    }) || actions
                        .execution(&request.execution_id)
                        .is_none_or(|execution| {
                            execution.change_id.as_ref() != Some(&self.change)
                                || execution.attempt_id != change.attempt_id
                        })
                    {
                        return Err(agents::tool_rejection(
                            "The original worker can no longer prepare Ready",
                        ));
                    }
                    Ok(change)
                })
            },
        )?;
        let definition = change.frozen_definition.as_ref();
        if change.revision != self.expected_revision
            || change.attempt_id.as_ref() != self.expected_attempt.as_ref()
            || definition.map(|definition| definition.revision) != self.expected_definition_revision
            || definition.map(|definition| definition.semantic_fingerprint.clone())
                != self.expected_definition_fingerprint
        {
            return Err(agents::tool_rejection(
                "The Change revision, Attempt or Definition changed while Git work ran",
            ));
        }
        self.check_workspace_users()
    }

    fn check_workspace_users(&self) -> Result<(), ErrorInput> {
        let request = &self.request;
        let registry = self
            .registry
            .lock()
            .map_err(|_| "Execution registry is unavailable")?;
        if registry.blocks_project_starts(&self.project)
            || registry.is_change_stopping(&self.project, &self.change)
            || registry.has_change_starts(&self.project, &self.change)
        {
            return Err(agents::tool_rejection(
                "Workspace execution is starting or stopping",
            ));
        }
        self.sessions.require_no_other_workspace_turn(
            request
                .requester_session_id
                .as_ref()
                .ok_or("Ready has no requester Session")?,
            request
                .requester_turn_id
                .as_ref()
                .ok_or("Ready has no requester Turn")?,
            &self.workspace,
        )
    }

    fn synchronize_workspace(
        &self,
        git: &crate::git::GitSession,
        basis: &crate::git::SynchronizationBasis,
    ) -> Result<serde_json::Value, ErrorInput> {
        git.with_workspace_write(
            &basis.workspace,
            crate::git::ReceiptOwner {
                project_id: self.project.clone(),
                command_id: self.request.request_id.clone(),
            },
            |scoped| {
                self.check_workspace_users()?;
                synchronization_result(scoped.synchronize_workspace(basis))
            },
        )
    }
}

fn synchronization_result(
    result: Result<crate::git::ManagedWorktreeSynchronization, crate::git::GitMaterialError>,
) -> Result<serde_json::Value, ErrorInput> {
    use crate::git::ManagedWorktreeSynchronization::*;
    match result {
        Ok(Current | Synchronized) => Ok(
            serde_json::json!({"status":"continue", "reason":"destinationAdvanced",
            "instruction":"Read current material and rerun affected validation before requesting Ready again."}),
        ),
        Ok(Precondition(precondition)) => Ok(precondition_outcome(precondition)),
        Err(error) => refusal_or_fault(error),
    }
}

pub(super) fn observation_failure_outcome(
    error: crate::git::GitMaterialError,
    workspace: &Path,
) -> Result<serde_json::Value, ErrorInput> {
    if let Some(precondition) = crate::git::GitPreconditionResult::from_failure(&error, workspace) {
        return Ok(precondition_outcome(precondition));
    }
    refusal_or_fault(error)
}

fn material_changed_outcome(detail: &str) -> serde_json::Value {
    let (reason, instruction) = ready_mapping(crate::git::GitPreconditionKind::BasisChanged)
        .expect("Ready maps a changed Git basis");
    serde_json::json!({"status":"continue","reason":reason,"detail":detail,"instruction":instruction})
}

pub(in crate::commands) fn material_change_or_fault(
    error: ErrorInput,
) -> Result<serde_json::Value, ErrorInput> {
    match crate::git::GitMaterialError::material_change(&error) {
        Some(detail) => Ok(material_changed_outcome(detail)),
        None => Err(error),
    }
}

fn refusal_or_fault(error: crate::git::GitMaterialError) -> Result<serde_json::Value, ErrorInput> {
    let is_request_violation = error.is_request_violation();
    let error = ErrorInput::source(error);
    if is_request_violation && !error.has_handling_failure() {
        return Err(agents::tool_rejection_source(error));
    }
    Err(error)
}

pub(super) fn precondition_outcome(
    precondition: crate::git::GitPreconditionResult,
) -> serde_json::Value {
    let data = &precondition.data;
    let (reason, instruction) = ready_mapping(data.kind).unwrap_or((
        "preconditionUnconfirmed",
        "Git reported a precondition this Ready path does not recognize. Inspect the reported kind and facts, resolve the condition, then request Ready again.",
    ));
    serde_json::json!({
        "status": "continue",
        "reason": reason,
        "kind": data.kind,
        "workspace": data.workspace,
        "trackedChanges": data.tracked_changes,
        "untracked": data.untracked,
        "conflicts": data.conflicts,
        "trackedCount": data.tracked_count,
        "untrackedCount": data.untracked_count,
        "conflictCount": data.conflict_count,
        "gitOperation": data.operation,
        "detail": data.detail,
        "observedAtMs": data.observed_at_ms,
        "observationBasis": data.observation_basis,
        "instruction": instruction,
    })
}

fn ready_mapping(kind: crate::git::GitPreconditionKind) -> Option<(&'static str, &'static str)> {
    use crate::git::GitPreconditionKind::*;
    Some(match kind {
        WorkspaceDirty => (
            "workspaceDirty",
            "Review the actual paths, then commit or stage the workspace material and re-verify and retry Ready. Sdable did not commit, stage, clean or reset the workspace.",
        ),
        WorkspaceConflict => (
            "workspaceConflict",
            "Inspect and resolve the same operation with native Git, then rerun affected validation and request Ready again.",
        ),
        WorkspaceOperationInProgress => (
            "workspaceOperationInProgress",
            "Inspect the existing operation and explicitly continue it with native Git before validation and Ready.",
        ),
        BasisChanged => (
            "basisChanged",
            "Read the current material and rerun affected validation before requesting Ready again.",
        ),
        CapabilityUnsupported => (
            "capabilityUnsupported",
            "Disable or remove the unsupported Git extension, or use a supported Git operation, before requesting Ready again.",
        ),
        ResourceCollision => (
            "resourceCollision",
            "Inspect the reported Git lock or managed worktree collision. Do not delete locks or worktrees unless that recovery is explicitly authorized, then retry Ready.",
        ),
    })
}

fn require_owned_resources_settled(
    observed: crate::resource_owner::ResourceObservations,
    workspace: &Path,
) -> Result<(), ErrorInput> {
    if !observed.failures.is_empty() {
        return Err(ErrorInput::combined(
            "Workspace Service ownership cannot be established before synchronization",
            observed.failures,
        ));
    }
    for resource in observed.resources {
        if resource.phase == crate::resource_owner::ResourcePhase::Stopped
            && resource.process.is_none()
        {
            continue;
        }
        if resource
            .scope
            .workspace
            .canonicalize()
            .map_err(ErrorInput::source)?
            == workspace
        {
            return Err(agents::tool_rejection(format!(
                "Service {} in Attempt {} still owns this Workspace; inspect its existing Preview status and stop only if authorized before retrying Ready",
                resource.scope.service_id, resource.scope.attempt_id
            )));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod queue_tests;
