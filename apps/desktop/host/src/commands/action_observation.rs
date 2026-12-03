use super::*;
use sdable_core::{
    action::{
        ActionExecution, ActionExecutionId,
        association::{self, AcceptOwnerObservation, ActionApplicability},
    },
    error::{ErrorInput, ErrorScope},
};

fn historical_action_applicability(
    state: &RegistryState,
    action: &ActionExecution,
    projection: &sdable_core::authority::ChangeListProjection,
    progress: Option<&sdable_core::acceptance::AcceptProgress>,
    active: Option<&sdable_core::acceptance::AcceptExecution>,
    receipts: &[sdable_core::authority::EffectReceipt],
    attempt_record: Option<&sdable_core::authority::AttemptRecord>,
    gate_configured: Option<bool>,
    has_sessions: Option<bool>,
    accept_owner: AcceptOwnerObservation,
) -> Result<ActionApplicability, ErrorInput> {
    use sdable_core::action::{ActionKey, association::ActionDecision};
    use sdable_core::change_runtime::{CapabilityDecision, ChangeRuntimeBlocker};
    let attempt_bound = attempt_record
        .map(|attempt| attempt.state == sdable_core::authority::AttemptState::Bound)
        .or_else(|| projection.change.attempt_id.is_none().then_some(false));
    let mut result = association::for_change_observation(
        action,
        projection,
        progress,
        active,
        receipts,
        accept_owner,
        attempt_bound,
        has_sessions,
    );
    if action.project_id != projection.change.project_id
        || action.change_id.as_ref() != Some(&projection.change.id)
    {
        return Ok(result);
    }
    if action.kind == ActionKey::VerifyCandidate {
        if gate_configured == Some(false)
            || attempt_record
                .is_some_and(|attempt| attempt.state != sdable_core::authority::AttemptState::Bound)
        {
            result.current_decision = ActionDecision::Known(CapabilityDecision::NotApplicable);
        }
        return Ok(result);
    }
    if !matches!(
        action.kind,
        ActionKey::StartPreview | ActionKey::StopPreview | ActionKey::PreviewCapture
    ) {
        return Ok(result);
    }
    let Some(attempt) = projection.change.attempt_id.as_ref() else {
        return Ok(result);
    };
    if action.attempt_id.as_ref() != Some(attempt) {
        return Ok(result);
    }
    let Some(record) = attempt_record else {
        return Ok(result);
    };
    if record.id != *attempt {
        return Err("Attempt observation identity changed".into());
    }
    if record.state != sdable_core::authority::AttemptState::Bound {
        result.current_decision = ActionDecision::Known(CapabilityDecision::NotApplicable);
        return Ok(result);
    }
    if !projection.integrity.is_healthy() {
        return Ok(result);
    }
    if matches!(
        action.kind,
        ActionKey::StartPreview | ActionKey::StopPreview
    ) && !sdable_core::change_runtime::preview_scope_allowed(
        &projection.integrity,
        projection.cleanup_progress.is_some(),
        &projection.state,
    ) {
        result.current_decision = ActionDecision::Known(CapabilityDecision::NotApplicable);
        return Ok(result);
    }
    let runtime = state.runtime.snapshot(&action.project_id)?;
    let Some(basis) = runtime.runtime_basis(attempt) else {
        return Ok(result);
    };
    if basis.project_id != action.project_id || basis.change_id != projection.change.id {
        return Err("Attempt runtime basis belongs to another scope".into());
    }
    let operating = state.runtime.lifecycle_active(attempt);
    let decision = match action.kind {
        ActionKey::StartPreview if operating => CapabilityDecision::Busy {
            reason: ChangeRuntimeBlocker::ExecutionInProgress,
        },
        ActionKey::StartPreview => {
            if runtime
                .has_preview_start_targets(&action.project_id, &projection.change.id, attempt)
                .map_err(ErrorInput::source)?
            {
                CapabilityDecision::Allowed
            } else {
                CapabilityDecision::NotApplicable
            }
        }
        ActionKey::StopPreview if operating => CapabilityDecision::Busy {
            reason: ChangeRuntimeBlocker::ExecutionInProgress,
        },
        ActionKey::StopPreview => CapabilityDecision::Allowed,
        ActionKey::PreviewCapture => {
            let Some(service) = action
                .result_summary
                .as_ref()
                .and_then(|value| value.get("serviceId"))
                .and_then(serde_json::Value::as_str)
            else {
                return Ok(result);
            };
            let binding = super::preview_runtime::current_preview_bindings(&runtime, attempt)
                .into_iter()
                .find(|binding| binding.service_id.as_str() == service);
            match binding {
                Some(binding)
                    if binding.state == sdable_core::runtime::ServiceRuntimeState::Ready =>
                {
                    CapabilityDecision::Allowed
                }
                _ => CapabilityDecision::NotApplicable,
            }
        }
        _ => unreachable!(),
    };
    result.current_decision = ActionDecision::Known(decision);
    Ok(result)
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActionObservation {
    action_execution: ActionExecution,
    action_applicability: ActionApplicability,
    observation_revision: u64,
    current_read_diagnostic: Option<serde_json::Value>,
}

#[tauri::command(root = "crate")]
pub async fn get_action_observation(
    app: tauri::AppHandle,
    project_id: String,
    action_id: String,
) -> Result<ActionObservation, crate::response::CommandError> {
    crate::command_error_scope!("get_action_observation", async {
        crate::control_plane::blocking::run("Action observation read", move || {
            let state = app.state::<RegistryState>();
            let project = ProjectId::from(project_id);
            ensure_registered_project(&state, &project)?;
            let id = ActionExecutionId::from(action_id);
            let (mut action, current, observation_revision) =
                state.change.authority.read_owned_ordered(
                    &project,
                    &state.projection_revision,
                    |authority, revision| {
                        let sessions =
                            agent_runtime::SessionController::change_activity_source_in(authority, &project);
                        let (action, current) =
                            authority.observe_historical_action(&project, &id, &sessions)?;
                        Ok((action, current, revision))
                    },
                )?;
            let mut diagnostic = None;
            let capture_diagnostic =
                if action.kind == sdable_core::action::ActionKey::PreviewCapture {
                    crate::control_plane::project_domain_action(&state, &mut action).err()
                } else {
                    None
                };
            let applicability = match current {
                Some(Ok(current)) if current.has_pending_commit => {
                    diagnostic = Some(ErrorInput::from(
                        "Change has an incomplete durable commit; retry its operation to recover",
                    ));
                    association::unreadable(
                        &action,
                        "Change 有未完成的持久提交，无法判断原操作继续资格",
                    )
                }
                Some(Ok(current)) => {
                    if action.kind == sdable_core::action::ActionKey::AcceptChange {
                        if let Some(progress) = &current.accept_progress {
                            action.project_accept_progress(progress);
                        }
                    }
                    let mut owner = AcceptOwnerObservation::Unavailable;
                    let active = if action.kind == sdable_core::action::ActionKey::AcceptChange {
                        match super::acceptance_execution::active(
                            &state,
                            &project,
                            &current.projection.change.id,
                        ) {
                            Ok(active) => {
                                owner = AcceptOwnerObservation::Observed;
                                active
                            }
                            Err(error) => {
                                diagnostic = Some(error);
                                None
                            }
                        }
                    } else {
                        None
                    };
                    let attempt_bound = current
                        .attempt
                        .as_ref()
                        .map(|attempt| attempt.state == sdable_core::authority::AttemptState::Bound)
                        .or_else(|| {
                            current
                                .projection
                                .change
                                .attempt_id
                                .is_none()
                                .then_some(false)
                        });
                    let fallback = || {
                        association::for_change_observation(
                            &action,
                            &current.projection,
                            current.accept_progress.as_ref(),
                            active.as_ref(),
                            &current.effect_receipts,
                            owner,
                            attempt_bound,
                            current.has_sessions,
                        )
                    };
                    match historical_action_applicability(
                        &state,
                        &action,
                        &current.projection,
                        current.accept_progress.as_ref(),
                        active.as_ref(),
                        &current.effect_receipts,
                        current.attempt.as_ref(),
                        current.gate_configured,
                        current.has_sessions,
                        owner,
                    ) {
                        Ok(result) => association::with_committed_results(
                            &action,
                            result,
                            current.selected_gate_result,
                            current.selected_evidence_result,
                        ),
                        Err(error) => {
                            diagnostic = Some(match diagnostic.take() {
                                Some(primary) => ErrorInput::combined(
                                    "Action observation reads failed",
                                    vec![primary, error],
                                ),
                                None => error,
                            });
                            fallback()
                        }
                    }
                }
                Some(Err(error)) => {
                    diagnostic = Some(error);
                    association::unreadable(&action, "Change 当前事实读取失败，请重试")
                }
                None if action.kind == sdable_core::action::ActionKey::StopAll => {
                    match state.execution_registry.lock() {
                        Ok(registry) => association::for_project_stop(
                            &action,
                            registry.project_stop_admission(&project).is_ok(),
                        ),
                        Err(_) => {
                            diagnostic = Some(ErrorInput::from("execution registry lock poisoned"));
                            association::unreadable(
                                &action,
                                "项目执行来源读取失败，无法判断原停止的继续资格",
                            )
                        }
                    }
                }
                None if action.kind == sdable_core::action::ActionKey::IntegratePreview => {
                    match state.change.observe_project_files(&project, &action.id) {
                        Ok((observed_action, pending, error)) => {
                            action = observed_action;
                            let readable = error.is_none();
                            if let Some(error) = error {
                                diagnostic = Some(match diagnostic.take() {
                                    Some(primary) => ErrorInput::combined(
                                        "Action observation reads failed",
                                        vec![primary, error],
                                    ),
                                    None => error,
                                });
                            }
                            association::for_project_files(&action, pending, readable)
                        }
                        Err(error) => {
                            diagnostic = Some(error);
                            association::unreadable(
                                &action,
                                "项目文件效果读取失败，无法判断原集成的继续资格",
                            )
                        }
                    }
                }
                None if action.kind == sdable_core::action::ActionKey::AgentTurn => {
                    match action
                        .session_id
                        .as_ref()
                        .map(|session| state.sessions.read_session(session))
                    {
                        Some(Ok(sessions)) => association::for_session(&action, &sessions),
                        Some(Err(error)) => {
                            diagnostic = Some(error);
                            association::unreadable(&action, "Session 当前事实读取失败，请重试")
                        }
                        None => {
                            diagnostic = Some(ErrorInput::from("Session store lock poisoned"));
                            association::unreadable(&action, "Session 当前事实读取失败，请重试")
                        }
                    }
                }
                None => association::without_change(&action),
            };
            if let Some(error) = capture_diagnostic {
                diagnostic = Some(match diagnostic.take() {
                    Some(primary) => ErrorInput::combined(
                        "Action observation reads failed",
                        vec![primary, error],
                    ),
                    None => error,
                });
            }
            let current_read_diagnostic = diagnostic
                .map(|error| {
                    serde_json::to_value(crate::response::CommandError::Failure(
                        crate::response::transport_error(
                            ErrorScope::named("get_action_observation"),
                            error,
                        ),
                    ))
                })
                .transpose()
                .map_err(ErrorInput::from)?;
            Ok(ActionObservation {
                action_execution: action,
                action_applicability: applicability,
                observation_revision,
                current_read_diagnostic,
            })
        })
        .await
    })
}
