pub(crate) use sdable_core::git_material::{
    GitObservation, ManagedWorktreeObservation, UNBORN_HEAD,
};
use sdable_core::{command_execution::CommandExecutor, error::ErrorInput};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::Arc,
    time::{Duration, Instant},
};

mod accept_commit_effect;
mod acceptance;
mod allocation;
mod checkout_outputs;
mod cleanup_progress;
pub(crate) mod cleanup_worker;
mod committed_files;
mod coordination;
mod display;
mod entry;
mod error;
mod exact_material;
mod execution;
mod facade;
mod handoff;
mod history;
mod identity;
mod initialization;
mod integration;
#[cfg(test)]
mod isolated;
pub(crate) mod lfs;
mod material;
mod native_commit;
#[cfg(test)]
mod native_tests;
mod object_read;
mod observation;
mod operation;
mod paths;
mod precondition;
mod receipt_recovery;
mod runtime;
mod synchronization;
mod temporary_cleanup;
mod types;
mod workspace_recovery;
mod worktree;

pub(crate) use accept_commit_effect::AcceptCommitEffect;
pub(crate) use acceptance::AcceptMergeResult;
pub(crate) use cleanup_progress::{CleanupProgress, CleanupSnapshot, CleanupStage};
pub(crate) use coordination::{ReceiptOwner, WorkspaceWriteUse};
pub(crate) use display::DisplaySource;
pub(crate) use error::GitMaterialError;
pub(crate) use exact_material::MaterialRead;
pub(crate) use handoff::{GitHandoffBasis, HandoffFacts};
pub(crate) use history::History;
pub(crate) use operation::{GitWorktreeOperation, WorkspaceUse};
use paths::*;
use worktree_git::plumbing;

fn commit_parent(id: &str) -> Option<&str> {
    (id != UNBORN_HEAD).then_some(id)
}
pub(crate) use paths::{definition_workspace_id, valid_oid, workspace_branch, workspace_path};
pub(crate) use precondition::{GitPreconditionKind, GitPreconditionResult};
pub(crate) use receipt_recovery::workspace_recovery_owner;
pub(crate) use synchronization::{ManagedWorktreeSynchronization, SynchronizationBasis};
pub(crate) use types::{GitWorkspaceResources, ManagedWorktree, VerifiedWorkspace};
pub(crate) use workspace_recovery::{
    WorkspaceAvailability, WorkspaceRecoveryBasis, WorkspaceRecoverySource,
};

type CheckRequest = Arc<dyn Fn() -> Result<(), ErrorInput> + Send + Sync>;

pub(crate) struct Git {
    repositories: coordination::Repositories,
    executor: Arc<dyn CommandExecutor>,
    provider_resources: Arc<identity::ProviderResources>,
    display: display::DisplaySnapshots,
    runtime: runtime::GitRuntime,
}

impl Git {
    pub(crate) fn application(
        executor: Arc<dyn CommandExecutor>,
        resource_root: PathBuf,
    ) -> Arc<Self> {
        Self::with_runtime(executor, runtime::GitRuntime::application(resource_root))
    }

    #[cfg(test)]
    pub(crate) fn new(executor: Arc<dyn CommandExecutor>) -> Arc<Self> {
        Self::with_runtime(executor, runtime::GitRuntime::test_host_toolchain())
    }

    fn with_runtime(executor: Arc<dyn CommandExecutor>, runtime: runtime::GitRuntime) -> Arc<Self> {
        Arc::new(Self {
            repositories: coordination::Repositories::default(),
            provider_resources: Arc::default(),
            display: display::DisplaySnapshots::default(),
            executor,
            runtime,
        })
    }

    #[cfg(not(test))]
    pub(in crate::git) fn session(self: &Arc<Self>) -> GitSession {
        self.sync_session()
    }

    #[cfg(test)]
    pub(crate) fn session(self: &Arc<Self>) -> GitSession {
        self.sync_session()
    }

    fn sync_session(self: &Arc<Self>) -> GitSession {
        GitSession {
            git: self.clone(),
            executor: self.executor.clone(),
            check: Arc::new(|| Ok(())),
            budget: Duration::from_secs(120),
            receipt_owner: None,
            write_context: coordination::WriteContext::default(),
            workspace_write: None,
            cleanup_progress: None,
            cleanup_notify: None,
            cleanup_started: None,
        }
    }

    pub(crate) fn maintenance_session(self: &Arc<Self>) -> GitSession {
        let mut session = self.session();
        session.executor = crate::control_plane::process::command_executor_for_cleanup();
        session
    }
}

#[derive(Clone)]
pub(crate) struct GitSession {
    git: Arc<Git>,
    executor: Arc<dyn CommandExecutor>,
    check: CheckRequest,
    budget: Duration,
    receipt_owner: Option<ReceiptOwner>,
    write_context: coordination::WriteContext,
    workspace_write: Option<Arc<WorkspaceWriteUse>>,
    cleanup_progress: Option<Arc<std::sync::Mutex<Option<Arc<CleanupProgress>>>>>,
    cleanup_notify: Option<Arc<tokio::sync::Notify>>,
    cleanup_started: Option<Instant>,
}

impl GitSession {
    pub(crate) fn with_receipt_owner(&self, owner: ReceiptOwner) -> Self {
        Self {
            receipt_owner: Some(owner),
            ..self.clone()
        }
    }

    #[cfg(test)]
    pub(crate) fn attach_workspace_write(&self, usage: Arc<WorkspaceWriteUse>) -> Self {
        Self {
            receipt_owner: Some(usage.owner.clone()),
            workspace_write: Some(usage),
            ..self.clone()
        }
    }

    pub(crate) fn with_business_scope(
        &self,
        project: sdable_core::ProjectId,
        change: Option<sdable_core::authority::ChangeId>,
    ) -> Self {
        let mut next = self.clone();
        next.write_context.project_id = Some(project);
        next.write_context.change_id = change;
        next
    }

    pub(crate) fn with_operation(&self, operation: &str) -> Self {
        let mut next = self.clone();
        next.write_context.operation = Some(operation.into());
        next
    }

    pub(crate) fn with_step(&self, step: &str) -> Self {
        let mut next = self.clone();
        next.write_context.step = Some(step.into());
        next
    }

    pub(crate) fn with_workspace_write<T>(
        &self,
        workspace: &Path,
        owner: ReceiptOwner,
        work: impl FnOnce(&Operation) -> Result<T, ErrorInput>,
    ) -> Result<T, ErrorInput> {
        let workspace = workspace.canonicalize().map_err(ErrorInput::source)?;
        let mut scope = self.with_receipt_owner(owner.clone());
        if scope.write_context.operation.is_none() {
            scope.write_context.operation = Some("workspaceWrite".into());
        }
        scope
            .with_write(&workspace, |operation| {
                let common = operation.git_common_directory(&workspace)?;
                let usage = self.git.begin_workspace_write(&common, &workspace, owner)?;
                let mut scoped = self.read();
                scoped.workspace_write = Some(usage);
                scoped.permit = operation.permit.clone();
                scoped.deadline = operation.deadline;
                Ok(work(&scoped))
            })
            .map_err(ErrorInput::source)?
    }

    pub(crate) fn with_workspace_cleanup<T>(
        &self,
        repository: &Path,
        work: impl FnOnce(&Operation) -> Result<T, ErrorInput>,
    ) -> Result<T, ErrorInput> {
        self.with_operation("remove_workspace_with_basis")
            .cleanup(repository, |operation| Ok(work(operation)))
            .map_err(ErrorInput::source)?
    }

    pub(crate) fn with_executor(&self, executor: Arc<dyn CommandExecutor>) -> Self {
        Self {
            executor,
            ..self.clone()
        }
    }

    pub(crate) fn with_operation_budget(&self, limit: Duration) -> Self {
        Self {
            budget: self.budget.min(limit),
            ..self.clone()
        }
    }

    pub(crate) fn with_request_check(&self, check: CheckRequest) -> Self {
        Self {
            check,
            ..self.clone()
        }
    }

    pub(crate) fn with_cleanup_progress(
        &self,
        slot: Arc<std::sync::Mutex<Option<Arc<CleanupProgress>>>>,
        notify: Option<Arc<tokio::sync::Notify>>,
    ) -> Self {
        Self {
            cleanup_progress: Some(slot),
            cleanup_notify: notify,
            ..self.clone()
        }
    }

    pub(crate) fn with_cleanup_started(&self, started: Instant) -> Self {
        Self {
            cleanup_started: Some(started),
            ..self.clone()
        }
    }

    pub(crate) fn cleanup_deadline(&self) -> Instant {
        let deadline = self.cleanup_started.unwrap_or_else(Instant::now) + Duration::from_secs(600);
        self.executor
            .deadline()
            .map_or(deadline, |caller| caller.min(deadline))
    }

    pub(crate) fn check_cleanup_wait(&self) -> Result<(), ErrorInput> {
        (self.check)()?;
        if Instant::now() >= self.cleanup_deadline() {
            let cleanup_deadline =
                self.cleanup_started.unwrap_or_else(Instant::now) + Duration::from_secs(600);
            let reason = if self
                .executor
                .deadline()
                .is_some_and(|caller| caller < cleanup_deadline)
            {
                "callerDeadline"
            } else {
                "cleanupDeadline"
            };
            let mut error = sdable_core::error::ErrorScope::named("gitOperationTimedOut")
                .message("等待工作区使用者收束时清理总期限已到");
            error.context["cleanupReason"] = serde_json::json!(reason);
            error.context["cleanupStage"] = serde_json::json!("qualification");
            return Err(error.into());
        }
        Ok(())
    }

    pub(crate) fn prepare_cleanup_progress(&self) -> Result<(), ErrorInput> {
        let started = self
            .cleanup_started
            .ok_or_else(|| ErrorInput::message("cleanup request start is missing"))?;
        let limit = started + Duration::from_secs(600);
        let caller = self.executor.deadline();
        let progress = CleanupProgress::new(
            started,
            caller.map_or(limit, |value| value.min(limit)),
            caller.is_some_and(|value| value < limit),
            self.cleanup_notify.clone(),
        )?;
        if let Some(slot) = &self.cleanup_progress {
            *slot
                .lock()
                .map_err(|_| ErrorInput::message("cleanup progress lock failed"))? =
                Some(progress.clone());
        }
        progress.stage(CleanupStage::WaitingUsers)
    }

    fn read(&self) -> Operation {
        Operation {
            executor: self.executor.clone(),
            check: self.check.clone(),
            deadline: self.executor.deadline().map_or_else(
                || Instant::now() + self.budget,
                |d| d.min(Instant::now() + self.budget),
            ),
            command_cap: None,
            cleanup_progress: None,
            permit: None,
            workspace_write: self.workspace_write.clone(),
            provider_resources: self.git.provider_resources.clone(),
            runtime: self.git.runtime.clone(),
            git_command: Arc::new(std::sync::OnceLock::new()),
            lfs_material: Arc::default(),
        }
    }

    fn with_write<T>(
        &self,
        repository: &Path,
        work: impl FnOnce(&Operation) -> Result<T, GitMaterialError>,
    ) -> Result<T, GitMaterialError> {
        self.write_unclassified(repository, work)
            .map_err(GitMaterialError::classified)
    }

    fn write_unclassified<T>(
        &self,
        repository: &Path,
        work: impl FnOnce(&Operation) -> Result<T, GitMaterialError>,
    ) -> Result<T, GitMaterialError> {
        let mut operation = self.read();
        let common = operation.git_common_directory(repository)?;
        let permit = self.acquire_write(&common, operation.deadline)?;
        operation.permit = Some(permit);
        (self.check)().map_err(execution::owner_failure)?;
        if operation.git_common_directory(repository)? != common {
            return Err(GitMaterialError::WorkspaceIdentityMismatch(
                "repository identity changed while waiting for Git ownership".into(),
            ));
        }
        let result = work(&operation);
        self.git.display.invalidate_repository(&common);
        result
    }

    fn acquire_write(
        &self,
        common: &Path,
        deadline: Instant,
    ) -> Result<Arc<coordination::RepositoryUse>, GitMaterialError> {
        self.git.repositories.acquire(
            common.to_owned(),
            self.workspace_write
                .as_ref()
                .map(|usage| &usage.owner)
                .or(self.receipt_owner.as_ref()),
            &self.write_context,
            deadline,
            self.check.as_ref(),
        )
    }

    fn cleanup<T>(
        &self,
        repository: &Path,
        work: impl FnOnce(&Operation) -> Result<T, GitMaterialError>,
    ) -> Result<T, GitMaterialError> {
        let started = self.cleanup_started.unwrap_or_else(Instant::now);
        let mut operation = self.read();
        let cleanup_deadline = started + Duration::from_secs(600);
        let caller_deadline = self.executor.deadline();
        operation.deadline =
            caller_deadline.map_or(cleanup_deadline, |caller| caller.min(cleanup_deadline));
        let previous = if self.cleanup_started.is_some() {
            self.cleanup_progress
                .as_ref()
                .and_then(|slot| slot.lock().ok().and_then(|value| value.clone()))
        } else {
            None
        };
        let progress = match previous {
            Some(progress) => progress,
            None => CleanupProgress::new(
                started,
                operation.deadline,
                caller_deadline.is_some_and(|caller| caller < cleanup_deadline),
                self.cleanup_notify.clone(),
            )
            .map_err(execution::owner_failure)?,
        };
        if let Some(slot) = &self.cleanup_progress {
            *slot.lock().map_err(|_| {
                GitMaterialError::ReadFailed("cleanup progress lock failed".into())
            })? = Some(progress.clone());
        }
        operation.cleanup_progress = Some(progress.clone());
        operation.command_cap = Some(Duration::from_secs(120));
        progress
            .stage(CleanupStage::Qualification)
            .map_err(execution::owner_failure)?;
        let common = operation.git_common_directory(repository)?;
        progress
            .stage(CleanupStage::Queued)
            .map_err(execution::owner_failure)?;
        let permit = self
            .acquire_write(
                &common,
                operation
                    .deadline
                    .min(Instant::now() + Duration::from_secs(120)),
            )
            .map_err(|error| {
                if matches!(error.root_failure(), GitMaterialError::TimedOut(_)) {
                    use sdable_core::command_execution::CommandObserver;
                    if let Err(deadline) = progress.check() {
                        let mut primary =
                            sdable_core::error::ErrorScope::named("gitOperationTimedOut")
                                .capture(deadline);
                        if let Some(original) = ErrorInput::source(error.clone())
                            .find_source::<sdable_core::error::ScopedError>()
                        {
                            primary.context["gitWriteWait"] =
                                original.context["gitWriteWait"].clone();
                        }
                        return execution::owner_failure(primary.into());
                    }
                    let mut diagnostic =
                        sdable_core::error::ErrorScope::named("gitOperationTimedOut")
                            .message("等待仓库写入资格超过 120 秒");
                    if let Some(original) = ErrorInput::source(error.clone())
                        .find_source::<sdable_core::error::ScopedError>()
                    {
                        diagnostic.context = original.context.clone();
                    }
                    diagnostic.context["cleanupReason"] = serde_json::json!("queueTimeout");
                    diagnostic.context["cleanupStage"] = serde_json::json!("queued");
                    return error.with_cause(diagnostic);
                }
                error
            })?;
        operation.permit = Some(permit);
        progress
            .stage(CleanupStage::Qualification)
            .map_err(execution::owner_failure)?;
        (self.check)().map_err(execution::owner_failure)?;
        if operation.git_common_directory(repository)? != common {
            return Err(GitMaterialError::WorkspaceIdentityMismatch(
                "repository identity changed while waiting for Git ownership".into(),
            ));
        }
        let result = work(&operation).map_err(GitMaterialError::classified);
        self.git.display.invalidate_repository(&common);
        result
    }
}

pub(crate) struct Operation {
    executor: Arc<dyn CommandExecutor>,
    check: CheckRequest,
    deadline: Instant,
    command_cap: Option<Duration>,
    cleanup_progress: Option<Arc<CleanupProgress>>,
    permit: Option<Arc<coordination::RepositoryUse>>,
    workspace_write: Option<Arc<WorkspaceWriteUse>>,
    provider_resources: Arc<identity::ProviderResources>,
    runtime: runtime::GitRuntime,
    git_command: Arc<std::sync::OnceLock<runtime::GitCommand>>,
    lfs_material: Arc<std::sync::atomic::AtomicBool>,
}

impl Operation {
    pub(crate) fn with_executor<T>(
        &self,
        executor: Arc<dyn CommandExecutor>,
        work: impl FnOnce(&Operation) -> Result<T, ErrorInput>,
    ) -> Result<T, ErrorInput> {
        let scoped = Self {
            executor,
            check: self.check.clone(),
            deadline: self.deadline,
            command_cap: self.command_cap,
            cleanup_progress: self.cleanup_progress.clone(),
            permit: self.permit.clone(),
            workspace_write: self.workspace_write.clone(),
            provider_resources: self.provider_resources.clone(),
            runtime: self.runtime.clone(),
            git_command: self.git_command.clone(),
            lfs_material: self.lfs_material.clone(),
        };
        work(&scoped)
    }

    fn runtime(&self) -> Result<&runtime::GitCommand, GitMaterialError> {
        if let Some(command) = self.git_command.get() {
            return Ok(command);
        }
        let command = self.runtime.resolve()?;
        Ok(self.git_command.get_or_init(|| command))
    }
}

struct GitOutput {
    stdout: Vec<u8>,
}

#[cfg(test)]
#[path = "git/tests.rs"]
mod tests;
#[cfg(test)]
pub(crate) use tests::{test_git, test_session};
#[cfg(test)]
#[path = "git/cleanup_tests.rs"]
mod cleanup_tests;
#[cfg(test)]
#[path = "git/observation_tests.rs"]
mod observation_tests;

#[cfg(test)]
pub(crate) use integration::tests::{checkout_snapshot, leave_clean_pending_pick};

#[cfg(all(test, unix))]
#[path = "../../../../quality/cases/rust/desktop/git/cleanup_integration_tests.rs"]
mod cleanup_integration_tests;
