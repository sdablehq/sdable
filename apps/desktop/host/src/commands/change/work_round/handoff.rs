use super::*;

pub(in crate::commands) fn role_assignment(
    state: &RegistryState,
    session: &AgentSession,
    change: &sdable_core::authority::ChangeId,
    reviewer: bool,
) -> Result<Option<serde_json::Value>, ErrorInput> {
    let attempt = session
        .attempt_id
        .as_ref()
        .ok_or("Assigned Session has no Attempt")?;
    state
        .change
        .authority
        .read_owned(&session.project_id, |repo| {
            repo.round_dispatch_context(&session.project_id, change, attempt, &session.id, reviewer)
        })
}

pub(super) fn handoff_value(
    state: &RegistryState,
    change: &ChangeRecord,
    round: &WorkRound,
    reason: &str,
    review: Option<&sdable_core::evidence::review::EvidenceReview>,
    material_basis: Option<String>,
    extra_failed_items: Vec<serde_json::Value>,
) -> Result<RoundHandoff, ErrorInput> {
    let report = match round.submission_id.as_ref() {
        None => None,
        Some(id) => state
            .change
            .authority
            .read_owned(&change.project_id, |repository| {
                Ok(repository.ready_request_for_change(&change.project_id, &change.id, id)?)
            })?
            .and_then(|submission| submission.work_report),
    };
    let mut failed_items = review
        .and_then(|review| review.result.as_ref())
        .map(|result| {
            result
                .verdicts
                .iter()
                .filter(|verdict| !verdict.approved)
                .map(|verdict| serde_json::to_value(verdict).unwrap_or_default())
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    failed_items.extend(extra_failed_items);
    Ok(RoundHandoff {
        handoff_id: sdable_core::work_round::handoff_identity(&round.round_id),
        round_id: round.round_id.clone(),
        change_id: change.id.clone(),
        attempt_id: round.attempt_id.clone(),
        reason: reason.into(),
        failed_items,
        review: review.map(|review| {
            serde_json::to_value(sdable_core::evidence::review::ReviewReceipt::from(review))
                .unwrap_or_default()
        }),
        previous_work_report: report,
        material_basis,
        delivered: false,
        created_at_ms: now(),
        delivered_at_ms: None,
    })
}

pub(super) fn record_handoff(
    state: &RegistryState,
    change: &ChangeRecord,
    round: &WorkRound,
    reason: &str,
    review: Option<&sdable_core::evidence::review::EvidenceReview>,
    material_basis: Option<String>,
) -> Result<RoundHandoff, ErrorInput> {
    let handoff = handoff_value(
        state,
        change,
        round,
        reason,
        review,
        material_basis,
        Vec::new(),
    )?;
    state
        .change
        .authority
        .write_owned(&change.project_id, |repository| {
            repository.record_round_handoff(&change.project_id, &change.id, handoff.clone())
        })?;
    publish_round_change(
        state,
        &change.project_id,
        &change.id,
        std::slice::from_ref(&handoff.round_id),
        None,
    );
    Ok(handoff)
}
