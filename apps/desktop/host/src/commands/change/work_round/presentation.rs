use super::*;

pub(super) fn projection(
    state: &RegistryState,
    project: &ProjectId,
    change: &sdable_core::authority::ChangeId,
    round_ids: Option<&[String]>,
) -> Result<serde_json::Value, ErrorInput> {
    state.change.authority.read_owned(project, |repo| {
        projection_in(repo, project, change, round_ids)
    })
}

fn projection_in(
    repository: &sdable_core::authority_storage::AuthorityRepository,
    project: &ProjectId,
    change: &sdable_core::authority::ChangeId,
    round_ids: Option<&[String]>,
) -> Result<serde_json::Value, ErrorInput> {
    let projection = repository.work_round_history(project, change, round_ids)?;
    let mut current = None;
    let history: Vec<_> = projection.items.into_iter().map(|item| {
        let round = item.round;
        let submission_status = item.submission.as_ref().map(|submission| match submission.status {
            sdable_core::work_round::SubmissionStatus::Working => "working",
            sdable_core::work_round::SubmissionStatus::Completed => "completed",
            sdable_core::work_round::SubmissionStatus::Failed => "failed",
        });
        if projection.active_round_id.as_ref() == Some(&round.round_id) {
            current = Some(current_round_projection(&round, submission_status));
        }
        serde_json::json!({
            "roundId": round.round_id,
            "ordinal": round.ordinal,
            "workerSessionId": round.worker_session_id,
            "reviewSessionId": round.review_session_id,
            "submissionId": round.submission_id,
            "submissionStatus": submission_status,
            "submissionRequestKey": item.submission.as_ref().map(|submission| &submission.request_key),
            "submissionResultReason": item.submission.as_ref().and_then(|submission| submission.result_reason.as_deref()),
            "submissionCreatedAtMs": item.submission.map(|submission| submission.created_at_ms),
            "outcome": round.outcome.map(|outcome| outcome.as_str()),
            "stopReason": null,
            "reviewApproved": item.review.as_ref().map(|result| result.codebase.approved),
            "reviewReason": item.review.map(|result| result.codebase.summary.unwrap_or(result.codebase.reason)),
            "handoffId": round.handoff_id,
            "handoffReason": item.handoff_reason,
            "handoffDelivered": item.handoff_delivered,
            "createdAtMs": round.created_at_ms,
            "closedAtMs": round.closed_at_ms,
        })
    }).collect();
    Ok(serde_json::json!({
        "round": current,
        "history": history,
    }))
}

pub(super) fn current_round_projection(
    round: &sdable_core::work_round::WorkRound,
    submission_status: Option<&str>,
) -> serde_json::Value {
    serde_json::json!({
        "roundId": round.round_id,
        "ordinal": round.ordinal,
        "role": round.role(),
        "expectedOutcome": round.expected_outcome(),
        "workerSessionId": round.worker_session_id,
        "reviewSessionId": round.review_session_id,
        "submissionId": round.submission_id,
        "submissionStatus": submission_status,
        "outcome": round.outcome.map(|outcome| outcome.as_str()),
        "createdAtMs": round.created_at_ms,
        "closedAtMs": round.closed_at_ms,
    })
}

pub(crate) fn change_operation_activity_in(
    repository: &sdable_core::authority_storage::AuthorityRepository,
    change: &ChangeRecord,
) -> Result<sdable_core::change_runtime::ChangeRuntimeSessions, ErrorInput> {
    use sdable_core::change_runtime::ChangeRuntimeSessions;
    if change.stage != sdable_core::authority::Stage::Running {
        return Ok(ChangeRuntimeSessions::from_activity(false, Vec::new()));
    }
    let mut facts = operation_session_activity(
        repository,
        change,
        sdable_core::session::ChangeSessionRead::Card,
    )?;
    Ok(ChangeRuntimeSessions::from_activity(
        facts.active_sessions.contains_key(&change.id),
        facts
            .pending_interactions
            .remove(&change.id)
            .unwrap_or_default(),
    ))
}

pub(crate) fn has_change_operation_activity_in(
    repository: &sdable_core::authority_storage::AuthorityRepository,
    change: &ChangeRecord,
) -> Result<bool, ErrorInput> {
    Ok(operation_session_activity(
        repository,
        change,
        sdable_core::session::ChangeSessionRead::Stop,
    )?
    .active_sessions
    .contains_key(&change.id))
}

fn operation_session_activity(
    repository: &sdable_core::authority_storage::AuthorityRepository,
    change: &ChangeRecord,
    scope: sdable_core::session::ChangeSessionRead,
) -> Result<sdable_core::session::ChangeSessionFacts, ErrorInput> {
    use sdable_core::session::SessionSummarySource;
    agent_runtime::SessionController::change_activity_source_in(repository, &change.project_id)
        .read_change_activity(&change.project_id, std::slice::from_ref(&change.id), scope)
}

#[cfg(test)]
mod tests;
