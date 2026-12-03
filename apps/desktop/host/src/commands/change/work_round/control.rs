use super::*;
use sdable_core::error::{ErrorScope, ScopedError};
#[cfg(test)]
mod tests;

const WORK_ROUND_RECOVERY_SCOPE: ErrorScope = ErrorScope::named("changeStartupFailed");

#[derive(Debug, Clone)]
pub(crate) struct WorkRoundActivationFailure {
    pub(crate) project_id: ProjectId,
    pub(crate) change_id: Option<sdable_core::authority::ChangeId>,
    pub(crate) work_round_id: Option<String>,
    pub(crate) retry_key: String,
    pub(crate) error: ScopedError,
}

pub(in crate::commands) fn now() -> u64 {
    control_plane::now_ms().unwrap_or(0)
}

pub(super) fn workflow_control(
    state: &RegistryState,
    project: &ProjectId,
    change: &sdable_core::authority::ChangeId,
) -> Result<Option<WorkflowControl>, ErrorInput> {
    state.change.authority.read_owned(project, |repository| {
        repository.read_workflow_control(project, change)
    })
}

pub(super) fn advance_block_reason(
    state: &RegistryState,
    project: &ProjectId,
    change: &sdable_core::authority::ChangeId,
) -> Result<Option<&'static str>, ErrorInput> {
    change_advance_block_reason(&state.change.authority, project, change)
}

fn change_advance_block_reason(
    authority: &crate::control_plane::change::ProjectAuthorityRegistry,
    project: &ProjectId,
    change: &sdable_core::authority::ChangeId,
) -> Result<Option<&'static str>, ErrorInput> {
    authority.read_owned(project, |repository| {
        Ok(repository
            .read_workflow_control(project, change)?
            .filter(|control| control.reason.as_deref() == Some("noProgress"))
            .map(|_| "noProgress"))
    })
}

pub(crate) fn automatic_advance_allowed(
    state: &RegistryState,
    project: &ProjectId,
    change: &sdable_core::authority::ChangeId,
) -> Result<bool, ErrorInput> {
    if !change_automatic_advance_allowed(&state.change.authority, project, change)? {
        return Ok(false);
    }
    let registry = state
        .execution_registry
        .lock()
        .map_err(|_| "execution registry lock poisoned")?;
    Ok(!registry
        .revising_changes
        .contains(&(project.clone(), change.clone())))
}

fn change_automatic_advance_allowed(
    authority: &crate::control_plane::change::ProjectAuthorityRegistry,
    project: &ProjectId,
    change: &sdable_core::authority::ChangeId,
) -> Result<bool, ErrorInput> {
    authority.read_owned(project, |repository| {
        repository.with_read_snapshot(|repository| {
            let record = repository
                .change(project, change)
                .map_err(ErrorInput::from)?;
            let legacy_projection = record
                .definition_revision
                .as_ref()
                .is_some_and(|revision| revision.approved);
            Ok(!legacy_projection
                && !repository
                    .human_decision_wait(project, change)?
                    .is_waiting()
                && repository
                    .read_workflow_control(project, change)?
                    .is_none_or(|control| control.playing))
        })
    })
}

pub(super) async fn progress_fingerprint(
    app: &tauri::AppHandle,
    change: &ChangeRecord,
) -> Result<String, ErrorInput> {
    let app = app.clone();
    let change = change.clone();
    control_plane::blocking::run("WorkRound progress observation", move || {
        Ok(read_progress_fingerprint(
            &app.state::<RegistryState>(),
            &change,
        ))
    })
    .await
}

fn read_progress_fingerprint(state: &RegistryState, change: &ChangeRecord) -> String {
    let material = crate::commands::capture_evidence::basis_for_change(state, change)
        .unwrap_or_else(|_| {
            format!(
                "{}-{}",
                change.workspace.base_head.as_deref().unwrap_or("-"),
                change.workspace.revision
            )
        });
    format!(
        "{}:{}:{}:{}:{}",
        change.revision,
        change.stage as u8,
        change.candidate_basis.as_deref().unwrap_or("-"),
        change
            .attempt_id
            .as_ref()
            .map(|attempt| attempt.as_str())
            .unwrap_or("-"),
        material
    )
}

pub(super) fn review_failure_fingerprint(
    review: Option<&sdable_core::evidence::review::EvidenceReview>,
    material_basis: Option<&str>,
) -> Option<String> {
    let result = review?.result.as_ref()?;
    let failed: Vec<_> = result
        .verdicts
        .iter()
        .filter(|verdict| !verdict.approved)
        .map(|verdict| serde_json::to_value(verdict).unwrap_or_default())
        .collect();
    let value = serde_json::json!({
        "materialBasis": material_basis,
        "codebase": {"approved": result.codebase.approved, "reason": result.codebase.reason},
        "failed": failed,
    });
    Some(format!(
        "{:x}",
        <sha2::Sha256 as sha2::Digest>::digest(serde_json::to_vec(&value).ok()?)
    ))
}

#[cfg(test)]
pub(crate) fn pause_project_on_activation(
    authority: &crate::control_plane::change::ProjectAuthorityRegistry,
    project: &ProjectId,
    lifecycle: &std::sync::Arc<crate::control_plane::project_handle::ProjectLifecycle>,
) -> Result<(), ErrorInput> {
    let failures = pause_project_on_activation_typed(authority, project, lifecycle);
    if failures.is_empty() {
        Ok(())
    } else {
        Err(WorkRoundActivationFailure::combined_errors(failures))
    }
}

pub(crate) fn pause_project_on_activation_typed(
    authority: &crate::control_plane::change::ProjectAuthorityRegistry,
    project: &ProjectId,
    lifecycle: &std::sync::Arc<crate::control_plane::project_handle::ProjectLifecycle>,
) -> Vec<WorkRoundActivationFailure> {
    let mut after = String::new();
    let mut failures = Vec::new();
    loop {
        let ids = match authority.read_owned_recovery(project, lifecycle, |repository| {
            repository
                .running_change_ids_page(project, &after, 200)
                .map_err(ErrorInput::from)
        }) {
            Ok(ids) => ids,
            Err(error) => {
                failures.push(WorkRoundActivationFailure::from_error(project, None, error));
                break;
            }
        };
        if ids.is_empty() {
            break;
        }
        for id in &ids {
            if let Err(error) = authority.write_owned_recovery(project, lifecycle, |repository| {
                repository.save_workflow_control(
                    project,
                    &restart_control(repository.read_workflow_control(project, id)?, id),
                )
            }) {
                failures.push(WorkRoundActivationFailure::from_error(
                    project,
                    Some(id.clone()),
                    error,
                ));
            }
        }
        after = ids.last().expect("nonempty page").as_str().to_owned();
    }
    failures
}

impl WorkRoundActivationFailure {
    pub(crate) fn project_level(project: &ProjectId, error: ErrorInput) -> Self {
        Self::from_error(project, None, error)
    }

    pub(crate) fn executor_wait(project: &ProjectId, error: ErrorInput) -> Self {
        Self {
            project_id: project.clone(),
            change_id: None,
            work_round_id: None,
            retry_key: format!("workRoundExecutorWait:{}", project.as_str()),
            error: WORK_ROUND_RECOVERY_SCOPE.capture(error),
        }
    }

    fn from_error(
        project: &ProjectId,
        change_id: Option<sdable_core::authority::ChangeId>,
        error: ErrorInput,
    ) -> Self {
        let retry_key = change_id.as_ref().map_or_else(
            || format!("workRoundActivationPause:{}", project.as_str()),
            |change| {
                format!(
                    "workRoundActivationPause:{}:change:{}",
                    project.as_str(),
                    change.as_str()
                )
            },
        );
        Self {
            project_id: project.clone(),
            change_id,
            work_round_id: None,
            retry_key,
            error: WORK_ROUND_RECOVERY_SCOPE.capture(error),
        }
    }

    #[cfg(test)]
    fn combined_errors(failures: Vec<Self>) -> ErrorInput {
        ErrorInput::combined(
            "WorkRound activation pause failed",
            failures
                .into_iter()
                .map(|failure| failure.error.into())
                .collect(),
        )
    }
}

fn restart_control(
    current: Option<WorkflowControl>,
    change: &sdable_core::authority::ChangeId,
) -> WorkflowControl {
    current
        .filter(|control| !control.playing)
        .unwrap_or_else(|| WorkflowControl::paused(change.clone(), "hostRestart", now()))
}

pub(crate) enum ReviewerRecovery {
    Recovered(sdable_core::evidence::review::EvidenceReview),
    Paused,
    Waiting,
    Unavailable,
}

pub(crate) async fn after_reviewer_turn_missing(
    app: &tauri::AppHandle,
    change: ChangeRecord,
    session: AgentSession,
) -> Result<ReviewerRecovery, ErrorInput> {
    let state = app.state::<RegistryState>();
    if workflow_control(&state, &change.project_id, &change.id)?
        .is_some_and(|control| !control.playing)
    {
        return Ok(ReviewerRecovery::Paused);
    }
    if !automatic_advance_allowed(&state, &change.project_id, &change.id)? {
        return Ok(ReviewerRecovery::Paused);
    }
    let Some(round) = current_worker(&state, &change.project_id, &change.id)?.filter(|round| {
        round.review_session_id.as_ref() == Some(&session.id)
            && change.attempt_id.as_ref() == Some(&round.attempt_id)
    }) else {
        return Ok(ReviewerRecovery::Unavailable);
    };
    if round.reviewer_resume_count >= MAX_IN_SESSION_RESUMES {
        stop_for_blocker(
            app,
            &change.project_id,
            &change.id,
            &round,
            "reviewerUnavailable",
        )?;
        return Ok(ReviewerRecovery::Unavailable);
    }
    if let Err(error) = super::evidence_review::continue_reviewer(
        app,
        &change,
        &session,
        sdable_core::session_context::OutputLocale::ZhCn,
    )
    .await
    {
        if admission::is_paused(&error) {
            return Ok(ReviewerRecovery::Paused);
        }
        if crate::git::GitMaterialError::material_change(&error).is_some() {
            return Err(error);
        }
        if super::executor_wait::record_review_wait(&state, &change)? {
            return Ok(ReviewerRecovery::Waiting);
        }
        return Err(
            record_dispatch_failure(app.clone(), change, error, "reviewerUnavailable").await,
        );
    }
    let observe_app = app.clone();
    let observe_change = change.clone();
    let observe_session = session.clone();
    let (recovered, paused) =
        control_plane::blocking::run("Reviewer continuation observation", move || {
            let state = observe_app.state::<RegistryState>();
            state
                .change
                .authority
                .read_owned(&observe_change.project_id, |repository| {
                    repository.with_read_snapshot(|repository| {
                        let recovered = repository
                            .review_for_session(
                                &observe_change.project_id,
                                &observe_change.id,
                                &observe_session.id,
                            )?
                            .filter(|review| review.result.is_some());
                        let paused = repository
                            .read_workflow_control(&observe_change.project_id, &observe_change.id)?
                            .is_some_and(|control| !control.playing);
                        Ok((recovered, paused))
                    })
                })
        })
        .await?;
    if recovered.is_none() && !paused {
        stop_for_blocker(
            app,
            &change.project_id,
            &change.id,
            &round,
            "reviewerUnavailable",
        )?;
    }
    Ok(match recovered {
        Some(review) => ReviewerRecovery::Recovered(review),
        None if paused => ReviewerRecovery::Paused,
        None => ReviewerRecovery::Unavailable,
    })
}

pub(crate) fn reviewer_for_change(
    state: &RegistryState,
    project: &ProjectId,
    change: &sdable_core::authority::ChangeId,
) -> Result<Option<AgentSession>, ErrorInput> {
    let Some(reviewer) =
        current_worker(state, project, change)?.and_then(|round| round.review_session_id)
    else {
        return Ok(None);
    };
    Ok(state
        .sessions
        .read_optional_session(&reviewer)?
        .and_then(|store| store.session(&reviewer)))
}
