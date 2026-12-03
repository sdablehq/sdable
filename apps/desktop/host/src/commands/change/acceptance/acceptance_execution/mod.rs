use super::*;
use crate::git::GitSession;
use sdable_core::command_execution::CommandExecutor;
use sdable_core::{
    acceptance::AcceptStep,
    authority::WriterLease,
    error::{ErrorInput, ErrorScope},
};
use std::{
    cell::RefCell,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    time::{Duration, Instant},
};
use tauri::Manager;
#[cfg(feature = "definition-command-test-support")]
pub(crate) mod cleanup_probe;
mod continuation;
mod deletion;
pub(super) use deletion::settle_for_deletion;
mod control;
#[cfg(test)]
pub(super) use control::tests::StopAtMerge;
mod owner;
mod process;
use continuation::release_owned_lease;
pub(super) use continuation::{
    accept_with_progress, basis_for_change_with_git, committed_observation, continuation,
    load_runtime, lock_authority, mark_step, preview_runtime, read_authority,
    review_input, settle_step, update_authority,
};
use owner::{AcceptExecutionUpdate, AcceptanceExecutionOwner};
#[cfg(feature = "definition-command-test-support")]
use process::AcceptCommandExecutor;
use process::executor;
#[cfg(test)]
use process::{preserve_observed_stop, wait_process_exit};
#[cfg(feature = "definition-command-test-support")]
pub(crate) mod diagnostic_probe;
use control::ExecutionControl;

pub(crate) const EXECUTION_BUDGET: Duration = Duration::from_secs(30 * 60);
pub(crate) const STOP_BUDGET: Duration = Duration::from_secs(10);
pub(crate) const CLOSE_OBSERVATION_BUDGET: Duration = Duration::from_secs(45);
pub(crate) use sdable_core::acceptance::AcceptExecution;
type Cleanup = Box<dyn FnOnce() -> Result<(), ErrorInput> + Send>;
#[derive(Clone)]
struct ExecutionIdentity {
    execution_id: String,
    project_id: ProjectId,
    change_id: sdable_core::authority::ChangeId,
    command_id: String,
}
impl ExecutionIdentity {
    fn key(&self) -> owner::ExecutionKey {
        (
            self.project_id.as_str().to_owned(),
            self.change_id.as_str().to_owned(),
        )
    }
    fn initial_state(&self) -> AcceptExecution {
        AcceptExecution {
            execution_id: self.execution_id.clone(),
            stop_failure: None,
            project_id: self.project_id.clone(),
            change_id: self.change_id.clone(),
            command_id: self.command_id.clone(),
            step: None,
            stopping: false,
        }
    }
}
pub(crate) struct Execution {
    app: tauri::AppHandle,
    continuation: Option<crate::control_plane::project_handle::ProjectContinuation>,
    runtime_root: std::path::PathBuf,
    identity: ExecutionIdentity,
    cleanup: Mutex<Option<Cleanup>>,
    cleanup_failure: Mutex<Option<ErrorInput>>,
    process: Mutex<Option<serde_json::Value>>,
    primary: Mutex<Option<sdable_core::error::ScopedError>>,
    lease: Mutex<Option<WriterLease>>,
    control: ExecutionControl,
    completion: Mutex<()>,
    finished: AtomicBool,
    worker_done: AtomicBool,
    processes: AtomicUsize,
}
pub(crate) type AcceptanceExecutions = AcceptanceExecutionOwner<Execution>;
thread_local! { static CURRENT: RefCell<Option<Arc<Execution>>> = RefCell::new(None); }
struct Scope;
impl Drop for Scope {
    fn drop(&mut self) {
        CURRENT.with(|slot| {
            slot.borrow_mut().take();
        });
    }
}
impl Execution {
    fn cleanup(&self) -> Result<(), ErrorInput> {
        let cleanup = self
            .cleanup
            .lock()
            .map_err(|_| "acceptance cleanup lock poisoned")?
            .take();
        cleanup.map_or(Ok(()), |cleanup| cleanup())
    }
    fn key(&self) -> owner::ExecutionKey {
        self.identity.key()
    }
    fn current_state(&self) -> Option<AcceptExecution> {
        self.app
            .state::<RegistryState>()
            .accept_executions
            .get(&self.key())
            .ok()
            .flatten()
    }
    fn check(&self) -> Result<(), ErrorInput> {
        self.control.check().map_err(|error| self.decorate(error))
    }
    fn decorate(&self, error: ErrorInput) -> ErrorInput {
        let mut error = ErrorScope::named("acceptFailed").capture(error);
        let metadata = self.current_state().map(|mut metadata| {
            metadata.stop_failure = None;
            metadata
        });
        error.context["execution"] = serde_json::json!(metadata);
        error.context["process"] =
            serde_json::json!(self.process.lock().ok().and_then(|value| value.clone()));
        error.context["executionTimeoutMs"] =
            serde_json::json!(EXECUTION_BUDGET.as_millis() as u64);
        error.context["stopTimeoutMs"] = serde_json::json!(STOP_BUDGET.as_millis() as u64);
        error.context["elapsedMs"] =
            serde_json::json!(self.control.started.elapsed().as_millis() as u64);
        error.into()
    }
    fn diagnostic(&self, scenario: &'static str, message: &str) -> ErrorInput {
        self.decorate(ErrorScope::named(scenario).message(message).into())
    }
    fn invalidate(&self) {
        let state = self.app.state::<RegistryState>();
        emit_change_projection_invalidation(&state, &self.identity.project_id);
        state.publish_change_summaries(
            &self.identity.project_id,
            std::slice::from_ref(&self.identity.change_id),
        );
    }
    fn request_stop(&self) -> Result<(), ErrorInput> {
        self.control.request_stop()?;
        let state = self.app.state::<RegistryState>();
        let _ = state
            .accept_executions
            .update(&self.key(), AcceptExecutionUpdate::Stopping)?;
        self.invalidate();
        Ok(())
    }
    fn retain_primary(&self, error: &ErrorInput) {
        if let Ok(mut primary) = self.primary.lock() {
            *primary = Some(ErrorScope::named("acceptFailed").capture(error.clone()));
        }
    }
    fn retain_stop_failure(&self, error: ErrorInput) -> ErrorInput {
        let observed = ErrorScope::named("acceptStopUnconfirmed").capture(self.decorate(error));
        let failure = match self.primary.lock().ok().and_then(|primary| primary.clone()) {
            Some(mut primary) => {
                primary.handling_failed(observed);
                primary
            }
            None => observed,
        };
        let state = self.app.state::<RegistryState>();
        let _ = state.accept_executions.update(
            &self.key(),
            AcceptExecutionUpdate::StopFailure(Some(crate::response::diagnostic(
                "stop_accept_change",
                failure.clone(),
            ))),
        );
        self.invalidate();
        failure.into()
    }
    fn release_lease(&self) -> Result<(), ErrorInput> {
        let lease = self
            .lease
            .lock()
            .map_err(|_| "acceptance lease lock poisoned")?
            .clone();
        if let Some(lease) = lease {
            let state = self.app.state::<RegistryState>();
            release_owned_lease(&state.change, &lease, self.continuation.as_ref())?;
            emit_change_projection_invalidation(&state, &lease.project_id);
            state.publish_change_summaries(
                &lease.project_id,
                std::slice::from_ref(&self.identity.change_id),
            );
            self.lease
                .lock()
                .map_err(|_| "acceptance lease lock poisoned")?
                .take();
        }
        Ok(())
    }
    fn try_finish(self: &Arc<Self>) -> Result<(), ErrorInput> {
        if !self.worker_done.load(Ordering::Acquire) {
            return Ok(());
        }
        let _completion = self
            .completion
            .lock()
            .map_err(|_| "acceptance completion lock poisoned")?;
        if self.finished.load(Ordering::Acquire) {
            return Ok(());
        }
        if self.processes.load(Ordering::Acquire) != 0 {
            return Err(self.retain_stop_failure(self.diagnostic(
                "acceptStopUnconfirmed",
                "Acceptance work ended but its actual subprocess resources are still being reaped",
            )));
        }
        let mut cleanup_failure = self
            .cleanup_failure
            .lock()
            .map_err(|_| "acceptance cleanup failure lock poisoned")?;
        if let Some(failure) = cleanup_failure.as_ref() {
            return Err(self.retain_stop_failure(failure.clone()));
        }
        if let Err(cleanup) = self.cleanup() {
            *cleanup_failure = Some(cleanup.clone());
            return Err(self.retain_stop_failure(cleanup));
        }
        drop(cleanup_failure);
        if let Err(release) = self.release_lease() {
            return Err(self.retain_stop_failure(release));
        }
        self.finished.store(true, Ordering::Release);
        if let Some(continuation) = &self.continuation {
            continuation.revoke();
        }
        let state = self.app.state::<RegistryState>();
        let _ = state.accept_executions.remove_if(&self.key(), self)?;
        self.invalidate();
        Ok(())
    }
}
#[cfg(test)]
mod continuation_tests;
impl Drop for Execution {
    fn drop(&mut self) {
        for result in [self.cleanup(), self.release_lease()] {
            if let Err(error) = result {
                let handling = ErrorScope::named("errorHandlingFailed").capture(error);
                let diagnostic = match self.primary.get_mut().ok().and_then(|value| value.clone()) {
                    Some(mut primary) => {
                        primary.handling_failed(handling);
                        primary
                    }
                    None => handling,
                };
                control_plane::task_supervisor::report(&self.app, diagnostic);
            }
        }
        if let Some(continuation) = &self.continuation {
            continuation.revoke();
        }
    }
}
pub(super) fn closing_deadline() -> Result<Instant, ErrorInput> {
    CURRENT.with(|slot| {
        let slot = slot.borrow();
        if let Some(owner) = slot.as_ref() {
            owner.check()?;
            Ok((owner.control.started + EXECUTION_BUDGET)
                .min(Instant::now() + CLOSE_OBSERVATION_BUDGET))
        } else {
            Ok(Instant::now() + CLOSE_OBSERVATION_BUDGET)
        }
    })
}
pub(super) fn adopt(lease: &WriterLease) {
    CURRENT.with(|slot| {
        if let Some(owner) = slot.borrow().as_ref() {
            *owner.lease.lock().expect("acceptance lease owner") = Some(lease.clone());
        }
    });
}

pub(super) fn release_after_failure(
    state: &RegistryState,
    lease: &WriterLease,
) -> Result<(), ErrorInput> {
    CURRENT.with(|slot| match slot.borrow().as_ref() {
        Some(owner) => {
            let adopted = owner
                .lease
                .lock()
                .map_err(|_| "acceptance lease lock poisoned")?;
            if adopted.as_ref() != Some(lease) {
                return Err("acceptance execution does not own the writer lease".into());
            }
            Ok(())
        }
        None => release_accept_lease(state, lease),
    })
}
pub(super) fn publish_progress() {
    CURRENT.with(|slot| {
        if let Some(owner) = slot.borrow().as_ref() {
            let identity = owner.identity.clone();
            let state = owner.app.state::<RegistryState>();
            let materialized = match owner.continuation.as_ref() {
                Some(permit) => state.change.authority.write_owned_continuation(
                    &identity.project_id,
                    permit,
                    |authority| {
                        authority.materialize_accept_action(
                            &identity.project_id,
                            &identity.change_id,
                            &identity.command_id,
                            control_plane::now_ms()?,
                        )
                    },
                ),
                None => state.change.materialize_accept_action(
                    &identity.project_id,
                    &identity.change_id,
                    &identity.command_id,
                ),
            };
            match materialized {
                Ok(actions) => {
                    for action in actions {
                        let _ = match owner.continuation.as_ref() {
                            Some(permit) => state.action_journal.append_continuation(
                                &identity.project_id,
                                &action,
                                permit,
                            ),
                            None => state.action_journal.append(&action),
                        };
                        let _ = state
                            .app_handle
                            .emit("sdable-action-execution-progress", &action);
                    }
                }
                Err(error) => control_plane::task_supervisor::report(
                    &owner.app,
                    ErrorScope::named("errorHandlingFailed").capture(error),
                ),
            }
            control_plane::change::accept_observation::publish_with_continuation(
                &state,
                &identity.project_id,
                &identity.change_id,
                &identity.command_id,
                owner.continuation.as_ref(),
            );
        }
    });
}

pub(super) fn checkpoint(step: AcceptStep) -> Result<(), ErrorInput> {
    CURRENT.with(|slot| {
        if let Some(owner) = slot.borrow().as_ref() {
            owner.check()?;
            let state = owner.app.state::<RegistryState>();
            let _ = state
                .accept_executions
                .update(&owner.key(), AcceptExecutionUpdate::Step(Some(step)))?;
            emit_change_projection_invalidation(&state, &owner.identity.project_id);
            state.publish_change_summaries(
                &owner.identity.project_id,
                std::slice::from_ref(&owner.identity.change_id),
            );
        }
        Ok(())
    })
}
pub(crate) fn active(
    state: &RegistryState,
    project: &ProjectId,
    change: &sdable_core::authority::ChangeId,
) -> Result<Option<AcceptExecution>, ErrorInput> {
    state
        .accept_executions
        .get(&(project.as_str().to_owned(), change.as_str().to_owned()))
}

pub(crate) fn project_active(
    state: &RegistryState,
    project: &ProjectId,
) -> Result<Vec<AcceptExecution>, ErrorInput> {
    state.accept_executions.snapshot(project)
}

pub(super) fn finalize<T>(work: impl FnOnce() -> T) -> Result<T, ErrorInput> {
    CURRENT.with(|slot| match slot.borrow().as_ref() {
        Some(owner) => owner
            .control
            .finalize(work)
            .map_err(|error| owner.decorate(error)),
        None => Ok(work()),
    })
}
pub(super) async fn run<T: Send + 'static>(
    state: &RegistryState,
    project: String,
    change: String,
    command: String,
    cleanup: Option<Cleanup>,
    work: impl FnOnce(tauri::AppHandle, GitSession, &dyn CommandExecutor) -> Result<T, ErrorInput>
    + Send
    + 'static,
) -> Result<T, ErrorInput> {
    use control_plane::task_supervisor::{TaskLifetime, TaskOutcome};
    let owner = {
        let project_key = ProjectId::from(project.clone());
        let admission_app = state.app_handle.clone();
        let admission = control_plane::blocking::run("Acceptance admission", move || {
            let state = admission_app.state::<RegistryState>();
            let start =
                super::command_support::begin_project_execution_start(&state, &project_key)?;
            let (_, continuation) = state
                .change
                .authority
                .write_owned_admitted(&project_key, |_| Ok(()))?;
            let runtime_root = state
                .project_preview_runtime(&project_key)
                .map_err(|error| {
                    ErrorInput::from(ErrorScope::named("acceptFailed").message(error))
                })?;
            Ok::<_, ErrorInput>((start, continuation, runtime_root))
        })
        .await;
        let (start, continuation, runtime_root) = match admission {
            Ok(admission) => admission,
            Err(primary) => {
                return match cleanup.map_or(Ok(()), |cleanup| cleanup()) {
                    Ok(()) => Err(primary),
                    Err(handling) => Err(ErrorInput::combined(
                        "Acceptance admission and cleanup failed",
                        vec![primary, handling],
                    )),
                };
            }
        };
        let identity = ExecutionIdentity {
            execution_id: format!(
                "{}:accept:{}",
                super::change_query::epoch(),
                state.action_sequence.fetch_add(1, Ordering::Relaxed)
            ),
            project_id: ProjectId::from(project),
            change_id: sdable_core::authority::ChangeId::from(change),
            command_id: command.clone(),
        };
        let initial_state = identity.initial_state();
        let owner = Arc::new(Execution {
            app: state.app_handle.clone(),
            continuation: Some(continuation),
            runtime_root,
            identity: identity.clone(),
            cleanup: Mutex::new(cleanup),
            cleanup_failure: Mutex::new(None),
            process: Mutex::new(None),
            primary: Mutex::new(None),
            lease: Mutex::new(None),
            control: ExecutionControl::new(Instant::now(), EXECUTION_BUDGET),
            completion: Mutex::new(()),
            finished: AtomicBool::new(false),
            worker_done: AtomicBool::new(false),
            processes: AtomicUsize::new(0),
        });
        state
            .accept_executions
            .register(identity.key(), Arc::clone(&owner), initial_state)?;
        drop(start);
        owner
    };
    let invalidate_owner = Arc::clone(&owner);
    control_plane::blocking::run("Acceptance projection", move || {
        invalidate_owner.invalidate();
        Ok(())
    })
    .await?;
    let check_owner = Arc::clone(&owner);
    let commands = executor(Arc::clone(&owner));
    let receipt_identity = owner.identity.clone();
    let git = state.git.execute_sync(|session| {
        Ok::<_, ErrorInput>(
            session
                .with_business_scope(
                    receipt_identity.project_id.clone(),
                    Some(receipt_identity.change_id.clone()),
                )
                .with_receipt_owner(crate::git::ReceiptOwner {
                    project_id: receipt_identity.project_id.clone(),
                    command_id: receipt_identity.command_id.clone(),
                })
                .with_executor(commands.clone())
                .with_request_check(Arc::new(move || check_owner.check())),
        )
    })?;
    let worker = Arc::clone(&owner);
    let app = state.app_handle.clone();
    let settlement_app = app.clone();
    let (send, receive) = tokio::sync::oneshot::channel();
    let supervisor = match control_plane::task_supervisor::supervisor(&state.app_handle) {
        Ok(supervisor) => supervisor,
        Err(error) => return settle_result_off_worker(owner, Err(error.into())).await,
    };
    let submission = supervisor.try_submit_blocking(
        "acceptanceExecution",
        TaskLifetime::Work,
        move || {
            CURRENT.with(|slot| *slot.borrow_mut() = Some(Arc::clone(&worker)));
            let _scope = Scope;
            let result = crate::response::unwind::sync(
                "acceptanceExecution",
                std::panic::AssertUnwindSafe(|| work(app, git, commands.as_ref())),
            )
            .map_err(ErrorInput::from)
            .and_then(|result| result);
            let result = result.and_then(|value| {
                worker
                    .control
                    .check_completion()
                    .map_err(|error| worker.decorate(error))
                    .map(|()| value)
            });
            TaskOutcome::infallible(settle_result(&worker, result))
        },
        move |result| async move {
            if let Err(Err(error)) =
                send.send(result.map_err(ErrorInput::from).and_then(|result| result))
            {
                if crate::git::GitMaterialError::material_change(&error).is_none() {
                    control_plane::task_supervisor::report(
                        &settlement_app,
                        ErrorScope::named("acceptFailed").capture(error),
                    );
                }
            }
            Ok(())
        },
    );
    if let Err(rejected) = submission {
        return settle_result_off_worker(owner, Err(rejected.error.into())).await;
    }
    match tokio::time::timeout(EXECUTION_BUDGET + STOP_BUDGET, receive).await {
        Ok(result) => result.map_err(|_| "acceptance result owner closed")?,
        Err(_) => {
            let stop_owner = Arc::clone(&owner);
            control_plane::blocking::run("Acceptance deadline stop", move || {
                stop_owner.request_stop()
            })
            .await?;
            let failure_owner = Arc::clone(&owner);
            Err(control_plane::blocking::run("Acceptance deadline diagnostic", move || {
                Ok(failure_owner.retain_stop_failure(failure_owner.diagnostic(
                    "acceptStopUnconfirmed",
                    "Acceptance deadline elapsed; the original owner retains write authority until actual exit",
                )))
            })
            .await?)
        }
    }
}

fn settle_result<T>(
    owner: &Arc<Execution>,
    result: Result<T, ErrorInput>,
) -> Result<T, ErrorInput> {
    if let Err(error) = &result {
        owner.retain_primary(error);
    }
    owner.worker_done.store(true, Ordering::Release);
    match (result, owner.try_finish()) {
        (result, Ok(())) => result,
        (Ok(_), Err(cleanup)) => Err(cleanup),
        (Err(primary), Err(cleanup)) => Err(ErrorInput::combined(
            "Acceptance failed and owner cleanup also failed",
            vec![primary, cleanup],
        )),
    }
}

async fn settle_result_off_worker<T: Send + 'static>(
    owner: Arc<Execution>,
    result: Result<T, ErrorInput>,
) -> Result<T, ErrorInput> {
    control_plane::blocking::run("Acceptance owner settlement", move || {
        settle_result(&owner, result)
    })
    .await
}

async fn wait_stopped(owner: &Arc<Execution>, deadline: Instant) -> Result<(), ErrorInput> {
    while !owner.finished.load(Ordering::Acquire) {
        if owner.worker_done.load(Ordering::Acquire) {
            let settling = Arc::clone(owner);
            match tokio::time::timeout(
                deadline.saturating_duration_since(Instant::now()),
                control_plane::blocking::run("Acceptance owner settlement", move || {
                    settling.try_finish()
                }),
            )
            .await
            {
                Ok(result) => result?,
                Err(_) => break,
            }
        }
        if owner.finished.load(Ordering::Acquire) {
            break;
        }
        if Instant::now() >= deadline {
            let failure_owner = Arc::clone(owner);
            return Err(control_plane::blocking::run("Acceptance stop diagnostic", move || {
                Ok(failure_owner.retain_stop_failure(failure_owner.diagnostic(
                    "acceptStopUnconfirmed",
                    "Stopping acceptance has not yet confirmed actual subprocess exit; its original owner continues cleanup",
                )))
            })
            .await?);
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    if owner.finished.load(Ordering::Acquire) {
        Ok(())
    } else {
        let failure_owner = Arc::clone(owner);
        Err(
            control_plane::blocking::run("Acceptance resource diagnostic", move || {
                Ok(failure_owner.retain_stop_failure(failure_owner.diagnostic(
                    "acceptStopUnconfirmed",
                    "Acceptance resource settlement has not completed within the stop deadline",
                )))
            })
            .await?,
        )
    }
}

pub(super) async fn drain_for_deletion(
    state: &RegistryState,
    project: &ProjectId,
    change: &sdable_core::authority::ChangeId,
) -> Result<(), ErrorInput> {
    let key = (project.as_str().to_owned(), change.as_str().to_owned());
    let Some(owner) = state.accept_executions.find(&key)? else {
        return Ok(());
    };
    let stopping = Arc::clone(&owner);
    control_plane::blocking::run("Stop Change acceptance for deletion", move || {
        stopping.request_stop()
    })
    .await?;
    wait_stopped(&owner, Instant::now() + STOP_BUDGET).await
}

pub(super) async fn stop_project(
    state: &RegistryState,
    project: &ProjectId,
) -> Result<(), ErrorInput> {
    let owners = state.accept_executions.executions_for_project(project)?;
    let deadline = Instant::now() + STOP_BUDGET;
    for owner in &owners {
        let stop_owner = Arc::clone(owner);
        control_plane::blocking::run("Project acceptance stop", move || stop_owner.request_stop())
            .await?;
    }
    let mut failures = Vec::new();
    for owner in &owners {
        if let Err(error) = wait_stopped(owner, deadline).await {
            failures.push(error);
        }
    }
    if failures.is_empty() {
        Ok(())
    } else {
        Err(ErrorInput::combined(
            "Project acceptance stop is not confirmed",
            failures,
        ))
    }
}
#[tauri::command(root = "crate")]
pub async fn stop_accept_change(
    state: State<'_, RegistryState>,
    project_id: String,
    change_id: String,
    execution_id: String,
) -> Result<Option<AcceptExecution>, crate::response::CommandError> {
    crate::command_error_scope!("stop_accept_change", async {
        let key = (project_id.clone(), change_id.clone());
        let Some(active) = state.accept_executions.get(&key)? else {
            return Ok(None);
        };
        if active.execution_id != execution_id {
            return Ok(None);
        }
        let Some(owner) = state.accept_executions.find(&key)? else {
            return Ok(None);
        };
        let stop_owner = Arc::clone(&owner);
        control_plane::blocking::run("Acceptance change stop", move || stop_owner.request_stop())
            .await?;
        wait_stopped(&owner, Instant::now() + STOP_BUDGET).await?;
        Ok(None)
    })
}

#[cfg(test)]
mod budget_tests {
    use super::*;

    #[test]
    fn close_observation_has_its_own_teardown_budget() {
        assert_eq!(CLOSE_OBSERVATION_BUDGET, Duration::from_secs(45));
        assert!(CLOSE_OBSERVATION_BUDGET > STOP_BUDGET);
        let before = Instant::now();
        let deadline = closing_deadline().unwrap();
        let after = Instant::now();
        assert!(deadline >= before + CLOSE_OBSERVATION_BUDGET);
        assert!(deadline <= after + CLOSE_OBSERVATION_BUDGET);
    }
}
