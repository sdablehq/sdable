use super::*;
use sdable_core::error::{ErrorScope, ScopedError};

pub(crate) struct ManagedExecution<'a> {
    pub(super) receipt: TypedActionDispatch<'a>,
}

impl<'a> ManagedExecution<'a> {
    #[cfg(test)]
    pub(super) fn claim_original_startup_recovery_in(
        state: &'a dyn ActionReceiptContext,
        original: &ActionExecution,
        change: &sdable_core::authority::ChangeRecord,
    ) -> Result<Self, ErrorInput> {
        let stored = Self::claim_original_startup_recovery_record_in(state, original, change)?;
        ActionReceiptContext::publish(state, &stored);
        Ok(Self::adopt_original_startup_recovery_without_publish_in(
            state, stored,
        ))
    }

    pub(crate) fn claim_original_startup_recovery_record(
        state: &RegistryState,
        original: &ActionExecution,
        change: &sdable_core::authority::ChangeRecord,
    ) -> Result<ActionExecution, ErrorInput> {
        Self::claim_original_startup_recovery_record_in(state, original, change)
    }

    fn claim_original_startup_recovery_record_in(
        state: &dyn ActionReceiptContext,
        original: &ActionExecution,
        change: &sdable_core::authority::ChangeRecord,
    ) -> Result<ActionExecution, ErrorInput> {
        state
            .change()
            .authority
            .write_owned(&original.project_id, |authority| {
                let current = authority
                    .change(&original.project_id, &change.id)
                    .map_err(ErrorInput::from)?;
                if current != *change {
                    return Err("Original Change basis changed before startup recovery".into());
                }
                authority.update_action(
                    &original.project_id,
                    &original.id,
                    Some(original.revision),
                    now_ms()?,
                    |action| {
                        if !matches!(action.status, ActionStatus::Failed | ActionStatus::Active)
                            || action.source_command_id != original.source_command_id
                        {
                            return Err("Original startup changed before recovery".into());
                        }
                        if action.status == ActionStatus::Failed {
                            action.status = ActionStatus::Active;
                        }
                        Ok(())
                    },
                )
            })
    }

    pub(crate) async fn adopt_original_startup_recovery_off_worker(
        state: &'a RegistryState,
        stored: ActionExecution,
    ) -> Result<Self, ErrorInput> {
        let publisher = state.retain();
        let published = stored.clone();
        crate::control_plane::blocking::run("Managed startup owner publication", move || {
            publisher.publish(&published);
            Ok(())
        })
        .await?;
        Ok(Self::adopt_original_startup_recovery_without_publish(
            state, stored,
        ))
    }

    fn adopt_original_startup_recovery_without_publish(
        state: &'a RegistryState,
        stored: ActionExecution,
    ) -> Self {
        Self::adopt_original_startup_recovery_without_publish_in(state, stored)
    }

    fn adopt_original_startup_recovery_without_publish_in(
        state: &'a dyn ActionReceiptContext,
        stored: ActionExecution,
    ) -> Self {
        Self {
            receipt: TypedActionDispatch {
                state,
                project_id: stored.project_id.clone(),
                id: stored.id.clone(),
                revision: stored.revision,
                admission: None,
                terminal: false,
                continuation: None,
            },
        }
    }

    pub(crate) async fn settle_startup_off_worker(
        &mut self,
        result: serde_json::Value,
        revision: u64,
    ) -> Result<(), ScopedError> {
        self.receipt
            .settle_startup_off_worker(result, revision)
            .await
    }

    pub(crate) async fn observe_startup_step_off_worker(
        &mut self,
        change: &sdable_core::authority::ChangeRecord,
        key: &str,
    ) -> Result<ActionExecution, ErrorInput> {
        let state = self.receipt.state.retain();
        let id = self.receipt.id.clone();
        let project_id = self.receipt.project_id.clone();
        let revision = self.receipt.revision;
        let terminal = self.receipt.terminal;
        let continuation = self.receipt.continuation.clone();
        let change = change.clone();
        let key = key.to_owned();
        let observed =
            crate::control_plane::blocking::run("Managed startup step observation", move || {
                let mut dispatch = TypedActionDispatch {
                    state: state.as_ref(),
                    id,
                    project_id,
                    revision,
                    admission: None,
                    terminal,
                    continuation,
                };
                let stored = dispatch.observe_startup_step(&change, &key)?;
                Ok((stored, dispatch.revision))
            })
            .await?;
        self.receipt.revision = observed.1;
        Ok(observed.0)
    }

    pub(crate) async fn startup_snapshot_off_worker(&self) -> Result<ActionExecution, ErrorInput> {
        let state = self.receipt.state.retain();
        let id = self.receipt.id.clone();
        let project_id = self.receipt.project_id.clone();
        let revision = self.receipt.revision;
        let terminal = self.receipt.terminal;
        let continuation = self.receipt.continuation.clone();
        crate::control_plane::blocking::run("Managed startup observation", move || {
            TypedActionDispatch {
                state: state.as_ref(),
                id,
                project_id,
                revision,
                admission: None,
                terminal,
                continuation,
            }
            .current()
        })
        .await
    }

    pub(crate) async fn continue_original_agent_startup<T: Send + 'static>(
        &mut self,
        admission: impl std::future::Future<Output = Result<StepResult<T>, ScopedError>>,
        result: impl FnOnce(&T) -> (serde_json::Value, u64),
    ) -> Result<T, ScopedError> {
        let value = self.step_result_async("agentStartup", admission).await?;
        let (summary, revision) = result(&value);
        self.settle_startup_off_worker(summary, revision).await?;
        Ok(value)
    }

    pub(crate) fn id(&self) -> &ActionExecutionId {
        self.receipt.id()
    }

    pub(crate) fn step<T>(
        &mut self,
        key: &str,
        work: impl FnOnce() -> Result<T, ScopedError>,
    ) -> Result<T, ScopedError> {
        self.receipt.step(key, work)
    }

    pub(crate) fn start_child(&mut self, key: &str) -> Result<(), ScopedError> {
        self.receipt.start_step(key)
    }
}

pub(crate) enum StepResult<T> {
    Completed(T),
    CompletedWithDetail { value: T, detail: String },
    Reused { value: T, reason: String },
}
impl<'state> ManagedExecution<'state> {
    #[cfg(test)]
    pub(crate) fn plan(&mut self, steps: Vec<ActionStep>) -> Result<(), ErrorInput> {
        self.receipt.plan(steps)
    }

    pub(crate) fn admit_children(
        &mut self,
        parent: &str,
        children: Vec<ActionStep>,
    ) -> Result<(), ScopedError> {
        self.receipt
            .admit_children(parent, children)
            .map_err(|error| ErrorScope::named("errorHandlingFailed").capture(error))
    }
}

impl<'state> ManagedExecution<'state> {
    #[expect(
        clippy::disallowed_methods,
        reason = "The admitted synchronous owner joins its actual domain operation and receipt receiver on the existing Host runtime; no task is detached"
    )]
    pub(crate) fn domain_progress<T, F>(
        &mut self,
        work: impl FnOnce(super::domain_progress::DomainProgressProducer) -> F,
    ) -> (Result<T, ScopedError>, Vec<ErrorInput>)
    where
        F: std::future::Future<Output = Result<T, ScopedError>>,
    {
        let (producer, mut receiver) = super::domain_progress::channel();
        tauri::async_runtime::handle().inner().block_on(async {
            let operation = work(producer);
            tokio::join!(
                operation,
                self.drain_domain_progress_blocking(&mut receiver, |_| Ok(()))
            )
        })
    }

    pub(crate) fn accept_with_progress(
        state: &'state RegistryState,
        project: ProjectId,
        change: String,
        request_command: String,
        receipt_command: String,
        work: impl FnOnce(&mut Self) -> Result<sdable_core::acceptance::AcceptProgress, ScopedError>,
    ) -> Result<sdable_core::acceptance::AcceptProgress, ScopedError> {
        Self::accept_in(
            state,
            project,
            change,
            request_command,
            receipt_command,
            work,
        )
    }

    pub(crate) fn accept_with_progress_and_continuation(
        state: &'state RegistryState,
        project: ProjectId,
        change: String,
        request_command: String,
        receipt_command: String,
        permit: &super::project_handle::ProjectContinuation,
        work: impl FnOnce(&mut Self) -> Result<sdable_core::acceptance::AcceptProgress, ScopedError>,
    ) -> Result<sdable_core::acceptance::AcceptProgress, ScopedError> {
        Self::accept_in_with_owner(
            state,
            project,
            change,
            request_command,
            receipt_command,
            Some(permit),
            work,
        )
    }

    fn accept_in(
        state: &'state dyn super::ActionReceiptContext,
        project: ProjectId,
        change: String,
        request_command: String,
        receipt_command: String,
        work: impl FnOnce(&mut Self) -> Result<sdable_core::acceptance::AcceptProgress, ScopedError>,
    ) -> Result<sdable_core::acceptance::AcceptProgress, ScopedError> {
        Self::accept_in_with_owner(
            state,
            project,
            change,
            request_command,
            receipt_command,
            None,
            work,
        )
    }
    fn accept_in_with_owner(
        state: &'state dyn super::ActionReceiptContext,
        project: ProjectId,
        change: String,
        request_command: String,
        receipt_command: String,
        permit: Option<&super::project_handle::ProjectContinuation>,
        work: impl FnOnce(&mut Self) -> Result<sdable_core::acceptance::AcceptProgress, ScopedError>,
    ) -> Result<sdable_core::acceptance::AcceptProgress, ScopedError> {
        let receipt = TypedActionDispatch::begin_bound_with_continuation(
            state,
            ActionKey::AcceptChange,
            project,
            Some(change),
            ActionActor::Human,
            Duration::from_secs(30 * 60),
            Some((request_command, receipt_command)),
            None,
            None,
            None,
            permit,
        )
        .map_err(|error| ErrorScope::named("acceptFailed").capture(error))?;
        let mut owner = Self::from_receipt(receipt);
        let mut outcome = work(&mut owner);
        match &mut outcome {
            Ok(progress) => {
                owner.receipt.terminal = true;
                if let Err(error) = owner.receipt.settle_accept_progress(progress) {
                    owner
                        .receipt
                        .state
                        .report(ErrorScope::named("errorHandlingFailed").capture(error));
                }
            }
            Err(error) => owner.receipt.observe_failure(error),
        }
        outcome
    }
}

impl<'state> ManagedExecution<'state> {
    #[cfg(feature = "definition-command-test-support")]
    pub(crate) fn handoff_turn<T>(
        &mut self,
        register: impl FnOnce(&ActionExecutionId) -> Result<T, ErrorInput>,
    ) -> Result<T, ErrorInput> {
        self.receipt.handoff_turn(register)
    }
}

impl<'state> ManagedExecution<'state> {
    pub(crate) fn execute_capture<T>(
        mut self,
        key: &str,
        work: impl FnOnce() -> Result<T, ErrorInput>,
        summary: impl FnOnce(&T) -> serde_json::Value,
    ) -> Result<T, ErrorInput> {
        self.receipt
            .dependency_step(key, ActionStepStatus::Active, None)
            .map_err(|error| ErrorScope::named("errorHandlingFailed").capture(error))?;
        match work() {
            Ok(value) => {
                self.receipt.terminal = true;
                let summary = summary(&value);
                if let Err(error) = self.receipt.update(|action| {
                    action.complete();
                    action.result_summary = Some(summary);
                }) {
                    self.receipt
                        .state
                        .report(ErrorScope::named("errorHandlingFailed").capture(error));
                }
                Ok(value)
            }
            Err(error) => {
                if let Some(detail) = crate::git::GitMaterialError::material_change(&error) {
                    let settlement = self.receipt.update(|action| {
                        action.cancel();
                        action.result_reason = Some(detail.to_owned());
                        action.result_summary = Some(serde_json::json!({
                            "status":"continue", "reason":"basisChanged", "detail":detail,
                            "instruction":"Read the current material and capture again once it is stable.",
                        }));
                    });
                    self.receipt.terminal = true;
                    if let Err(handling) = settlement {
                        let mut failure = ErrorScope::named("previewCaptureFailed").capture(error);
                        failure.handling_failed(ErrorScope::named("errorHandlingFailed").capture(handling));
                        return Err(failure.into());
                    }
                    return Err(error);
                }
                let mut failure = ErrorScope::named("previewCaptureFailed").capture(error);
                self.receipt.observe_failure(&mut failure);
                Err(failure.into())
            }
        }
    }
}

impl<'state> ManagedExecution<'state> {
    pub(crate) fn capture(
        state: &'state RegistryState,
        binding: &sdable_core::runtime::AttemptServiceBinding,
        actor: ActionActor,
        capture_id: &str,
    ) -> Result<Self, ErrorInput> {
        Ok(Self::from_receipt(TypedActionDispatch::begin_bound_in(
            state,
            ActionKey::PreviewCapture,
            binding.project_id.clone(),
            Some(binding.change_id.as_str().into()),
            actor,
            Duration::from_secs(5 * 60),
            None,
            Some(binding.attempt_id.clone()),
            None,
            Some(serde_json::json!({"captureId":capture_id,
                "serviceId":binding.service_id,"attemptId":binding.attempt_id})),
        )?))
    }
}

mod async_phases;

#[cfg(test)]
mod tests;

#[cfg(test)]
mod startup_recovery_tests;

#[cfg(test)]
pub(crate) mod accept_tests;

#[cfg(test)]
mod rework_projection_tests;

impl TypedActionDispatch<'_> {
    pub(super) fn start_step(&mut self, key: &str) -> Result<(), ScopedError> {
        self.dependency_step(key, ActionStepStatus::Active, None)
            .map_err(|error| ErrorScope::named("errorHandlingFailed").capture(error))
    }
    pub(super) fn settle_step<T>(
        &mut self,
        key: &str,
        result: Result<StepResult<T>, ScopedError>,
    ) -> Result<T, ScopedError> {
        match result {
            Ok(outcome) => {
                let (value, status, detail) = match outcome {
                    StepResult::Completed(value) => (value, ActionStepStatus::Completed, None),
                    StepResult::CompletedWithDetail { value, detail } => {
                        (value, ActionStepStatus::Completed, Some(detail))
                    }
                    StepResult::Reused { value, reason } => {
                        (value, ActionStepStatus::Skipped, Some(reason))
                    }
                };
                self.dependency_step(key, status, detail)
                    .map_err(|error| ErrorScope::named("errorHandlingFailed").capture(error))?;
                Ok(value)
            }
            Err(mut error) => {
                self.record_step_failure(key, &mut error);
                Err(error)
            }
        }
    }
    pub(super) fn record_step_failure(&mut self, key: &str, error: &mut ScopedError) {
        if crate::response::GitMaterialChange::from_input(&ErrorInput::from(error.clone())).is_some() {
            return;
        }
        self.observe_diagnostic(error);
        if let Err(handling) = self.dependency_step_with_diagnostic(
            key,
            ActionStepStatus::Failed,
            Some(error.technical_detail.clone()),
            Some(error),
        ) {
            error.handling_failed(ErrorScope::named("errorHandlingFailed").capture(handling));
        }
    }
}

impl ManagedExecution<'_> {
    pub(crate) fn refresh_accept_receipt(&mut self) -> Result<(), ScopedError> {
        let current = self
            .receipt
            .current()
            .map_err(|error| ErrorScope::named("errorHandlingFailed").capture(error))?;
        self.receipt.revision = current.revision;
        Ok(())
    }
}

impl TypedActionDispatch<'_> {
    fn observe_startup_step(
        &mut self,
        change: &sdable_core::authority::ChangeRecord,
        key: &str,
    ) -> Result<ActionExecution, ErrorInput> {
        let stored = self
            .state
            .change()
            .authority
            .write_owned(&self.project_id, |authority| {
                if authority
                    .change(&self.project_id, &change.id)
                    .map_err(ErrorInput::from)?
                    != *change
                {
                    return Err(
                        "Original Change basis changed during startup reconciliation".into(),
                    );
                }
                authority.update_action(
                    &self.project_id,
                    &self.id,
                    Some(self.revision),
                    now_ms()?,
                    |action| {
                        if action.status != ActionStatus::Active {
                            return Err("Original startup recovery is no longer active".into());
                        }
                        let step = action
                            .steps
                            .iter_mut()
                            .find(|step| step.key == key)
                            .ok_or("Original startup step is missing")?;
                        step.status = ActionStepStatus::Completed;
                        Ok(())
                    },
                )
            })?;
        self.revision = stored.revision;
        self.publish_owned(&stored);
        Ok(stored)
    }

    pub(super) fn settle_startup(
        &mut self,
        result: serde_json::Value,
        revision: u64,
    ) -> Result<(), ScopedError> {
        let action = self
            .current()
            .map_err(|error| ErrorScope::named("errorHandlingFailed").capture(error))?;
        if !matches!(
            action.kind,
            ActionKey::ApproveAndRun | ActionKey::ResumeChange
        ) {
            return Err(ErrorScope::named("errorHandlingFailed")
                .message("Only a Change startup may settle a startup result"));
        }
        let mut summary = action
            .result_summary
            .unwrap_or_else(|| serde_json::json!({}));
        summary["sessionId"] = result["sessionId"].clone();
        if action.kind == ActionKey::ApproveAndRun {
            summary["changeId"] = result["change"]["id"].clone();
            summary["revision"] = revision.into();
            summary["attemptId"] = result["change"]["attemptId"].clone();
            summary["executionCommit"] = summary["startupRequest"]["expectedCommit"].clone();
            summary["outputLocale"] = summary["startupRequest"]["outputLocale"].clone();
            if let (Some(title), Ok(locale)) = (
                result["change"]["title"].as_str(),
                serde_json::from_value::<sdable_core::session_context::OutputLocale>(
                    summary["outputLocale"].clone(),
                ),
            ) {
                summary["humanCommand"] = crate::i18n::change_command_summary(
                    crate::i18n::advance_change_command(locale),
                    title,
                )
                .into();
            }
        }
        summary["startupResult"] = result;
        self.complete(Some(summary), Some(revision))
            .map_err(|error| ErrorScope::named("errorHandlingFailed").capture(error))
    }

    async fn settle_startup_off_worker(
        &mut self,
        result: serde_json::Value,
        revision: u64,
    ) -> Result<(), ScopedError> {
        let state = self.state.retain();
        let id = self.id.clone();
        let project_id = self.project_id.clone();
        let current_revision = self.revision;
        let terminal = self.terminal;
        let continuation = self.continuation.clone();
        let settled =
            crate::control_plane::blocking::run("Managed startup settlement", move || {
                let mut dispatch = TypedActionDispatch {
                    state: state.as_ref(),
                    id,
                    project_id,
                    revision: current_revision,
                    admission: None,
                    terminal,
                    continuation,
                };
                let result = dispatch.settle_startup(result, revision);
                Ok::<_, ErrorInput>((result, dispatch.revision, dispatch.terminal))
            })
            .await;
        match settled {
            Ok((result, revision, terminal)) => {
                self.revision = revision;
                self.terminal = terminal;
                result
            }
            Err(error) => Err(ErrorScope::named("errorHandlingFailed").capture(error)),
        }
    }
    pub(super) fn record_workspace_users(
        &mut self,
        observation: &sdable_core::acceptance::AcceptClosing,
    ) -> Result<(), ErrorInput> {
        let value = serde_json::to_value(observation).map_err(ErrorInput::from)?;
        self.update(|action| {
            let summary = action
                .result_summary
                .get_or_insert_with(|| serde_json::json!({}));
            summary["workspaceUsers"] = value;
        })
    }
    pub(super) fn plan(&mut self, steps: Vec<ActionStep>) -> Result<(), ErrorInput> {
        let result = if steps
            .iter()
            .any(|step| step.status != ActionStepStatus::Pending)
        {
            Err(ErrorInput::from(
                "Managed execution requires an unstarted domain plan",
            ))
        } else {
            self.dependency_plan(steps)
        };
        result.map_err(|error| {
            let mut primary = ErrorScope::named("errorHandlingFailed").capture(error);
            self.observe_failure(&mut primary);
            ErrorInput::from(primary)
        })
    }

    pub(super) fn handoff_turn<T>(
        &mut self,
        register: impl FnOnce(&ActionExecutionId) -> Result<T, ErrorInput>,
    ) -> Result<T, ErrorInput> {
        let value = register(self.id())?;
        self.hand_off_receipt();
        for (key, status) in [
            ("dispatching", ActionStepStatus::Completed),
            ("generating", ActionStepStatus::Active),
        ] {
            if let Err(error) = self.dependency_step(key, status, None) {
                self.state
                    .report(ErrorScope::named("errorHandlingFailed").capture(error));
            }
        }
        Ok(value)
    }
    pub(super) fn diagnostic(&mut self, error: &mut ScopedError) {
        self.observe_diagnostic(error);
    }
    pub(super) fn step<T>(
        &mut self,
        key: &str,
        work: impl FnOnce() -> Result<T, ScopedError>,
    ) -> Result<T, ScopedError> {
        self.start_step(key)?;
        let result = work().map(StepResult::Completed);
        self.settle_step(key, result)
    }
}

impl<'a> TypedActionDispatch<'a> {
    pub(super) fn admit(
        state: &'a RegistryState,
        key: ActionKey,
        project: ProjectId,
        resource: Option<String>,
        actor: ActionActor,
        timeout: Duration,
    ) -> Result<Self, ErrorInput> {
        TypedActionDispatch::begin(state, key, project, resource, actor, timeout)
    }
    pub(super) fn admit_startup(
        state: &'a RegistryState,
        key: ActionKey,
        project: ProjectId,
        change: String,
        command: String,
        request: serde_json::Value,
    ) -> Result<Self, ErrorInput> {
        TypedActionDispatch::begin_bound_in(
            state,
            key,
            project,
            Some(change),
            ActionActor::Human,
            Duration::from_secs(30 * 60),
            None,
            None,
            Some(command),
            Some(serde_json::json!({"startupRequest": request})),
        )
    }
    pub(super) fn admit_turn(
        state: &'a RegistryState,
        project: ProjectId,
        session: String,
        actor: ActionActor,
        timeout: Duration,
    ) -> Result<Self, ErrorInput> {
        let execution = Self::admit(
            state,
            ActionKey::AgentTurn,
            project,
            Some(session),
            actor,
            timeout,
        )?;
        Ok(execution)
    }
    pub(super) fn admit_stop_all(
        state: &'a dyn ActionReceiptContext,
        project: ProjectId,
        command: String,
    ) -> Result<Self, ErrorInput> {
        TypedActionDispatch::begin_bound_in(
            state,
            ActionKey::StopAll,
            project,
            None,
            ActionActor::Human,
            Duration::from_secs(30 * 60),
            None,
            None,
            Some(command),
            None,
        )
    }
}

impl<'a> ManagedExecution<'a> {
    pub(super) fn from_receipt(receipt: TypedActionDispatch<'a>) -> Self {
        let mut owner = Self { receipt };
        owner.receipt.publish_admission();
        owner
    }
}
