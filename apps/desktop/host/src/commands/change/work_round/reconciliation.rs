use super::*;
use sdable_core::work_round::{SubmissionStatus, WorkRoundSubmission};

pub(in crate::commands) fn advance<'a>(
    app: &'a tauri::AppHandle,
    project: &'a ProjectId,
    change_id: &'a sdable_core::authority::ChangeId,
) -> impl std::future::Future<Output = Result<(), ErrorInput>> + Send + 'a {
    Box::pin(async move {
        let state = app.state::<RegistryState>();
        let facts = state.change.authority.read_owned(project, |repository| {
            repository.with_read_snapshot(|repository| {
                let Some(change) =
                    repository.work_round_advance_candidate(project, change_id, false)?
                else {
                    return Ok(None);
                };
                let round = match repository.current_work_round(project, change_id)? {
                    Some(round) => Some(round),
                    None => repository.latest_work_round(
                        project,
                        change_id,
                        change
                            .attempt_id
                            .as_ref()
                            .ok_or("Running Change has no Attempt")?,
                    )?,
                };
                let submission = round
                    .as_ref()
                    .filter(|round| round.is_open())
                    .and_then(|round| round.submission_id.as_ref())
                    .map(|id| {
                        repository
                            .ready_request_for_change(project, change_id, id)?
                            .ok_or_else(|| ErrorInput::message("Ready submission disappeared"))
                    })
                    .transpose()?;
                Ok(Some((change, round, submission)))
            })
        })?;
        let Some((change, round, submission)) = facts else {
            return Ok(());
        };
        if !automatic_advance_allowed(&state, project, change_id)? {
            return Ok(());
        }
        if crate::commands::work_round::executor_wait::startup_resume_in_flight(
            &state, project, change_id,
        ) {
            return Ok(());
        }
        let Some(round) = round else {
            if change.execution_state != sdable_core::authority::ExecutionState::Active {
                return Ok(());
            }
            return open_new_worker_round(
                app,
                change.clone(),
                &placeholder_round(&change)?,
                "advance",
            )
            .await;
        };
        if !round.is_open() {
            if state
                .sessions
                .has_active_turn(round.worker_session_id.as_str())
            {
                return Ok(());
            }
            if state
                .sessions
                .read_latest_turn_for_session(&round.worker_session_id)?
                .and_then(|store| settlement::newest_turn(&store, &round.worker_session_id))
                .is_some_and(|turn| !turn.status.is_terminal())
            {
                return Ok(());
            }
            return open_new_worker_round(app, change, &round, "resumeAfterHandoff").await;
        }
        if let Some(request) = submission {
            return advance_submission(app, &state, &change, &round, request).await;
        }
        if state
            .sessions
            .has_active_turn(round.worker_session_id.as_str())
        {
            return Ok(());
        }
        let worker = state
            .sessions
            .read_latest_turn_for_session(&round.worker_session_id)?;
        let Some((store, session)) = worker.and_then(|store| {
            let session = store.session(&round.worker_session_id)?;
            Some((store, session))
        }) else {
            return open_new_worker_round(app, change, &round, "workerUnavailable").await;
        };
        match settlement::newest_turn_in_round(&store, &session.id, round.created_at_ms) {
            Some(turn) if turn.status.is_terminal() => {
                if app.state::<WorkRoundAdvances>().is_settling_goal(&turn.id) {
                    return Ok(());
                }
                settlement::settle_worker_without_submission(
                    app,
                    change,
                    round,
                    session,
                    &turn.id,
                    turn.outcome,
                )
                .await
            }
            None => open_new_worker_round(app, change, &round, "advance").await,
            Some(_) => Ok(()),
        }
    })
}

fn advance_submission<'a>(
    app: &'a tauri::AppHandle,
    state: &'a RegistryState,
    change: &'a ChangeRecord,
    round: &'a WorkRound,
    request: WorkRoundSubmission,
) -> impl std::future::Future<Output = Result<(), ErrorInput>> + Send + 'a {
    Box::pin(async move {
        match request.status {
            SubmissionStatus::Working => {
                settlement::dispatch_submitted_ready(app, change, round, request)
            }
            SubmissionStatus::Failed => {
                if !settle_saved_review(app, state, change, &request.request_id, None).await? {
                    settlement::settle_ready_failure(app, change, &request, None)?;
                }
                Ok(())
            }
            SubmissionStatus::Completed => {
                if !settlement::submitted_worker_released(state, change, round, &request)? {
                    return Ok(());
                }
                let result = request
                    .result
                    .ok_or("Completed Ready request has no result")?;
                if result.get("status").and_then(serde_json::Value::as_str) == Some("ready") {
                    return Ok(());
                }
                if settle_saved_review(app, state, change, &request.request_id, Some(result))
                    .await?
                {
                    return Ok(());
                }
                let reason = "readyCommandContinued";
                let fingerprint = format!("{}:{reason}", progress_fingerprint(app, change).await?);
                if no_progress_stop(app, state, change, round, &fingerprint)? {
                    return Ok(());
                }
                close_round(state, change, round, WorkRoundOutcome::Incomplete)?;
                record_handoff(state, change, round, reason, None, None)?;
                open_new_worker_round(app, change.clone(), round, reason).await
            }
        }
    })
}

async fn settle_saved_review(
    app: &tauri::AppHandle,
    state: &RegistryState,
    change: &ChangeRecord,
    request_id: &str,
    continued: Option<serde_json::Value>,
) -> Result<bool, ErrorInput> {
    let review = state
        .change
        .authority
        .read_owned(&change.project_id, |repository| {
            repository.review_for_ready_request(&change.project_id, &change.id, request_id)
        })?;
    let Some(review) = review else {
        return Ok(false);
    };
    let Some(result) = review.result.as_ref() else {
        return Ok(false);
    };
    let approved = result.codebase.approved;
    if approved && let Some(gap) = continued {
        after_review_mechanical_gap(
            app,
            change.clone(),
            Some(&review),
            Some(review.input.material_basis.clone()),
            gap,
        )
        .await?;
        return Ok(true);
    }
    after_review_result(
        app,
        change.clone(),
        Some(&review),
        Some(review.input.material_basis.clone()),
        approved,
        if approved {
            "reviewerResultRecovered"
        } else {
            "reviewRejected"
        },
    )
    .await?;
    Ok(true)
}

fn placeholder_round(change: &ChangeRecord) -> Result<WorkRound, ErrorInput> {
    let attempt = change
        .attempt_id
        .clone()
        .ok_or("Running Change has no Attempt")?;
    Ok(WorkRound::new(
        change.id.clone(),
        attempt,
        0,
        "none".to_string().into(),
        now(),
    ))
}
