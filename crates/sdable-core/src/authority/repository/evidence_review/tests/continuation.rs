#![cfg(test)]
use super::*;

fn original_review_intent() -> crate::session::IntentPromptSnapshot {
    crate::session::IntentPromptSnapshot {
        intent: crate::session::AgentIntent::Review,
        configuration_revision: 1,
        prompt: crate::evidence::review::POLICY.into(),
        subagent_model_preference: None,
    }
}

fn admit_later_review(f: &mut Fixture, sessions: &SessionStore) -> SessionStore {
    let request = f
        .repository
        .seed_domains_for_test(
            &f.input.project_id,
            &FixtureSelection::Change(f.change.id.clone()),
            |work| {
                Ok(work
                    .actions
                    .submit_ready_request(
                        &f.request.execution_id,
                        "new-review",
                        &f.second.id,
                        &"new-requester-turn".to_owned().into(),
                        "fix: test ready message",
                        60,
                    )
                    .map_err(ErrorInput::message)?
                    .0)
            },
        )
        .unwrap();
    let mut next = sessions.clone();
    let reviewer = next
        .open_change_session(
            &f.input.project_id,
            f.change.id.clone(),
            vec![],
            Stage::Running,
            f.change.attempt_id.clone(),
            "codex".into(),
            "later-reviewer".into(),
        )
        .unwrap();
    next.bind_intent(&reviewer.id, AgentTrigger::EvidenceReview)
        .unwrap();
    f.repository
        .admit_evidence_review_session(&request, sessions, &next, &reviewer.id, &f.input)
        .unwrap();
    let before_turn = next.clone();
    let turn: crate::session::TurnId = "later-reviewer-turn".to_owned().into();
    next.begin_turn(
        turn.clone(),
        &reviewer.id,
        "model".into(),
        None,
        None,
        Some("requestApproval".into()),
        "later".into(),
        "later".into(),
        61,
    )
    .unwrap();
    next.mark_turn_running(&turn).unwrap();
    next.mark_turn_dispatched(&turn).unwrap();
    next.persist_project_delta(
        &f.directory.path().join("project.sqlite3"),
        &f.input.project_id,
        &before_turn,
    )
    .unwrap();
    next
}

#[test]
fn unknown_execution_requires_explicit_settlement_before_continuation() {
    use crate::session::{
        AgentIntent, AgentTurnOutcome, IntentPromptSnapshot, QueuedMessageInput, TurnId,
    };
    let mut f = fixture();
    let (mut sessions, reviewer_id) = reviewer(&f, &f.request);
    let reviewer = sessions.session(&reviewer_id).unwrap();
    sessions
        .record_model_selection(
            &reviewer_id,
            "model".into(),
            reviewer.revision,
            "model".into(),
            None,
            None,
        )
        .unwrap();
    f.repository
        .admit_evidence_review_session(&f.request, &f.sessions, &sessions, &reviewer_id, &f.input)
        .unwrap();
    let admitted = sessions.clone();
    let initial = TurnId::from("review:unknown".to_owned());
    sessions
        .begin_turn(
            initial.clone(),
            &reviewer_id,
            "model".into(),
            None,
            None,
            Some("requestApproval".into()),
            "initial".into(),
            "initial".into(),
            30,
        )
        .unwrap();
    sessions
        .bind_turn_intent(&initial, original_review_intent())
        .unwrap();
    sessions
        .finish_turn_unknown(&initial, "Host exited after dispatch".into(), 31)
        .unwrap();
    sessions
        .persist_project_delta(
            &f.directory.path().join("project.sqlite3"),
            &f.input.project_id,
            &admitted,
        )
        .unwrap();
    f.repository
        .seed_domains_for_test(
            &f.input.project_id,
            &FixtureSelection::Change(f.change.id.clone()),
            |work| {
                work.actions
                    .finish_submission(
                        &f.request.execution_id,
                        "first",
                        Err("review result unknown".into()),
                        32,
                    )
                    .map_err(ErrorInput::message)?;
                Ok(())
            },
        )
        .unwrap();
    let (authority, work) = f
        .repository
        .read_change_fixture(&f.input.project_id, &f.change.id)
        .unwrap();
    let session = sessions.session(&reviewer_id).unwrap();
    assert_eq!(
        sessions.turn(&initial).unwrap().outcome,
        Some(AgentTurnOutcome::Unknown)
    );
    assert!(
        AuthorityRepository::review_recovery_input(
            &session,
            &sessions,
            &authority,
            &work.review_facts(),
            "basis"
        )
        .is_ok()
    );
    let blocked = AuthorityRepository::review_continuation_input(
        &session,
        &sessions,
        &authority,
        &work.review_facts(),
        "basis",
    )
    .unwrap_err();
    assert!(
        blocked
            .as_error()
            .to_string()
            .contains("explicitly recover it first")
    );
    let mut settled = sessions.clone();
    assert!(settled.settle_unknown_delivery(&reviewer_id).unwrap());
    let queue = settled.message_queue(&reviewer_id).unwrap();
    assert!(!queue.paused);
    assert!(queue.pause_reason.is_some());
    let session = settled.session(&reviewer_id).unwrap();
    assert!(
        AuthorityRepository::review_continuation_input(
            &session,
            &settled,
            &authority,
            &work.review_facts(),
            "basis"
        )
        .is_ok()
    );
    settled
        .persist_project_delta(
            &f.directory.path().join("project.sqlite3"),
            &f.input.project_id,
            &sessions,
        )
        .unwrap();
    let turn = TurnId::from("review:recovered".to_owned());
    let mut continued = settled.clone();
    continued
        .enqueue_review_continuation(
            &reviewer_id,
            turn.clone(),
            QueuedMessageInput {
                image_offsets: Vec::new(),
                intent_snapshot: Some(IntentPromptSnapshot {
                    intent: AgentIntent::Review,
                    configuration_revision: 1,
                    prompt: "review".into(),
                    subagent_model_preference: None,
                }),
                model: "model".into(),
                reasoning_effort: None,
                service_tier: None,
                content: "continue the review".into(),
                images: vec![],
                output_locale: "zh-CN".into(),
                permission_mode: "requestApproval".into(),
            },
        )
        .unwrap();
    continued
        .begin_turn(
            turn.clone(),
            &reviewer_id,
            "model".into(),
            None,
            None,
            Some("requestApproval".into()),
            "recovered".into(),
            "recovered".into(),
            40,
        )
        .unwrap();
    f.repository
        .admit_evidence_review_continuation(&settled, &continued, &reviewer_id, &turn, "basis")
        .unwrap();
    let reopened = SessionStore::read_project_snapshot(
        &f.directory.path().join("project.sqlite3"),
        &f.input.project_id,
    )
    .unwrap();
    assert_eq!(
        reopened.turn(&initial).unwrap().outcome,
        Some(AgentTurnOutcome::Unknown)
    );
    assert!(reopened.turn(&turn).is_some());
    let reopened_session = reopened.session(&reviewer_id).unwrap();
    let (authority, work) = f
        .repository
        .read_change_fixture(&f.input.project_id, &f.change.id)
        .unwrap();
    assert!(
        AuthorityRepository::review_input_for_turn(
            &reopened_session,
            &turn,
            &reopened,
            &authority,
            &work.review_facts(),
            "basis"
        )
        .is_ok()
    );
    let result = crate::evidence::review::ReviewResult {
        codebase: crate::evidence::review::CodebaseVerdict {
            summary: Some("恢复后代码可用".into()),
            approved: true,
            reason: "已检查恢复路径".into(),
        },
        verdicts: vec![],
    };
    let saved = f
        .repository
        .submit_evidence_review_for_turn(
            &reopened_session,
            &turn,
            &reopened,
            f.change.revision,
            |_| Ok("basis".into()),
            result.clone(),
        )
        .unwrap();
    assert_eq!(saved.result.as_ref(), Some(&result));
    assert_eq!(
        saved.ready_request_id.as_deref(),
        Some(f.request.request_id.as_str())
    );
}

#[test]
fn unknown_settlement_rejects_in_flight_delivery_and_active_turn() {
    use crate::session::{QueueMessageState, QueuedMessageInput, TurnId};
    let mut sessions = SessionStore::default();
    let project = ProjectId::from("settle-project".to_string());
    let session = sessions
        .open_global_session(
            &project,
            crate::session::SessionSpace::Changes,
            "codex".into(),
            "settle".into(),
        )
        .unwrap();
    let turn = TurnId::from("settle-turn".to_owned());
    sessions
        .begin_turn(
            turn.clone(),
            &session.id,
            "model".into(),
            None,
            None,
            None,
            "input".into(),
            "event".into(),
            1,
        )
        .unwrap();
    assert!(sessions.settle_unknown_delivery(&session.id).is_err());
    sessions
        .finish_turn_unknown(&turn, "unknown".into(), 2)
        .unwrap();
    sessions
        .enqueue_message(
            &session.id,
            TurnId::from("queued".to_owned()),
            QueuedMessageInput {
                image_offsets: Vec::new(),
                intent_snapshot: None,
                model: "model".into(),
                reasoning_effort: None,
                service_tier: None,
                content: "queued".into(),
                images: vec![],
                output_locale: "zh-CN".into(),
                permission_mode: "requestApproval".into(),
            },
        )
        .unwrap();
    sessions.claim_queued_message(&session.id).unwrap();
    assert!(sessions.settle_unknown_delivery(&session.id).is_err());
    assert_eq!(
        sessions
            .message_queue(&session.id)
            .unwrap()
            .messages
            .first()
            .unwrap()
            .state,
        QueueMessageState::Dispatching
    );
}

#[test]
fn later_review_blocks_an_already_admitted_continuation_from_saving() {
    use crate::session::{
        AgentIntent, AgentTurnStatus, IntentPromptSnapshot, QueuedMessageInput, TurnId,
    };
    let mut f = fixture();
    let (mut sessions, reviewer) = reviewer(&f, &f.request);
    let original = sessions.session(&reviewer).unwrap();
    sessions
        .record_model_selection(
            &reviewer,
            "model".into(),
            original.revision,
            "model".into(),
            None,
            None,
        )
        .unwrap();
    f.repository
        .admit_evidence_review_session(&f.request, &f.sessions, &sessions, &reviewer, &f.input)
        .unwrap();
    let before = sessions.clone();
    let first: TurnId = "initial".to_owned().into();
    sessions
        .begin_turn(
            first.clone(),
            &reviewer,
            "model".into(),
            None,
            None,
            Some("requestApproval".into()),
            "first".into(),
            "first".into(),
            30,
        )
        .unwrap();
    sessions
        .bind_turn_intent(&first, original_review_intent())
        .unwrap();
    sessions
        .finish_turn(
            &first,
            AgentTurnStatus::Failed,
            None,
            Some("failed".into()),
            31,
        )
        .unwrap();
    sessions
        .persist_project_delta(
            &f.directory.path().join("project.sqlite3"),
            &f.input.project_id,
            &before,
        )
        .unwrap();
    let failure = crate::error::ErrorScope::named("agentToolFailed").message("original failure");
    f.repository
        .fail_evidence_review(&f.input.project_id, &f.change.id, &reviewer, &failure)
        .unwrap();
    f.repository
        .seed_domains_for_test(
            &f.input.project_id,
            &FixtureSelection::Change(f.change.id.clone()),
            |work| {
                work.actions
                    .finish_submission(&f.request.execution_id, "first", Err("failed".into()), 32)
                    .map_err(ErrorInput::message)?;
                Ok(())
            },
        )
        .unwrap();
    let turn: TurnId = "continuation".to_owned().into();
    let mut continued = sessions.clone();
    continued
        .enqueue_review_continuation(
            &reviewer,
            turn.clone(),
            QueuedMessageInput {
                image_offsets: Vec::new(),
                intent_snapshot: Some(IntentPromptSnapshot {
                    intent: AgentIntent::Review,
                    configuration_revision: 1,
                    prompt: "review".into(),
                    subagent_model_preference: None,
                }),
                model: "model".into(),
                reasoning_effort: None,
                service_tier: None,
                content: "continue".into(),
                images: vec![],
                output_locale: "zh-CN".into(),
                permission_mode: "requestApproval".into(),
            },
        )
        .unwrap();
    continued
        .begin_turn(
            turn.clone(),
            &reviewer,
            "model".into(),
            None,
            None,
            Some("requestApproval".into()),
            "continuation".into(),
            "continuation".into(),
            40,
        )
        .unwrap();
    f.repository
        .admit_evidence_review_continuation(&sessions, &continued, &reviewer, &turn, "basis")
        .unwrap();
    let after_later_review = admit_later_review(&mut f, &continued);
    let session = after_later_review.session(&reviewer).unwrap();
    let result = crate::evidence::review::ReviewResult {
        codebase: crate::evidence::review::CodebaseVerdict {
            summary: Some("代码可用".into()),
            approved: true,
            reason: "已检查".into(),
        },
        verdicts: vec![],
    };
    let error = f
        .repository
        .submit_evidence_review_for_turn(
            &session,
            &turn,
            &after_later_review,
            f.change.revision,
            |_| Ok("basis".into()),
            result,
        )
        .unwrap_err();
    assert!(error.as_error().to_string().contains("superseded"));
    let (authority, work) = f
        .repository
        .read_change_fixture(&f.input.project_id, &f.change.id)
        .unwrap();
    assert!(
        AuthorityRepository::review_input_for_settlement(
            &session,
            &turn,
            &after_later_review,
            &authority,
            &work.review_facts(),
            "basis"
        )
        .is_err()
    );
    assert!(
        work.evidence
            .review_for_session(&reviewer)
            .unwrap()
            .result
            .is_none()
    );
    assert_eq!(
        work.actions
            .submission_by_id(&f.request.request_id)
            .unwrap()
            .status,
        ReadyRequestStatus::Failed
    );
}

mod source_turn;

#[test]
fn continuation_is_atomic_preserves_failure_and_rejects_old_settlement() {
    use crate::session::{
        AgentIntent, AgentTurnStatus, IntentPromptSnapshot, QueuedMessageInput, TurnId,
    };
    let mut f = fixture();
    let (mut sessions, reviewer_id) = reviewer(&f, &f.request);
    let reviewer = sessions.session(&reviewer_id).unwrap();
    sessions
        .record_model_selection(
            &reviewer_id,
            "model:one".into(),
            reviewer.revision,
            "model".into(),
            None,
            None,
        )
        .unwrap();
    f.repository
        .admit_evidence_review_session(&f.request, &f.sessions, &sessions, &reviewer_id, &f.input)
        .unwrap();
    let initial = TurnId::from("review:initial".to_owned());
    let before_turn = sessions.clone();
    sessions
        .begin_turn(
            initial.clone(),
            &reviewer_id,
            "model".into(),
            None,
            None,
            Some("requestApproval".into()),
            "initial".into(),
            "initial".into(),
            30,
        )
        .unwrap();
    sessions
        .bind_turn_intent(&initial, original_review_intent())
        .unwrap();
    sessions
        .finish_turn(
            &initial,
            AgentTurnStatus::Failed,
            None,
            Some("provider failed".into()),
            31,
        )
        .unwrap();
    sessions
        .persist_project_delta(
            &f.directory.path().join("project.sqlite3"),
            &f.input.project_id,
            &before_turn,
        )
        .unwrap();
    let failure = crate::error::ErrorScope::named("agentToolFailed").message("original failure");
    f.repository
        .fail_evidence_review(&f.input.project_id, &f.change.id, &reviewer_id, &failure)
        .unwrap();
    f.repository
        .seed_domains_for_test(
            &f.input.project_id,
            &FixtureSelection::Change(f.change.id.clone()),
            |work| {
                work.actions
                    .finish_submission(
                        &f.request.execution_id,
                        "first",
                        Err("review failed".into()),
                        32,
                    )
                    .map_err(ErrorInput::message)?;
                Ok(())
            },
        )
        .unwrap();
    let turn = TurnId::from("review:continue".to_owned());
    let mut next = sessions.clone();
    next.enqueue_review_continuation(
        &reviewer_id,
        turn.clone(),
        QueuedMessageInput {
            image_offsets: Vec::new(),
            intent_snapshot: Some(IntentPromptSnapshot {
                intent: AgentIntent::Review,
                configuration_revision: 1,
                prompt: "review".into(),
                subagent_model_preference: None,
            }),
            model: "model".into(),
            reasoning_effort: None,
            service_tier: None,
            content: "continue".into(),
            images: vec![],
            output_locale: "zh-CN".into(),
            permission_mode: "requestApproval".into(),
        },
    )
    .unwrap();
    next.begin_turn(
        turn.clone(),
        &reviewer_id,
        "model".into(),
        None,
        None,
        Some("requestApproval".into()),
        "fingerprint".into(),
        "continue".into(),
        40,
    )
    .unwrap();
    let mut concurrent = sessions.clone();
    let other_turn = TurnId::from("review:concurrent".to_owned());
    let other_input = next
        .message_queue(&reviewer_id)
        .unwrap()
        .messages
        .iter()
        .find(|message| message.turn_id == turn)
        .unwrap()
        .original_input
        .clone();
    concurrent
        .enqueue_review_continuation(&reviewer_id, other_turn.clone(), other_input)
        .unwrap();
    concurrent
        .begin_turn(
            other_turn.clone(),
            &reviewer_id,
            "model".into(),
            None,
            None,
            Some("requestApproval".into()),
            "other fingerprint".into(),
            "other".into(),
            41,
        )
        .unwrap();
    assert!(
        f.repository
            .admit_evidence_review_continuation(
                &sessions,
                &next,
                &reviewer_id,
                &turn,
                "changed-basis"
            )
            .is_err()
    );
    f.repository.configure_test_writer("CREATE TEMP TRIGGER reject_resume BEFORE UPDATE ON work_reviews BEGIN SELECT RAISE(ABORT,'resume fault'); END;").unwrap();
    assert!(
        f.repository
            .admit_evidence_review_continuation(&sessions, &next, &reviewer_id, &turn, "basis")
            .is_err()
    );
    let path = f.directory.path().join("project.sqlite3");
    assert!(
        SessionStore::read_project_snapshot(&path, &f.input.project_id)
            .unwrap()
            .turn(&turn)
            .is_none()
    );
    assert!(
        f.repository
            .read_fixture_domains(
                &f.input.project_id,
                &FixtureSelection::Change(f.change.id.clone())
            )
            .unwrap()
            .evidence
            .review_for_session(&reviewer_id)
            .unwrap()
            .failure
            .is_some()
    );
    f.repository
        .configure_test_writer("DROP TRIGGER reject_resume;")
        .unwrap();
    f.repository
        .admit_evidence_review_continuation(&sessions, &next, &reviewer_id, &turn, "basis")
        .unwrap();
    assert!(
        f.repository
            .admit_evidence_review_continuation(
                &sessions,
                &concurrent,
                &reviewer_id,
                &other_turn,
                "basis"
            )
            .is_err()
    );
    assert!(
        SessionStore::read_project_snapshot(&path, &f.input.project_id)
            .unwrap()
            .turn(&other_turn)
            .is_none()
    );
    assert!(
        f.repository
            .read_fixture_domains(
                &f.input.project_id,
                &FixtureSelection::Change(f.change.id.clone())
            )
            .unwrap()
            .evidence
            .review_for_session(&reviewer_id)
            .unwrap()
            .failure
            .is_none()
    );
    assert!(
        f.repository
            .fail_evidence_review_for_turn(
                &f.input.project_id,
                &f.change.id,
                &reviewer_id,
                &initial,
                &next,
                &failure
            )
            .is_err()
    );
    assert!(
        f.repository
            .admit_evidence_review_continuation(&next, &next, &reviewer_id, &turn, "basis")
            .is_ok()
    );
    let retained: i64 = f.repository.db.query_row("SELECT count(*) FROM change_history_events WHERE payload_json LIKE '%original failure%'", [], |row| row.get(0)).unwrap();
    assert!(retained > 0);
    let result = crate::evidence::review::ReviewResult {
        codebase: crate::evidence::review::CodebaseVerdict {
            summary: Some("发现问题".into()),
            approved: false,
            reason: "存在缺陷".into(),
        },
        verdicts: vec![],
    };
    let session = next.session(&reviewer_id).unwrap();
    assert!(
        f.repository
            .submit_evidence_review_for_turn(
                &session,
                &initial,
                &next,
                f.change.revision,
                |_| Ok("basis".into()),
                result.clone()
            )
            .is_err()
    );
    let saved = f
        .repository
        .submit_evidence_review_for_turn(
            &session,
            &turn,
            &next,
            f.change.revision,
            |_| Ok("basis".into()),
            result.clone(),
        )
        .unwrap();
    assert_eq!(saved.result.as_ref(), Some(&result));
    let mut conflicting = result.clone();
    conflicting.codebase.approved = true;
    assert!(
        f.repository
            .submit_evidence_review_for_turn(
                &session,
                &turn,
                &next,
                f.change.revision,
                |_| Ok("basis".into()),
                conflicting
            )
            .is_err()
    );
    let (authority, work) = f
        .repository
        .read_change_fixture(&f.input.project_id, &f.change.id)
        .unwrap();
    let current = AuthorityRepository::review_input_for_turn(
        &session,
        &turn,
        &next,
        &authority,
        &work.review_facts(),
        "basis",
    )
    .unwrap();
    let mut interrupted = next.clone();
    interrupted
        .finish_turn(
            &turn,
            AgentTurnStatus::Interrupted,
            None,
            Some("stopped".into()),
            50,
        )
        .unwrap();
    assert!(
        AuthorityRepository::review_input_for_settlement(
            &session,
            &turn,
            &interrupted,
            &authority,
            &work.review_facts(),
            "basis"
        )
        .is_err()
    );
    assert_eq!(
        work.completed_review_for_input(&f.change, &current)
            .unwrap()
            .unwrap()
            .session_id,
        reviewer_id
    );
    let with_later = admit_later_review(&mut f, &next);
    let (authority, work) = f
        .repository
        .read_change_fixture(&f.input.project_id, &f.change.id)
        .unwrap();
    assert!(
        AuthorityRepository::review_input_for_settlement(
            &session,
            &turn,
            &with_later,
            &authority,
            &work.review_facts(),
            "basis"
        )
        .is_ok()
    );
    let mut transport_failed = with_later.clone();
    transport_failed
        .finish_turn(
            &turn,
            AgentTurnStatus::Failed,
            None,
            Some("late transport failure".into()),
            70,
        )
        .unwrap();
    assert!(
        AuthorityRepository::review_input_for_settlement(
            &session,
            &turn,
            &transport_failed,
            &authority,
            &work.review_facts(),
            "basis"
        )
        .is_ok()
    );
    assert_eq!(
        work.evidence
            .review_for_session(&reviewer_id)
            .unwrap()
            .result
            .as_ref(),
        Some(&result)
    );
    assert_eq!(
        f.repository
            .read_fixture_domains(&f.input.project_id, &FixtureSelection::Change(f.change.id))
            .unwrap()
            .actions
            .submission_by_id(&f.request.request_id)
            .unwrap()
            .status,
        ReadyRequestStatus::Failed
    );
}
