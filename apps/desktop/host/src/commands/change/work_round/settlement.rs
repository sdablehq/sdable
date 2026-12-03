use super::*;
use sdable_core::{
    session::{AgentTurn, TurnId},
    work_round::WorkRoundSubmission,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{Arc, Mutex, Weak},
};

#[derive(Default)]
pub(crate) struct WorkRoundAdvances {
    changes: Mutex<
        BTreeMap<(ProjectId, sdable_core::authority::ChangeId), Weak<tokio::sync::Mutex<()>>>,
    >,
    goals: Arc<Mutex<BTreeSet<TurnId>>>,
}

impl WorkRoundAdvances {
    pub(super) fn is_settling_goal(&self, turn: &TurnId) -> bool {
        self.goals.lock().is_ok_and(|goals| goals.contains(turn))
    }
}

pub(in crate::commands) struct GoalSettlement {
    goals: Arc<Mutex<BTreeSet<TurnId>>>,
    turn: TurnId,
}

impl GoalSettlement {
    pub(in crate::commands) fn finish(self, app: tauri::AppHandle, session: SessionId) {
        let turn = self.turn.clone();
        drop(self);
        queue_released_turn(app, session, turn);
    }
}

impl Drop for GoalSettlement {
    fn drop(&mut self) {
        if let Ok(mut goals) = self.goals.lock() {
            goals.remove(&self.turn);
        }
    }
}

pub(in crate::commands) fn own_goal_settlement(
    app: &tauri::AppHandle,
    turn: TurnId,
) -> Result<GoalSettlement, ErrorInput> {
    let goals = app.state::<WorkRoundAdvances>().goals.clone();
    if !goals
        .lock()
        .map_err(|_| "WorkRound goal ownership is unavailable")?
        .insert(turn.clone())
    {
        return Err("This Turn's ImplementChange settlement is already owned".into());
    }
    Ok(GoalSettlement { goals, turn })
}

pub(in crate::commands) async fn lock_change(
    app: &tauri::AppHandle,
    project: &ProjectId,
    change: &sdable_core::authority::ChangeId,
) -> Result<tokio::sync::OwnedMutexGuard<()>, ErrorInput> {
    let lock = {
        let owner = app.state::<WorkRoundAdvances>();
        let mut locks = owner
            .changes
            .lock()
            .map_err(|_| "WorkRound advance ownership is unavailable")?;
        locks.retain(|_, lock| lock.strong_count() > 0);
        let key = (project.clone(), change.clone());
        if let Some(lock) = locks.get(&key).and_then(Weak::upgrade) {
            lock
        } else {
            let lock = Arc::new(tokio::sync::Mutex::new(()));
            locks.insert(key, Arc::downgrade(&lock));
            lock
        }
    };
    Ok(lock.lock_owned().await)
}

pub(crate) fn observe_work_round_release(app: tauri::AppHandle, session: SessionId, turn: TurnId) {
    if app.try_state::<WorkRoundAdvances>().is_none() {
        return;
    }
    queue_released_turn(app, session, turn);
}

fn queue_released_turn(app: tauri::AppHandle, session: SessionId, turn: TurnId) {
    let Ok(supervisor) = crate::control_plane::task_supervisor::supervisor(&app) else {
        return;
    };
    let work = app.clone();
    if let Err(error) = supervisor.submit_reported(
        "work_round_turn_released",
        crate::control_plane::task_supervisor::TaskLifetime::Work,
        async move {
            reconcile_release(&work, &session, &turn)
                .await
                .map_err(|error| {
                    sdable_core::error::ErrorScope::named("agentToolFailed").capture(error)
                })
        },
    ) {
        crate::control_plane::task_supervisor::report(&app, error);
    }
}

pub(in crate::commands) async fn reconcile_release(
    app: &tauri::AppHandle,
    session: &SessionId,
    released: &TurnId,
) -> Result<(), ErrorInput> {
    let state = app.state::<RegistryState>();
    let Some(session) = state
        .sessions
        .read_latest_turn_for_session(session)?
        .and_then(|store| store.session(session))
        .filter(|session| session.parent_session_id.is_none())
    else {
        return Ok(());
    };
    let Some(change) = session.change_id() else {
        return Ok(());
    };
    let _advance = lock_change(app, &session.project_id, change).await?;
    let relevant = state
        .change
        .authority
        .read_owned(&session.project_id, |repository| {
            repository.with_read_snapshot(|repository| {
                let change = repository.change(&session.project_id, change)?;
                if !repository
                    .definition_workspace_revisions(&session.project_id, &change.id)?
                    .is_empty()
                {
                    return Ok(true);
                }
                let Some(attempt) = change
                    .attempt_id
                    .as_ref()
                    .filter(|attempt| session.attempt_id.as_ref() == Some(attempt))
                else {
                    return Ok(false);
                };
                Ok(repository
                    .latest_work_round(&session.project_id, &change.id, attempt)?
                    .is_some_and(|round| round.worker_session_id == session.id))
            })
        })?;
    let _ = released;
    if relevant {
        reconciliation::advance(app, &session.project_id, change).await?;
    }
    Ok(())
}

pub(super) fn newest_turn(
    store: &sdable_core::session::SessionStore,
    session: &SessionId,
) -> Option<AgentTurn> {
    store
        .turns_for_session(session)
        .into_iter()
        .max_by(|a, b| (a.started_at_ms, &a.id).cmp(&(b.started_at_ms, &b.id)))
}

pub(super) fn newest_turn_in_round(
    store: &sdable_core::session::SessionStore,
    session: &SessionId,
    round_created_at_ms: u64,
) -> Option<AgentTurn> {
    newest_turn(store, session).filter(|turn| turn.started_at_ms >= round_created_at_ms)
}

pub(in crate::commands) fn require_worker_turn_admission(
    authority: &crate::control_plane::change::ProjectAuthorityRegistry,
    session: &AgentSession,
    worker_result: bool,
) -> Result<(), ErrorInput> {
    let Some(change) = session.change_id() else {
        return Ok(());
    };
    authority.read_owned(&session.project_id, |repository| {
        let Some(round) = repository
            .current_work_round(&session.project_id, change)?
            .filter(|round| round.worker_session_id == session.id)
        else {
            return Ok(());
        };
        if round.submission_id.is_some() {
            return Err(agents::tool_rejection(
                "This worker already submitted Ready and is handing off the round",
            ));
        }
        if worker_result {
            admission::require_playing(
                repository.read_workflow_control(&session.project_id, change)?,
            )?;
        }
        Ok(())
    })
}

pub(super) fn dispatch_submitted_ready(
    app: &tauri::AppHandle,
    change: &ChangeRecord,
    round: &WorkRound,
    request: WorkRoundSubmission,
) -> Result<(), ErrorInput> {
    let state = app.state::<RegistryState>();
    if !submitted_worker_released(&state, change, round, &request)? {
        return Ok(());
    }
    super::super::ready_request::dispatch_review(app, change.clone(), request)?;
    super::executor_wait::clear_after_dispatch(app, &change.project_id, &change.id);
    Ok(())
}

pub(super) fn submitted_worker_released(
    state: &RegistryState,
    change: &ChangeRecord,
    round: &WorkRound,
    request: &WorkRoundSubmission,
) -> Result<bool, ErrorInput> {
    let worker_turn = request
        .requester_turn_id
        .as_ref()
        .ok_or("Ready requester Turn is missing")?;
    if request.requester_session_id.as_ref() != Some(&round.worker_session_id)
        || request.round_id.as_deref() != Some(&round.round_id)
    {
        return Err("Ready request does not belong to the current worker round".into());
    }
    if state
        .sessions
        .has_active_turn(round.worker_session_id.as_str())
        || !state.sessions.preview_turn_settled(
            &change.project_id,
            &round.worker_session_id,
            worker_turn,
        )?
    {
        return Ok(false);
    }
    Ok(true)
}

pub(in crate::commands) fn change_for_ready_settlement(
    state: &RegistryState,
    previous: &ChangeRecord,
    request: &WorkRoundSubmission,
) -> Result<Option<ChangeRecord>, ErrorInput> {
    state
        .change
        .authority
        .read_owned(&previous.project_id, |repository| {
            let change = repository.change(&previous.project_id, &previous.id)?;
            let round = repository.current_work_round(&previous.project_id, &previous.id)?;
            let owns = change.stage == sdable_core::authority::Stage::Running
                && change.attempt_id == previous.attempt_id
                && round
                    .is_some_and(|round| round.submission_id.as_ref() == Some(&request.request_id))
                && repository
                    .ready_request_for_change(
                        &previous.project_id,
                        &previous.id,
                        &request.request_id,
                    )?
                    .is_some();
            Ok(owns.then_some(change))
        })
}

pub(in crate::commands) fn settle_ready_failure(
    app: &tauri::AppHandle,
    change: &ChangeRecord,
    request: &WorkRoundSubmission,
    failure: Option<sdable_core::error::ScopedError>,
) -> Result<(), ErrorInput> {
    let state = app.state::<RegistryState>();
    let Some(round) = current_worker(&state, &change.project_id, &change.id)?
        .filter(|round| round.submission_id.as_ref() == Some(&request.request_id))
    else {
        return Ok(());
    };
    let handoff = handoff_value(
        &state,
        change,
        &round,
        "readyCommandFailed",
        None,
        None,
        Vec::new(),
    )?;
    state
        .change
        .authority
        .write_owned(&change.project_id, |repository| {
            repository.reject_round_with_handoff(
                &change.project_id,
                &change.id,
                &round.round_id,
                WorkRoundOutcome::Failed,
                handoff,
                failure.map(|error| Err(error.into())),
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
    if workflow_control(&state, &change.project_id, &change.id)?
        .is_some_and(|control| !control.playing)
    {
        state.publish_change_summaries(&change.project_id, std::slice::from_ref(&change.id));
        return Ok(());
    }
    stop_for_blocker(
        app,
        &change.project_id,
        &change.id,
        &round,
        "readyCommandFailed",
    )
}

pub(super) async fn settle_worker_without_submission(
    app: &tauri::AppHandle,
    change: ChangeRecord,
    round: WorkRound,
    session: AgentSession,
    released: &TurnId,
    outcome: Option<AgentTurnOutcome>,
) -> Result<(), ErrorInput> {
    let state = app.state::<RegistryState>();
    let outcome = outcome.unwrap_or(AgentTurnOutcome::Unknown);
    if outcome == AgentTurnOutcome::Completed
        && blocker_decisions::all_decided(&state, &change.project_id, &round)?
    {
        let reason = blocker_decisions::BLOCKERS_DECIDED;
        let handoff = handoff_value(&state, &change, &round, reason, None, None, Vec::new())?;
        state
            .change
            .authority
            .write_owned(&change.project_id, |repository| {
                repository.reject_round_with_handoff(
                    &change.project_id,
                    &change.id,
                    &round.round_id,
                    WorkRoundOutcome::Superseded,
                    handoff,
                    None,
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
        return open_new_worker_round(app, change.clone(), &round, reason).await;
    }
    let resume_command = admission::worker_resume_command(&round);
    if round.worker_resume_count > 0
        && *released != crate::commands::startup_execution::target::turn_id(&resume_command)
    {
        return Ok(());
    }
    let (label, reason) = match outcome {
        AgentTurnOutcome::Completed => ("workerCompletedWithoutCommand", "incomplete"),
        AgentTurnOutcome::Failed => ("workerFailed", "workerUnavailable"),
        AgentTurnOutcome::Interrupted => ("workerInterrupted", "workerInterrupted"),
        AgentTurnOutcome::Unknown => ("workerUnknown", "workerUnknown"),
    };
    let fingerprint = format!("{}:{label}", progress_fingerprint(app, &change).await?);
    match outcome {
        AgentTurnOutcome::Completed => {
            if no_progress_stop(app, &state, &change, &round, &fingerprint)? {
                return Ok(());
            }
            close_round(&state, &change, &round, WorkRoundOutcome::Incomplete)?;
            record_handoff(&state, &change, &round, label, None, None)?;
            open_new_worker_round(app, change.clone(), &round, reason).await
        }
        AgentTurnOutcome::Failed | AgentTurnOutcome::Interrupted | AgentTurnOutcome::Unknown => {
            if round.worker_resume_count < MAX_IN_SESSION_RESUMES {
                if round.progress_fingerprint.as_deref() == Some(fingerprint.as_str())
                    && no_progress_stop(app, &state, &change, &round, &fingerprint)?
                {
                    return Ok(());
                }
                if session.status != sdable_core::session::SessionStatus::Archived {
                    let permission = match execute_permission(&state, &session) {
                        Ok(permission) => permission,
                        Err(error) => {
                            return Err(record_start_failure(app.clone(), change, error).await);
                        }
                    };
                    let since = now();
                    return match dispatch::worker_admission(
                        app.clone(),
                        change.clone(),
                        session,
                        resume_command,
                        permission,
                    )
                    .await
                    {
                        Ok(_) => {
                            super::executor_wait::clear_after_dispatch(
                                app,
                                &change.project_id,
                                &change.id,
                            );
                            Ok(())
                        }
                        Err(error) if admission::is_paused(&error) => Err(error),
                        Err(_)
                            if super::executor_wait::record_worker_wait(
                                &state, &change, since,
                            )? =>
                        {
                            Ok(())
                        }
                        Err(error) => Err(record_start_failure(app.clone(), change, error).await),
                    };
                }
            }
            let round = state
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
            close_round(&state, &change, &round, WorkRoundOutcome::Incomplete)?;
            record_handoff(&state, &change, &round, label, None, None)?;
            open_new_worker_round(app, change.clone(), &round, reason).await
        }
    }
}
