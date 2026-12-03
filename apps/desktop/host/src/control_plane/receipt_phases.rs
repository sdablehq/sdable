use super::*;
use sdable_core::error::{ErrorScope, ScopedError};

#[derive(Clone)]
pub(super) struct ReceiptFacts {
    pub(super) revision: u64,
    pub(super) terminal: bool,
    pub(super) continuation: Option<std::sync::Arc<ReceiptContinuation>>,
}

impl TypedActionDispatch<'_> {
    fn facts(&self) -> ReceiptFacts {
        ReceiptFacts {
            revision: self.revision,
            terminal: self.terminal,
            continuation: self.continuation.clone(),
        }
    }
}

fn record_draft_openspec(action: &mut ActionExecution, check: &sdable_core::checks::CheckItem) {
    let summary = action
        .result_summary
        .get_or_insert_with(|| serde_json::json!({}));
    summary[sdable_core::action::startup::DRAFT_OPENSPEC_CHECK] = serde_json::json!(check);
}

impl TypedActionDispatch<'_> {
    fn finish_draft_preflight_blocked(
        &mut self,
        check: &sdable_core::checks::CheckItem,
    ) -> Result<(), ErrorInput> {
        let mut steps = self.current()?.steps;
        sdable_core::action::progress::observe_fact(
            &mut steps,
            "preflight",
            ActionStepStatus::Completed,
            now_ms()?,
            None,
            None,
            None,
            None,
        )?;
        self.update(|action| {
            action.steps = steps;
            record_draft_openspec(action, check);
            action.cancel();
            action.result_reason = Some("definitionNeedsRevision".into());
        })
    }
}

impl managed_execution::ManagedExecution<'_> {
    pub(in crate::control_plane) async fn receipt_batch<T: Send + 'static>(
        &mut self,
        label: &'static str,
        work: impl FnOnce(&mut TypedActionDispatch<'_>) -> Result<T, ScopedError> + Send + 'static,
    ) -> Result<T, ScopedError> {
        let context = self.receipt.state.retain();
        let project_id = self.receipt.project_id.clone();
        let id = self.receipt.id.clone();
        let facts = self.receipt.facts();
        let (facts, result) = blocking::run(label, move || {
            let mut receipt = TypedActionDispatch {
                state: context.as_ref(),
                project_id,
                id,
                revision: facts.revision,
                admission: None,
                terminal: facts.terminal,
                continuation: facts.continuation,
            };
            let result = work(&mut receipt);
            Ok((receipt.facts(), result))
        })
        .await
        .map_err(|error| ErrorScope::named("errorHandlingFailed").capture(error))?;
        self.receipt.revision = facts.revision;
        self.receipt.terminal = facts.terminal;
        result
    }

    pub(crate) async fn draft_preflight_blocking<T: Send + 'static>(
        &mut self,
        work: impl FnOnce(
            &mut dyn FnMut(sdable_core::checks::CheckItem) -> Result<(), ScopedError>,
        ) -> Result<
            std::ops::ControlFlow<sdable_core::checks::CheckItem, T>,
            ScopedError,
        > + Send
        + 'static,
    ) -> Result<std::ops::ControlFlow<sdable_core::checks::CheckItem, T>, ScopedError> {
        use std::ops::ControlFlow;
        self.receipt_batch("Approve and Run preparation", move |receipt| {
            receipt.start_step("preflight")?;
            match work(&mut |check| {
                receipt
                    .update(|action| record_draft_openspec(action, &check))
                    .map_err(|error| ErrorScope::named("errorHandlingFailed").capture(error))
            }) {
                Ok(ControlFlow::Break(check)) => {
                    receipt
                        .finish_draft_preflight_blocked(&check)
                        .map_err(|error| ErrorScope::named("errorHandlingFailed").capture(error))?;
                    Ok(ControlFlow::Break(check))
                }
                result => receipt.settle_step(
                    "preflight",
                    result.map(managed_execution::StepResult::Completed),
                ),
            }
        })
        .await
    }

    pub(crate) async fn step_blocking<T: Send + 'static>(
        &mut self,
        label: &'static str,
        key: &'static str,
        work: impl FnOnce() -> Result<T, ScopedError> + Send + 'static,
    ) -> Result<T, ScopedError> {
        self.receipt_batch(label, move |receipt| {
            receipt.start_step(key)?;
            let result = work().map(managed_execution::StepResult::Completed);
            receipt.settle_step(key, result)
        })
        .await
    }
}

impl<'state> managed_execution::ManagedExecution<'state> {
    pub(in crate::control_plane) async fn begin_batch(
        state: &'state RegistryState,
        make: impl for<'a> FnOnce(&'a RegistryState) -> Result<TypedActionDispatch<'a>, ErrorInput>
        + Send
        + 'static,
        prepare: impl FnOnce(&mut TypedActionDispatch<'_>) -> Result<(), ErrorInput> + Send + 'static,
    ) -> Result<Self, ErrorInput> {
        let app = state.app_handle.clone();
        let (project_id, id, facts) = blocking::run("Action receipt admission", move || {
            use tauri::Manager;
            let state = app.state::<RegistryState>();
            let mut receipt = make(&state)?;
            receipt.publish_admission();
            if let Err(error) = prepare(&mut receipt) {
                let mut primary = ErrorScope::named("errorHandlingFailed").capture(error);
                receipt.observe_failure(&mut primary);
                return Err(primary.into());
            }
            let facts = receipt.facts();
            Ok((receipt.project_id, receipt.id, facts))
        })
        .await?;
        Ok(Self {
            receipt: TypedActionDispatch {
                state,
                project_id,
                id,
                revision: facts.revision,
                admission: None,
                terminal: facts.terminal,
                continuation: facts.continuation,
            },
        })
    }

    pub(in crate::control_plane) async fn receipt_result<T: Send + 'static, U: Send + 'static>(
        &mut self,
        result: Result<T, ScopedError>,
        primary: Option<ScopedError>,
        settle: impl FnOnce(
            &mut TypedActionDispatch<'_>,
            Result<T, ScopedError>,
            &mut Option<ScopedError>,
        ) -> Result<U, ScopedError>
        + Send
        + 'static,
    ) -> Result<U, ScopedError> {
        let primary = primary.or_else(|| result.as_ref().err().cloned());
        let transport_primary = primary.clone();
        let result = self
            .receipt_batch("Action result settlement", move |receipt| {
                let mut primary = primary;
                settle(receipt, result, &mut primary)
            })
            .await;
        preserve_handling(result, transport_primary)
    }
}
fn preserve_handling<T>(
    result: Result<T, ScopedError>,
    primary: Option<ScopedError>,
) -> Result<T, ScopedError> {
    result.map_err(|handling| match primary {
        Some(mut primary) if primary.error_id() != handling.error_id() => {
            primary.handling_failed(handling);
            primary
        }
        _ => handling,
    })
}

impl managed_execution::ManagedExecution<'_> {
    pub(crate) async fn diagnostic_batch(&mut self, error: ScopedError) -> ScopedError {
        self.receipt_result(Err::<(), _>(error), None, |receipt, mut result, _| {
            if let Err(error) = &mut result {
                receipt.diagnostic(error);
            }
            result
        })
        .await
        .expect_err("diagnostic preserves its original failure")
    }
}

impl<'a> managed_execution::ManagedExecution<'a> {
    pub(crate) async fn begin_startup(
        state: &'a RegistryState,
        key: ActionKey,
        project: ProjectId,
        change: String,
        command: String,
        request: serde_json::Value,
        plan: Vec<ActionStep>,
    ) -> Result<Self, ErrorInput> {
        Self::begin_batch(
            state,
            move |state| {
                TypedActionDispatch::admit_startup(state, key, project, change, command, request)
            },
            move |receipt| receipt.plan(plan),
        )
        .await
    }
    pub(crate) async fn begin_removal_stop_all(
        context: &'a super::RemovalReceiptContext,
        project: ProjectId,
        command: String,
        plan: Vec<ActionStep>,
    ) -> Result<Self, ErrorInput> {
        let retained = context.retain();
        let (project_id, id, facts) =
            blocking::run("Removal action receipt admission", move || {
                let mut receipt =
                    TypedActionDispatch::admit_stop_all(retained.as_ref(), project, command)?;
                receipt.publish_admission();
                if let Err(error) = receipt.plan(plan) {
                    let mut primary = ErrorScope::named("errorHandlingFailed").capture(error);
                    receipt.observe_failure(&mut primary);
                    return Err(primary.into());
                }
                let facts = receipt.facts();
                Ok((receipt.project_id, receipt.id, facts))
            })
            .await?;
        Ok(Self {
            receipt: TypedActionDispatch {
                state: context,
                project_id,
                id,
                revision: facts.revision,
                admission: None,
                terminal: facts.terminal,
                continuation: facts.continuation,
            },
        })
    }
    pub(crate) async fn begin_preview(
        state: &'a RegistryState,
        key: ActionKey,
        project: ProjectId,
        change: String,
        attempt: sdable_core::authority::AttemptId,
        actor: ActionActor,
        timeout: Duration,
    ) -> Result<Self, ErrorInput> {
        Self::begin_batch(
            state,
            move |state| {
                TypedActionDispatch::begin_bound_in(
                    state,
                    key,
                    project,
                    Some(change),
                    actor,
                    timeout,
                    None,
                    Some(attempt),
                    None,
                    None,
                )
            },
            |_| Ok(()),
        )
        .await
    }
    pub(crate) async fn begin_turn(
        state: &'a RegistryState,
        project: ProjectId,
        session: String,
        actor: ActionActor,
        timeout: Duration,
    ) -> Result<Self, ErrorInput> {
        Self::begin_batch(
            state,
            move |state| {
                state.exit_coordinator.admit(|| {
                    TypedActionDispatch::admit_turn(state, project, session, actor, timeout)
                })
            },
            |receipt| receipt.start_step("dispatching").map_err(ErrorInput::from),
        )
        .await
    }
    pub(crate) async fn plan_async(&mut self, plan: Vec<ActionStep>) -> Result<(), ScopedError> {
        self.receipt_batch("Action dependency plan", move |receipt| {
            receipt
                .plan(plan)
                .map_err(|error| ErrorScope::named("errorHandlingFailed").capture(error))
        })
        .await
    }
    pub(crate) async fn prepare_preview<T: Send + 'static>(
        &mut self,
        plan: Vec<ActionStep>,
        work: impl FnOnce() -> Result<T, ScopedError> + Send + 'static,
    ) -> Result<T, ScopedError> {
        self.receipt_batch("Preview preparation", move |receipt| {
            receipt
                .plan(plan)
                .map_err(|error| ErrorScope::named("errorHandlingFailed").capture(error))?;
            receipt.step("preflight", work)
        })
        .await
    }
    pub(crate) async fn record_workspace_users_async(
        &mut self,
        observation: sdable_core::acceptance::AcceptClosing,
    ) -> Result<(), ScopedError> {
        self.receipt_batch("Workspace close observation", move |receipt| {
            receipt
                .record_workspace_users(&observation)
                .map_err(|error| ErrorScope::named("errorHandlingFailed").capture(error))
        })
        .await
    }
    pub(crate) async fn handoff_turn_async<T: Send + 'static>(
        &mut self,
        register: impl FnOnce(&ActionExecutionId) -> Result<T, ErrorInput> + Send + 'static,
    ) -> Result<T, ScopedError> {
        self.receipt_batch("Turn receipt binding", move |receipt| {
            receipt
                .handoff_turn(register)
                .map_err(|error| ErrorScope::named("errorHandlingFailed").capture(error))
        })
        .await
    }
}
