#![cfg(test)]
use super::*;
use sdable_core::authority::AttemptId;

#[test]
fn full_and_compact_round_projections_share_role_and_expected_outcome() {
    let change = sdable_core::authority::ChangeId::from("change:one".to_string());
    let attempt = AttemptId::from("attempt:one".to_string());
    let worker = SessionId::from("session:worker".to_string());
    let mut round = WorkRound::new(change.clone(), attempt.clone(), 0, worker, 1);

    assert_projections_agree(&change, &attempt, &round);
    round.submission_id = Some("submission:one".to_string());
    assert_projections_agree(&change, &attempt, &round);
    round.review_session_id = Some(SessionId::from("session:reviewer".to_string()));
    assert_projections_agree(&change, &attempt, &round);
    round.close(WorkRoundOutcome::Rejected, 2);
    assert_projections_agree(&change, &attempt, &round);
}

fn assert_projections_agree(
    change: &sdable_core::authority::ChangeId,
    attempt: &AttemptId,
    round: &WorkRound,
) {
    let full = super::presentation::current_round_projection(round, None);
    let summary = sdable_core::work_round::WorkRoundListSummary::project(
        change,
        Some(attempt),
        std::slice::from_ref(round),
        None,
        |_| false,
    )
    .expect("a Change with rounds has a compact summary");
    let compact = summary.round.expect("the current round is projected");
    assert_eq!(full["roundId"], round.round_id);
    assert_eq!(full["role"].as_str(), Some(compact.role.as_str()));
    assert_eq!(
        full["expectedOutcome"].as_str(),
        Some(compact.expected_outcome.as_str())
    );
    assert_eq!(
        full["outcome"].as_str(),
        compact.outcome.map(|outcome| outcome.as_str())
    );
}

#[test]
fn resume_uses_only_the_released_workers_permission() {
    use dispatch::resume_permission;
    let worker = SessionId::from("session:worker".to_string());
    use sdable_core::session::{SessionAnchor, SessionAnchorKind, SessionMessageSource, TurnId};
    let turn = TurnId::from("turn:worker".to_string());
    let mut input = SessionAnchor {
        event_id: "user:turn:worker".into(),
        session_id: worker.clone(),
        sequence: 1,
        turn_id: Some(turn.clone()),
        kind: SessionAnchorKind::HumanCommand,
        source: Some(SessionMessageSource::Sdable),
        provider_turn_id: None,
        interrupted: false,
        replaces_event_id: None,
        active: true,
    };
    let resume = |anchor, mode| resume_permission(&worker, &turn, anchor, mode);
    assert_eq!(
        resume(Some(&input), Some("requestApproval")).unwrap(),
        agents::AgentPermissionMode::RequestApproval
    );
    assert!(resume(Some(&input), None).is_err());
    assert!(resume(Some(&input), Some("invalid")).is_err());
    assert!(resume(None, Some("fullAccess")).is_err());
    input.kind = SessionAnchorKind::UserMessage;
    input.source = Some(SessionMessageSource::Composer);
    assert!(resume_permission(&worker, &turn, Some(&input), Some("fullAccess")).is_err());
}
