use sdable_core::error::ErrorInput;
pub(crate) mod behavior;
pub(crate) mod blocking;
pub(crate) mod board_summaries;
pub(crate) mod change;
pub(crate) mod domain_progress;
pub(crate) mod exit;
mod failure;
pub(crate) mod managed_execution;
mod receipt_phases;
mod removal_recovery;
pub(crate) use failure::project as project_action_failure;
pub(crate) use removal_recovery::RemovalReceiptContext;
pub(crate) mod guide;
pub(crate) mod preview;
pub(crate) mod preview_target;
pub(crate) mod process;
mod project_files;
pub(crate) mod resource_access;
pub(crate) mod resource_closing;
pub(crate) mod shutdown;
pub(crate) mod task_supervisor;
#[cfg(test)]
pub(crate) use project_files::{ProjectFiles, create_test_project_file};
pub(crate) mod project_handle;
pub(crate) mod projection_events;
pub(crate) mod session_realtime;

use crate::RegistryState;
use sdable_core::{
    ProjectId,
    action::{
        ActionActor, ActionDefinition, ActionExecution, ActionExecutionId, ActionKey, ActionStatus,
        ActionStep, ActionStepStatus,
    },
    authority::ChangeId,
    session::SessionId,
};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::Emitter;

trait ActionReceiptContext: Send + Sync {
    fn retain(&self) -> std::sync::Arc<dyn ActionReceiptContext>;
    fn change(&self) -> &change::ChangeController;
    fn next_identity(&self) -> u64;
    fn publish(&self, execution: &ActionExecution);
    fn publish_continuation(
        &self,
        execution: &ActionExecution,
        _permit: &project_handle::ProjectContinuation,
    ) {
        self.publish(execution);
    }
    fn report(&self, error: sdable_core::error::ScopedError);
    fn recovery_lifecycle(&self) -> Option<&std::sync::Arc<project_handle::ProjectLifecycle>> {
        None
    }
}

impl ActionReceiptContext for RegistryState {
    fn retain(&self) -> std::sync::Arc<dyn ActionReceiptContext> {
        std::sync::Arc::new(self.app_handle.clone())
    }
    fn change(&self) -> &change::ChangeController {
        &self.change
    }

    fn next_identity(&self) -> u64 {
        self.action_sequence
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst)
            + 1
    }

    fn publish(&self, execution: &ActionExecution) {
        let mut execution = execution.clone();
        if let Err(error) = project_domain_action(self, &mut execution) {
            self.report(
                sdable_core::error::ErrorScope::named("errorHandlingFailed").capture(error),
            );
        }
        let execution = &execution;
        let _ = self.action_journal.append(execution);
        let _ = self
            .app_handle
            .emit("sdable-action-execution-progress", execution);
        if execution.kind == ActionKey::AcceptChange {
            if let (Some(change), Some(request)) =
                (&execution.change_id, &execution.source_command_id)
            {
                change::accept_observation::publish(self, &execution.project_id, change, request);
            }
        }
    }

    fn report(&self, error: sdable_core::error::ScopedError) {
        task_supervisor::report(&self.app_handle, error);
    }
    fn publish_continuation(
        &self,
        execution: &ActionExecution,
        permit: &project_handle::ProjectContinuation,
    ) {
        let mut projected = execution.clone();
        if permit.is_active()
            && let Err(error) = project_domain_action(self, &mut projected)
        {
            self.report(
                sdable_core::error::ErrorScope::named("errorHandlingFailed").capture(error),
            );
        }
        let execution = &projected;
        if let Err(error) =
            self.action_journal
                .append_continuation(&execution.project_id, execution, permit)
        {
            self.report(
                sdable_core::error::ErrorScope::named("errorHandlingFailed").capture(error),
            );
        }
        let _ = self
            .app_handle
            .emit("sdable-action-execution-progress", execution);
        if permit.is_active() && execution.kind == ActionKey::AcceptChange {
            if let (Some(change), Some(request)) =
                (&execution.change_id, &execution.source_command_id)
            {
                change::accept_observation::publish(self, &execution.project_id, change, request);
            }
        }
    }
}

impl ActionReceiptContext for tauri::AppHandle {
    fn retain(&self) -> std::sync::Arc<dyn ActionReceiptContext> {
        std::sync::Arc::new(self.clone())
    }
    fn change(&self) -> &change::ChangeController {
        use tauri::Manager;
        &self.state::<RegistryState>().inner().change
    }
    fn next_identity(&self) -> u64 {
        use tauri::Manager;
        ActionReceiptContext::next_identity(self.state::<RegistryState>().inner())
    }
    fn publish(&self, execution: &ActionExecution) {
        use tauri::Manager;
        ActionReceiptContext::publish(self.state::<RegistryState>().inner(), execution)
    }
    fn publish_continuation(
        &self,
        execution: &ActionExecution,
        permit: &project_handle::ProjectContinuation,
    ) {
        use tauri::Manager;
        ActionReceiptContext::publish_continuation(
            self.state::<RegistryState>().inner(),
            execution,
            permit,
        )
    }
    fn report(&self, error: sdable_core::error::ScopedError) {
        task_supervisor::report(self, error)
    }
}

struct ReceiptContinuation(project_handle::ProjectContinuation, bool);
impl Drop for ReceiptContinuation {
    fn drop(&mut self) {
        if self.1 {
            self.0.revoke();
        }
    }
}
struct TypedActionDispatch<'a> {
    state: &'a dyn ActionReceiptContext,
    id: ActionExecutionId,
    project_id: ProjectId,
    revision: u64,
    admission: Option<ActionExecution>,
    terminal: bool,
    continuation: Option<std::sync::Arc<ReceiptContinuation>>,
}

impl<'a> TypedActionDispatch<'a> {
    fn current(&self) -> Result<ActionExecution, ErrorInput> {
        if let Some(permit) = &self.continuation {
            return self
                .state
                .change()
                .persisted_action_snapshot_with_continuation(
                    &self.project_id,
                    &crate::control_plane::change::ActionReadScope::Execution(self.id.clone()),
                    &permit.0,
                )?
                .execution(&self.id)
                .cloned()
                .ok_or_else(|| {
                    ErrorInput::message(format!("action execution not found: {}", self.id.as_str()))
                });
        }
        current_execution(self.state, &self.project_id, &self.id)
    }
    fn publish_owned(&self, execution: &ActionExecution) {
        match &self.continuation {
            Some(permit) => self.state.publish_continuation(execution, &permit.0),
            None => self.state.publish(execution),
        }
    }
    fn update_owned(
        &self,
        revision: Option<u64>,
        update: impl FnOnce(&mut ActionExecution) -> Result<(), ErrorInput>,
    ) -> Result<ActionExecution, ErrorInput> {
        let at = now_ms()?;
        match &self.continuation {
            Some(permit) => self.state.change().update_action_with_continuation(
                &self.project_id,
                &self.id,
                revision,
                at,
                &permit.0,
                update,
            ),
            None => self.state.change().update_action_with_recovery(
                &self.project_id,
                &self.id,
                revision,
                at,
                self.state.recovery_lifecycle(),
                update,
            ),
        }
    }
    fn begin(
        state: &'a RegistryState,
        key: ActionKey,
        project_id: ProjectId,
        resource_id: Option<String>,
        actor: ActionActor,
        timeout: Duration,
    ) -> Result<Self, ErrorInput> {
        Self::begin_in(state, key, project_id, resource_id, actor, timeout)
    }

    fn begin_in(
        state: &'a dyn ActionReceiptContext,
        key: ActionKey,
        project_id: ProjectId,
        resource_id: Option<String>,
        actor: ActionActor,
        timeout: Duration,
    ) -> Result<Self, ErrorInput> {
        Self::begin_correlated_in(state, key, project_id, resource_id, actor, timeout, None)
    }

    fn begin_correlated_in(
        state: &'a dyn ActionReceiptContext,
        key: ActionKey,
        project_id: ProjectId,
        resource_id: Option<String>,
        actor: ActionActor,
        timeout: Duration,
        command: Option<(String, String)>,
    ) -> Result<Self, ErrorInput> {
        Self::begin_bound_in(
            state,
            key,
            project_id,
            resource_id,
            actor,
            timeout,
            command,
            None,
            None,
            None,
        )
    }

    fn begin_bound_in(
        state: &'a dyn ActionReceiptContext,
        key: ActionKey,
        project_id: ProjectId,
        resource_id: Option<String>,
        actor: ActionActor,
        timeout: Duration,
        command: Option<(String, String)>,
        attempt_id: Option<sdable_core::authority::AttemptId>,
        source_command_id: Option<String>,
        result_summary: Option<serde_json::Value>,
    ) -> Result<Self, ErrorInput> {
        Self::begin_bound_with_continuation(
            state,
            key,
            project_id,
            resource_id,
            actor,
            timeout,
            command,
            attempt_id,
            source_command_id,
            result_summary,
            None,
        )
    }

    fn begin_bound_with_continuation(
        state: &'a dyn ActionReceiptContext,
        key: ActionKey,
        project_id: ProjectId,
        resource_id: Option<String>,
        actor: ActionActor,
        timeout: Duration,
        command: Option<(String, String)>,
        attempt_id: Option<sdable_core::authority::AttemptId>,
        source_command_id: Option<String>,
        result_summary: Option<serde_json::Value>,
        borrowed: Option<&project_handle::ProjectContinuation>,
    ) -> Result<Self, ErrorInput> {
        let definition = ActionDefinition::registered(key);
        let started_at_ms = now_ms()?;
        let identity = state.next_identity();
        let id = ActionExecutionId::from(format!(
            "action:{}:{started_at_ms}:{identity}",
            std::process::id()
        ));
        let session_id = match (&definition.domain, &resource_id, &actor) {
            (sdable_core::action::ActionDomain::Session, Some(resource_id), _)
                if key == ActionKey::AgentTurn =>
            {
                Some(SessionId::from(resource_id.clone()))
            }
            (_, _, ActionActor::Agent { session_id }) => Some(SessionId::from(session_id.clone())),
            (sdable_core::action::ActionDomain::Session, Some(resource_id), _) => {
                Some(SessionId::from(resource_id.clone()))
            }
            _ => None,
        };
        let change_id = match definition.domain {
            sdable_core::action::ActionDomain::Change
            | sdable_core::action::ActionDomain::Acceptance => {
                resource_id.clone().map(ChangeId::from)
            }
            sdable_core::action::ActionDomain::Preview
                if matches!(
                    key,
                    ActionKey::StartPreview | ActionKey::StopPreview | ActionKey::PreviewCapture
                ) =>
            {
                resource_id.clone().map(ChangeId::from)
            }
            _ => None,
        };
        let execution = ActionExecution {
            id: id.clone(),
            project_id,
            change_id,
            attempt_id,
            session_id,
            domain: definition.domain,
            actor,
            kind: definition.key,
            title: definition.title.to_string(),
            presentation: definition.presentation,
            status: ActionStatus::Active,
            started_at_ms,
            updated_at_ms: started_at_ms,
            deadline_at_ms: started_at_ms.saturating_add(timeout.as_millis() as u64),
            objective: None,
            trigger: None,
            supersedes_execution_id: None,
            material_basis: None,
            configuration_basis: None,
            result_reason: command.as_ref().map(|_| "accept.checking".into()),
            result_source_turn_id: None,
            source_command_id: source_command_id
                .or_else(|| command.as_ref().map(|(request, _)| request.clone())),
            confirmation_basis: None,
            steps: definition.initial_steps(),
            outputs: Vec::new(),
            blocker: None,
            next_action: None,
            error_code: None,
            recoverable: false,
            result_summary: result_summary.or_else(|| {
                command
                    .as_ref()
                    .map(|(_, receipt)| serde_json::json!({"acceptCommandId":receipt}))
            }),
            projection_revision: None,
            revision: 0,
        };
        let (stored, continuation) = if let Some(permit) = borrowed {
            (
                state
                    .change()
                    .put_action_with_continuation(execution, permit)?,
                Some(std::sync::Arc::new(ReceiptContinuation(
                    permit.clone(),
                    false,
                ))),
            )
        } else if state.recovery_lifecycle().is_some() {
            (persist_new_execution(state, execution)?, None)
        } else {
            let (stored, permit) = state.change().put_action_admitted(execution)?;
            (
                stored,
                Some(std::sync::Arc::new(ReceiptContinuation(permit, true))),
            )
        };
        let owner = Self {
            state,
            id,
            project_id: stored.project_id.clone(),
            revision: stored.revision,
            admission: Some(stored),
            terminal: false,
            continuation,
        };
        Ok(owner)
    }

    fn dependency_plan(&mut self, steps: Vec<ActionStep>) -> Result<(), ErrorInput> {
        sdable_core::action::progress::validate(&steps)?;
        self.update(|execution| execution.steps = steps)
    }

    fn admit_children(
        &mut self,
        parent: &str,
        children: Vec<ActionStep>,
    ) -> Result<(), ErrorInput> {
        self.update_progress(|execution| {
            execution.steps =
                sdable_core::action::progress::admit_children(&execution.steps, parent, children)?;
            Ok(())
        })
    }

    fn dependency_step(
        &mut self,
        key: &str,
        status: ActionStepStatus,
        detail: Option<String>,
    ) -> Result<(), ErrorInput> {
        self.dependency_step_with_diagnostic(key, status, detail, None)
    }

    fn dependency_step_with_diagnostic(
        &mut self,
        key: &str,
        status: ActionStepStatus,
        detail: Option<String>,
        error: Option<&sdable_core::error::ScopedError>,
    ) -> Result<(), ErrorInput> {
        self.dependency_fact(key, status, detail, error, None, None)
    }

    fn dependency_fact(
        &mut self,
        key: &str,
        status: ActionStepStatus,
        detail: Option<String>,
        error: Option<&sdable_core::error::ScopedError>,
        started_at_ms: Option<u64>,
        finished_at_ms: Option<u64>,
    ) -> Result<(), ErrorInput> {
        let observed_at = now_ms()?;
        let diagnostic = error.map(|error| serde_json::json!({"code": error.code, "data": crate::response::failure_data(error), "message": error.technical_detail}));
        self.update_progress(|execution| {
            sdable_core::action::progress::observe_fact(
                &mut execution.steps,
                key,
                status,
                observed_at,
                detail,
                diagnostic,
                started_at_ms,
                finished_at_ms,
            )?;
            Ok(())
        })
    }

    fn id(&self) -> &ActionExecutionId {
        &self.id
    }

    fn hand_off_receipt(&mut self) {
        self.terminal = true;
    }

    fn complete(
        &mut self,
        result_summary: Option<serde_json::Value>,
        projection_revision: Option<u64>,
    ) -> Result<(), ErrorInput> {
        self.update_progress(|execution| {
            if matches!(
                execution.kind,
                ActionKey::ApproveAndRun
                    | ActionKey::ResumeChange
                    | ActionKey::StartPreview
                    | ActionKey::StopPreview
                    | ActionKey::StopAll
            ) && execution.steps.iter().any(|step| {
                !matches!(
                    step.status,
                    ActionStepStatus::Completed | ActionStepStatus::Skipped
                )
            }) {
                return Err("Startup has unfinished dependencies".into());
            }
            execution.complete();
            execution.result_summary = result_summary;
            execution.projection_revision = projection_revision;
            Ok(())
        })?;
        self.terminal = true;
        Ok(())
    }

    fn observe_completion(
        &mut self,
        result_summary: Option<serde_json::Value>,
        projection_revision: Option<u64>,
    ) -> Result<(), sdable_core::error::ScopedError> {
        self.complete(result_summary, projection_revision)
            .map_err(|handling| {
                let mut error =
                    sdable_core::error::ErrorScope::named("errorHandlingFailed").capture(handling);
                self.observe_failure(&mut error);
                error
            })
    }

    fn settle_accept_progress(
        &mut self,
        progress: &sdable_core::acceptance::AcceptProgress,
    ) -> Result<(), ErrorInput> {
        let current = self.current()?;
        self.revision = current.revision;
        if current.status == ActionStatus::Active {
            self.update(|action| action.project_accept_progress(progress))?;
        }
        self.terminal = true;
        Ok(())
    }

    fn observe_failure(&mut self, error: &mut sdable_core::error::ScopedError) {
        let _ = self.observe_interruption(error);
    }

    fn observe_interruption(
        &mut self,
        error: &mut sdable_core::error::ScopedError,
    ) -> Result<(), sdable_core::error::ScopedError> {
        let handed_off = self.terminal;
        self.terminal = true;
        let recorded = crate::response::unwind::sync(
            "actionInterruptionSettlement",
            std::panic::AssertUnwindSafe(|| -> Result<(), ErrorInput> {
                let current = self.current()?;
                self.revision = current.revision;
                if handed_off || current.status != ActionStatus::Active {
                    if let Some(context) = error.context.as_object_mut() {
                        context.insert("actionExecutionId".into(), self.id.as_str().into());
                    }
                    if crate::response::GitMaterialChange::from_input(&ErrorInput::from(error.clone())).is_none() {
                        self.state.report(error.clone());
                    }
                    return Ok(());
                }
                self.fail_error(error, true)
            }),
        );
        let result = match recorded {
            Ok(Ok(())) => Ok(()),
            Ok(Err(handling)) => {
                error.handling_failed(
                    sdable_core::error::ErrorScope::named("errorHandlingFailed").capture(handling),
                );
                Err(error.clone())
            }
            Err(handling) => {
                error.handling_failed(handling);
                Err(error.clone())
            }
        };
        result
    }

    fn observe_diagnostic(&mut self, error: &mut sdable_core::error::ScopedError) {
        failure::observe(error, |error| {
            let response = serde_json::json!(crate::response::AppResponse::failure(
                sdable_core::session_context::OutputLocale::EnUs,
                error.clone(),
            ));
            let stored = self.update_owned(None, |action| {
                if action.status == ActionStatus::Active {
                    action.error_code = Some(error.code);
                    let mut response = response;
                    failure::retain_startup_facts(action.result_summary.as_ref(), &mut response);
                    failure::retain_governance_binding(
                        action.result_summary.as_ref(),
                        &mut response,
                    );
                    action.result_summary = Some(response);
                }
                Ok(())
            })?;
            self.revision = stored.revision;
            self.publish_owned(&stored);
            Ok(())
        });
    }

    fn fail_error(
        &mut self,
        error: &sdable_core::error::ScopedError,
        recoverable: bool,
    ) -> Result<(), ErrorInput> {
        let finished_at_ms = now_ms()?;
        let current = self.current()?;
        let progress = if current.kind == ActionKey::AcceptChange {
            current
                .change_id
                .as_ref()
                .map(|change| {
                    let read = |authority: &sdable_core::authority_storage::AuthorityRepository| {
                        authority.accept_progress(change).map_err(ErrorInput::from)
                    };
                    match &self.continuation {
                        Some(permit) => self.state.change().authority.read_owned_continuation(
                            &self.project_id,
                            &permit.0,
                            read,
                        ),
                        None => match self.state.recovery_lifecycle() {
                            Some(lifecycle) => self.state.change().authority.read_owned_recovery(
                                &self.project_id,
                                lifecycle,
                                read,
                            ),
                            None => self
                                .state
                                .change()
                                .authority
                                .read_owned(&self.project_id, read),
                        },
                    }
                })
                .transpose()?
                .flatten()
        } else {
            None
        };
        self.update(|execution| {
            failure::project_with_accept_progress(
                execution,
                error,
                recoverable,
                finished_at_ms,
                progress.as_ref(),
            )
        })?;
        self.terminal = true;
        Ok(())
    }

    fn update(&mut self, update: impl FnOnce(&mut ActionExecution)) -> Result<(), ErrorInput> {
        self.update_progress(|action| {
            update(action);
            Ok(())
        })
    }

    fn update_progress(
        &mut self,
        update: impl FnOnce(&mut ActionExecution) -> Result<(), ErrorInput>,
    ) -> Result<(), ErrorInput> {
        let previous = self.revision;
        let stored = self.update_owned(Some(previous), update)?;
        self.revision = stored.revision;
        self.terminal |= stored.status != ActionStatus::Active;
        if stored.revision == previous {
            return Ok(());
        }
        if let Err(error) = crate::response::unwind::sync(
            "actionProjection",
            std::panic::AssertUnwindSafe(|| self.publish_owned(&stored)),
        ) {
            self.state.report(error);
        }
        Ok(())
    }
}

fn persist_new_execution(
    state: &dyn ActionReceiptContext,
    execution: ActionExecution,
) -> Result<ActionExecution, ErrorInput> {
    state
        .change()
        .put_action_with_recovery(execution, state.recovery_lifecycle())
}

fn current_execution(
    state: &dyn ActionReceiptContext,
    project: &ProjectId,
    id: &ActionExecutionId,
) -> Result<ActionExecution, ErrorInput> {
    (state
        .change()
        .persisted_action_snapshot_with_recovery(
            project,
            &crate::control_plane::change::ActionReadScope::Execution(id.clone()),
            state.recovery_lifecycle(),
        )?
        .execution(id)
        .cloned()
        .ok_or_else(|| format!("action execution not found: {}", id.as_str())))
    .map_err(ErrorInput::message)
}

pub(crate) fn now_ms() -> Result<u64, ErrorInput> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as u64)
        .map_err(ErrorInput::from)
}

#[cfg(test)]
pub(crate) mod action_dispatch_tests;

pub(crate) fn project_domain_action(
    state: &RegistryState,
    action: &mut ActionExecution,
) -> Result<(), ErrorInput> {
    if action.kind == ActionKey::AcceptChange && action.status == ActionStatus::Active {
        if let Some(change) = action.change_id.as_ref() {
            if let Some(progress) = state
                .change
                .authority
                .read_owned(&action.project_id, |authority| {
                    authority.accept_progress(change)
                })?
            {
                action.project_accept_progress(&progress);
            }
        }
        return Ok(());
    }
    if action.kind != ActionKey::PreviewCapture || action.status != ActionStatus::Active {
        return Ok(());
    }
    let Some(attempt) = action.attempt_id.clone() else {
        return Ok(());
    };
    let Some(summary) = action.result_summary.as_ref() else {
        return Ok(());
    };
    let Some(capture_id) = summary.get("captureId").and_then(serde_json::Value::as_str) else {
        return Ok(());
    };
    let runtime = state.runtime.snapshot(&action.project_id)?;
    let Some(record) = runtime.capture(&action.project_id, &attempt, capture_id) else {
        return Ok(());
    };
    action.project_capture(&record);
    Ok(())
}

impl TypedActionDispatch<'_> {
    fn publish_admission(&mut self) {
        let Some(committed) = self.admission.take() else {
            return;
        };
        let publication = crate::response::unwind::sync(
            "actionAdmissionProjection",
            std::panic::AssertUnwindSafe(|| self.publish_owned(&committed)),
        );
        if let Err(error) = publication {
            let _ = crate::response::unwind::sync(
                "actionAdmissionReport",
                std::panic::AssertUnwindSafe(|| self.state.report(error)),
            );
        }
    }
}
