use super::*;
use sdable_core::error::ErrorInput;
use sdable_core::{
    authority::ChangeRecord,
    session::{AgentSession, AgentTurnOutcome, SessionId},
    work_round::{
        MAX_IN_SESSION_RESUMES, RoundHandoff, WorkRound, WorkRoundBlockerScope, WorkRoundOutcome,
        WorkflowControl,
    },
};

pub(crate) const WORK_ROUND_TRIGGER: &str = "workRoundCoordinator";

pub(super) struct CurrentWork {
    pub workflow: Option<WorkflowControl>,
    pub live: bool,
    pub human_wait: bool,
}

pub(crate) fn observe_human_gate(
    state: &RegistryState,
    project: &ProjectId,
    change: &sdable_core::authority::ChangeId,
) {
    crate::commands::orchestration::wake_change(state, project, change);
}

pub(crate) fn card_statuses(
    state: &RegistryState,
    repository: &sdable_core::authority_storage::AuthorityRepository,
    project: &ProjectId,
    changes: &[sdable_core::authority::ChangeId],
) -> Result<
    std::collections::BTreeMap<
        sdable_core::authority::ChangeId,
        sdable_core::work_round::WorkRoundCardStatus,
    >,
    ErrorInput,
> {
    repository.work_round_card_statuses(
        project,
        changes,
        |_| true,
        |session| state.sessions.has_committed_turn_activity(session),
        false,
    )
}

pub(super) fn rail_change_page_in(
    repository: &sdable_core::authority_storage::AuthorityRepository,
    project: &ProjectId,
    cursor: Option<String>,
) -> Result<sdable_core::authority::RailChangePage, ErrorInput> {
    let activity = agent_runtime::SessionController::change_activity_source_in(repository, project);
    repository.query_rail_change_page(project, cursor, &super::change_query::epoch(), &activity)
}

pub(crate) struct CoordinatorRead<'a> {
    sessions: &'a agent_runtime::SessionController,
}

impl<'a> CoordinatorRead<'a> {
    pub(crate) fn new(state: &'a RegistryState) -> Self {
        Self {
            sessions: &state.sessions,
        }
    }

    #[cfg(test)]
    pub(in crate::commands) fn from_test_sessions(
        sessions: &'a agent_runtime::SessionController,
    ) -> Self {
        Self { sessions }
    }

    pub(in crate::commands) fn current_work(
        &self,
        repository: &sdable_core::authority_storage::AuthorityRepository,
        project: &ProjectId,
        change: &sdable_core::authority::ChangeId,
        stage: sdable_core::authority::Stage,
    ) -> Result<CurrentWork, ErrorInput> {
        let workflow = repository.read_workflow_control(project, change)?;
        let human_wait = self.sessions.has_committed_human_gate(project, change)
            || repository
                .human_decision_wait(project, change)?
                .is_waiting();
        let live = if stage != sdable_core::authority::Stage::Running {
            false
        } else if workflow.as_ref().is_none_or(|control| control.playing) {
            true
        } else if let Some(round) = repository.current_work_round(project, change)? {
            repository.has_working_round_submission(project, &round)?
                || self
                    .sessions
                    .has_committed_turn_activity(&round.worker_session_id)
                || round
                    .review_session_id
                    .as_ref()
                    .is_some_and(|session| self.sessions.has_committed_turn_activity(session))
        } else {
            false
        };
        Ok(CurrentWork {
            workflow,
            live,
            human_wait,
        })
    }

    pub(crate) fn change_presentation(
        &self,
        repository: &sdable_core::authority_storage::AuthorityRepository,
        change: &ChangeRecord,
    ) -> Result<sdable_core::change_runtime::ChangeRuntimeSessions, ErrorInput> {
        use sdable_core::change_runtime::ChangeRuntimeSessions;
        if change.stage != sdable_core::authority::Stage::Running {
            return Ok(ChangeRuntimeSessions::from_activity(false, Vec::new()));
        }
        let Some(round) = repository.current_work_round(&change.project_id, &change.id)? else {
            return Ok(ChangeRuntimeSessions::from_activity(false, Vec::new()));
        };
        let role_session = round
            .review_session_id
            .as_ref()
            .unwrap_or(&round.worker_session_id);
        let active = self.sessions.has_committed_turn_activity(role_session);
        let blockers =
            repository.pending_work_round_blocker_ids(&change.project_id, &(&round).into())?;
        Ok(ChangeRuntimeSessions::from_activity(active, blockers))
    }
}

pub(crate) mod admission;
pub(crate) mod blocker_decisions;
mod control;
mod dispatch;
pub(crate) mod executor_wait;
pub(super) use dispatch::{admit_worker, record_dispatch_failure, record_start_failure};
use dispatch::{execute_permission, open_new_worker_round};
mod handoff;
pub(crate) mod observation;
pub(crate) mod playback;
mod presentation;
pub(crate) use presentation::{change_operation_activity_in, has_change_operation_activity_in};
mod reconciliation;
pub(in crate::commands) use reconciliation::advance as reconcile_change;
mod settlement;

#[cfg(feature = "definition-command-test-support")]
pub(in crate::commands) use settlement::reconcile_release;
pub(crate) use settlement::{WorkRoundAdvances, observe_work_round_release};
pub(super) use settlement::{
    change_for_ready_settlement, lock_change, own_goal_settlement, require_worker_turn_admission,
    settle_ready_failure,
};

pub(crate) use control::automatic_advance_allowed;
#[cfg(test)]
pub(crate) use control::pause_project_on_activation;
pub(crate) use control::{
    ReviewerRecovery, WorkRoundActivationFailure, after_reviewer_turn_missing,
    pause_project_on_activation_typed, reviewer_for_change,
};
use control::{
    advance_block_reason, now, progress_fingerprint, review_failure_fingerprint, workflow_control,
};
pub(in crate::commands) use handoff::role_assignment;
use handoff::{handoff_value, record_handoff};

pub(in crate::commands) mod worker_result;

pub(crate) fn current_worker(
    state: &RegistryState,
    project: &ProjectId,
    change: &sdable_core::authority::ChangeId,
) -> Result<Option<WorkRound>, ErrorInput> {
    state.change.authority.read_owned(project, |repository| {
        repository.current_work_round(project, change)
    })
}

pub(super) use control::now as worker_binding_time;

pub(super) fn publish_round_change(
    state: &RegistryState,
    project: &ProjectId,
    change: &sdable_core::authority::ChangeId,
    changed_rounds: &[String],
    bound_session: Option<&SessionId>,
) {
    crate::control_plane::projection_events::emit_work_round_history(
        state,
        project,
        change,
        changed_rounds,
        bound_session,
    );
    observation::wake_work_round_summary(state, project, change);
}

#[cfg(feature = "definition-command-test-support")]
pub(crate) fn ensure_round_for_session(
    state: &RegistryState,
    change: &ChangeRecord,
    session: &AgentSession,
) -> Result<WorkRound, ErrorInput> {
    let attempt = change
        .attempt_id
        .clone()
        .ok_or("Running Change has no Attempt")?;
    let (round, changed_rounds) =
        state
            .change
            .authority
            .write_owned(&change.project_id, |repository| {
                repository.bind_work_round(
                    &change.project_id,
                    &change.id,
                    &attempt,
                    &session.id,
                    now(),
                )
            })?;
    if !changed_rounds.is_empty() {
        publish_round_change(
            state,
            &change.project_id,
            &change.id,
            &changed_rounds,
            Some(&session.id),
        );
    }
    state.publish_change_summaries(&change.project_id, std::slice::from_ref(&change.id));
    Ok(round)
}

fn close_round(
    state: &RegistryState,
    change: &ChangeRecord,
    round: &WorkRound,
    outcome: WorkRoundOutcome,
) -> Result<(), ErrorInput> {
    state
        .change
        .authority
        .write_owned(&change.project_id, |repository| {
            repository.close_work_round(
                &change.project_id,
                &change.id,
                &round.round_id,
                outcome,
                now(),
            )
        })?;
    publish_round_change(
        state,
        &change.project_id,
        &change.id,
        std::slice::from_ref(&round.round_id),
        None,
    );
    Ok(())
}

fn stop_for_blocker(
    app: &tauri::AppHandle,
    project: &ProjectId,
    change: &sdable_core::authority::ChangeId,
    round: &WorkRound,
    reason: &str,
) -> Result<(), ErrorInput> {
    let state = app.state::<RegistryState>();
    let _ = round;
    persist_automatic_pause(&state, project, change, reason)
}

fn persist_automatic_pause(
    state: &RegistryState,
    project: &ProjectId,
    change: &sdable_core::authority::ChangeId,
    reason: &str,
) -> Result<(), ErrorInput> {
    commit_workflow_control(state, project, || {
        WorkflowControl::paused(change.clone(), reason, now())
    })?;
    executor_wait::clear_registration(state, project, change);
    executor_wait::complete_startup_resume(state, project, change);
    state.publish_change_summaries(project, std::slice::from_ref(change));
    observation::wake_work_round_summary(state, project, change);
    Ok(())
}

fn commit_workflow_control(
    state: &RegistryState,
    project: &ProjectId,
    control: impl FnOnce() -> WorkflowControl,
) -> Result<WorkflowControl, ErrorInput> {
    let control = state.change.authority.write_owned(project, |repository| {
        let control = control();
        repository.save_workflow_control(project, &control)?;
        Ok(control)
    })?;
    control_plane::projection_events::emit_work_round_control(state, project, &control);
    Ok(control)
}

fn no_progress_stop(
    app: &tauri::AppHandle,
    state: &RegistryState,
    change: &ChangeRecord,
    round: &WorkRound,
    fingerprint: &str,
) -> Result<bool, ErrorInput> {
    if round.progress_fingerprint.as_deref() != Some(fingerprint) {
        state
            .change
            .authority
            .write_owned(&change.project_id, |repository| {
                repository.record_round_progress(
                    &change.project_id,
                    &change.id,
                    &round.round_id,
                    fingerprint,
                    now(),
                )
            })?;
        return Ok(false);
    }
    close_round(state, change, round, WorkRoundOutcome::Blocked)?;
    record_handoff(state, change, round, "noProgress", None, None)?;
    stop_for_blocker(app, &change.project_id, &change.id, round, "noProgress")?;
    Ok(true)
}

#[cfg(feature = "definition-command-test-support")]
pub(crate) async fn after_review_rejected(
    app: &tauri::AppHandle,
    change: ChangeRecord,
    supplied_review: Option<&sdable_core::evidence::review::EvidenceReview>,
    supplied_basis: Option<String>,
) -> Result<(), ErrorInput> {
    after_review_result(
        app,
        change,
        supplied_review,
        supplied_basis,
        false,
        "reviewRejected",
    )
    .await
}

pub(crate) async fn after_review_mechanical_gap(
    app: &tauri::AppHandle,
    change: ChangeRecord,
    supplied_review: Option<&sdable_core::evidence::review::EvidenceReview>,
    supplied_basis: Option<String>,
    gap: serde_json::Value,
) -> Result<(), ErrorInput> {
    after_review_result_inner(
        app,
        change,
        supplied_review,
        supplied_basis,
        false,
        "mechanicalGap",
        vec![gap],
    )
    .await
}

pub(crate) async fn after_review_result(
    app: &tauri::AppHandle,
    change: ChangeRecord,
    supplied_review: Option<&sdable_core::evidence::review::EvidenceReview>,
    supplied_basis: Option<String>,
    approved: bool,
    reason: &str,
) -> Result<(), ErrorInput> {
    after_review_result_inner(
        app,
        change,
        supplied_review,
        supplied_basis,
        approved,
        reason,
        Vec::new(),
    )
    .await
}

async fn after_review_result_inner(
    app: &tauri::AppHandle,
    change: ChangeRecord,
    supplied_review: Option<&sdable_core::evidence::review::EvidenceReview>,
    supplied_basis: Option<String>,
    approved: bool,
    reason: &str,
    extra_failed_items: Vec<serde_json::Value>,
) -> Result<(), ErrorInput> {
    let state = app.state::<RegistryState>();
    if workflow_control(&state, &change.project_id, &change.id)?
        .is_some_and(|control| !control.playing)
    {
        return Ok(());
    }
    if !automatic_advance_allowed(&state, &change.project_id, &change.id)? {
        return Ok(());
    }
    let Some(round) = current_worker(&state, &change.project_id, &change.id)? else {
        return Ok(());
    };
    let (loaded_review, material_basis) = {
        state
            .change
            .authority
            .read_owned(&change.project_id, |repository| {
                let review = if let Some(id) = round.submission_id.as_deref() {
                    if let Some(submission) =
                        repository.ready_request_for_change(&change.project_id, &change.id, id)?
                    {
                        match repository.review_for_ready_request(
                            &change.project_id,
                            &change.id,
                            &submission.request_id,
                        )? {
                            Some(review) => Some(review),
                            None => round
                                .review_session_id
                                .as_ref()
                                .map(|id| {
                                    repository.review_for_session(
                                        &change.project_id,
                                        &change.id,
                                        id,
                                    )
                                })
                                .transpose()?
                                .flatten(),
                        }
                    } else {
                        None
                    }
                } else {
                    None
                };
                let basis = supplied_basis.clone().or_else(|| {
                    review
                        .as_ref()
                        .map(|review| review.input.material_basis.clone())
                });
                Ok((review, basis))
            })?
    };
    let review = supplied_review.or(loaded_review.as_ref());
    let fingerprint = match review_failure_fingerprint(review, material_basis.as_deref()) {
        Some(fingerprint) => fingerprint,
        None => progress_fingerprint(app, &change).await?,
    };
    if round.progress_fingerprint.as_deref() == Some(fingerprint.as_str()) {
        let handoff = handoff_value(
            &state,
            &change,
            &round,
            "noProgress",
            review,
            material_basis,
            extra_failed_items.clone(),
        )?;
        state
            .change
            .authority
            .write_owned(&change.project_id, |repository| {
                repository.reject_round_with_handoff(
                    &change.project_id,
                    &change.id,
                    &round.round_id,
                    WorkRoundOutcome::Blocked,
                    handoff,
                    Some(Ok(
                        serde_json::json!({"status": "continue", "reason": "noProgress"}),
                    )),
                    now(),
                )
            })?;
        publish_round_change(
            &state,
            &change.project_id,
            &change.id,
            std::slice::from_ref(&round.round_id),
            None,
        );
        return stop_for_blocker(app, &change.project_id, &change.id, &round, "noProgress");
    }
    state
        .change
        .authority
        .write_owned(&change.project_id, |repository| {
            repository.record_round_progress(
                &change.project_id,
                &change.id,
                &round.round_id,
                &fingerprint,
                now(),
            )
        })?;
    let handoff = handoff_value(
        &state,
        &change,
        &round,
        reason,
        review,
        material_basis,
        extra_failed_items,
    )?;
    let outcome = if approved {
        WorkRoundOutcome::Incomplete
    } else {
        WorkRoundOutcome::Rejected
    };
    let settlement_reason = if approved {
        "reviewerResultRecovered"
    } else {
        reason
    };
    let settlement = serde_json::json!({
        "status": "continue",
        "reason": settlement_reason,
        "review": review.map(|review| {
            serde_json::to_value(sdable_core::evidence::review::ReviewReceipt::from(review))
                .unwrap_or_default()
        }),
    });
    state
        .change
        .authority
        .write_owned(&change.project_id, |repository| {
            repository.reject_round_with_handoff(
                &change.project_id,
                &change.id,
                &round.round_id,
                outcome,
                handoff,
                Some(Ok(settlement)),
                now(),
            )
        })?;
    publish_round_change(
        &state,
        &change.project_id,
        &change.id,
        std::slice::from_ref(&round.round_id),
        None,
    );
    let worker_turn_active = state
        .sessions
        .has_active_turn(round.worker_session_id.as_str());
    if worker_turn_active {
        return Ok(());
    }
    open_new_worker_round(app, change.clone(), &round, reason).await
}

#[tauri::command(root = "crate")]
pub async fn get_work_round_control(
    app: tauri::AppHandle,
    project_id: String,
    change_id: String,
) -> Result<WorkflowControl, crate::response::CommandError> {
    crate::command_error_scope!("get_work_round_projection", async {
        control_plane::blocking::run("Read WorkRound control", move || {
            let project = ProjectId::from(project_id);
            let change = sdable_core::authority::ChangeId::from(change_id);
            let state = app.state::<RegistryState>();
            ensure_registered_project(&state, &project)?;
            state.change.authority.read_owned(&project, |repository| {
                let control = repository.read_workflow_control(&project, &change)?;
                match control {
                    Some(control) => Ok(control),
                    None if repository
                        .change_stages(&project, std::slice::from_ref(&change))?
                        .contains_key(&change) =>
                    {
                        Ok(WorkflowControl::playing(change, 0))
                    }
                    None => Err(ErrorInput::from(
                        sdable_core::authority::AuthorityError::ChangeNotFound(change),
                    )),
                }
            })
        })
        .await
    })
}

#[tauri::command(root = "crate")]
pub async fn get_work_round_projection(
    app: tauri::AppHandle,
    project_id: String,
    change_id: String,
    round_ids: Option<Vec<String>>,
) -> Result<serde_json::Value, crate::response::CommandError> {
    crate::command_error_scope!("get_work_round_projection", async {
        control_plane::blocking::run("Read WorkRound history", move || {
            let project = ProjectId::from(project_id);
            let change = sdable_core::authority::ChangeId::from(change_id);
            let state = app.state::<RegistryState>();
            ensure_registered_project(&state, &project)?;
            presentation::projection(&state, &project, &change, round_ids.as_deref())
        })
        .await
    })
}

#[cfg(test)]
mod tests;
