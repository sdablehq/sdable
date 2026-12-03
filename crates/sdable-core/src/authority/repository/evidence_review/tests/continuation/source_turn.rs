#![cfg(test)]
use super::*;

#[test]
fn initial_dispatch_failure_cannot_be_applied_after_a_turn_is_admitted() {
    let mut f = fixture();
    let (mut sessions, reviewer) = reviewer(&f, &f.request);
    f.repository
        .admit_evidence_review_session(&f.request, &f.sessions, &sessions, &reviewer, &f.input)
        .unwrap();
    let failure = crate::error::ErrorScope::named("agentToolFailed").message("dispatch failed");
    f.repository
        .fail_evidence_review_before_first_turn(
            &f.input.project_id,
            &f.change.id,
            &reviewer,
            &sessions,
            &failure,
        )
        .unwrap();
    sessions
        .begin_turn(
            "first-turn".to_owned().into(),
            &reviewer,
            "model".into(),
            None,
            None,
            None,
            "input".into(),
            "event".into(),
            1,
        )
        .unwrap();
    assert!(
        f.repository
            .fail_evidence_review_before_first_turn(
                &f.input.project_id,
                &f.change.id,
                &reviewer,
                &sessions,
                &failure
            )
            .is_err()
    );
}

#[test]
fn completed_requester_turn_admits_original_review_but_failure_does_not() {
    use crate::session::{AgentTurnStatus, TurnId};
    let mut f = fixture();
    let prior = f.sessions.clone();
    let turn = TurnId::from("turn:request".to_owned());
    f.sessions
        .begin_turn(
            turn.clone(),
            &f.first.id,
            "model".into(),
            None,
            None,
            None,
            "input".into(),
            "event".into(),
            1,
        )
        .unwrap();
    f.sessions
        .finish_turn(&turn, AgentTurnStatus::Completed, None, None, 2)
        .unwrap();
    f.sessions
        .persist_project_delta(
            &f.directory.path().join("project.sqlite3"),
            &f.input.project_id,
            &prior,
        )
        .unwrap();
    f.repository
        .seed_domains_for_test(
            &f.input.project_id,
            &FixtureSelection::Change(f.change.id.clone()),
            |work| {
                let action = work
                    .actions
                    .execution(&f.request.execution_id)
                    .unwrap()
                    .clone();
                work.actions
                    .update(&action.id, action.revision, 25, |a| {
                        a.status = ActionStatus::Completed;
                        a.result_reason = Some(
                            crate::action::ActionExecution::DISPATCH_TURN_COMPLETED_REASON.into(),
                        );
                        for step in &mut a.steps {
                            step.status = ActionStepStatus::Completed;
                        }
                    })
                    .map_err(ErrorInput::source)?;
                Ok(())
            },
        )
        .unwrap();
    let (next, reviewer_id) = reviewer(&f, &f.request);
    let mut failed_sessions = prior;
    failed_sessions
        .begin_turn(
            turn.clone(),
            &f.first.id,
            "model".into(),
            None,
            None,
            None,
            "input".into(),
            "event".into(),
            1,
        )
        .unwrap();
    failed_sessions
        .finish_turn(
            &turn,
            AgentTurnStatus::Failed,
            None,
            Some("failed".into()),
            2,
        )
        .unwrap();
    f.repository
        .admit_evidence_review_session(&f.request, &f.sessions, &next, &reviewer_id, &f.input)
        .unwrap();
    let review = next.session(&reviewer_id).unwrap();
    let (authority, work) = f
        .repository
        .read_change_fixture(&f.input.project_id, &f.change.id)
        .unwrap();
    assert!(
        AuthorityRepository::review_input_for_session(
            &review,
            &authority,
            &work.review_facts(),
            "basis"
        )
        .is_ok()
    );
    assert!(review_execution_turn_eligible(
        work.actions.execution(&f.request.execution_id).unwrap(),
        &f.request,
        &f.sessions
    ));
    assert!(!review_execution_turn_eligible(
        work.actions.execution(&f.request.execution_id).unwrap(),
        &f.request,
        &failed_sessions
    ));
    let mut reviewer_sessions = next;
    let review_turn = TurnId::from("review:initial".to_owned());
    reviewer_sessions
        .begin_turn(
            review_turn.clone(),
            &reviewer_id,
            "model".into(),
            None,
            None,
            Some("requestApproval".into()),
            "review input".into(),
            "review event".into(),
            30,
        )
        .unwrap();
    let result = crate::evidence::review::ReviewResult {
        codebase: crate::evidence::review::CodebaseVerdict {
            summary: Some("代码可用".into()),
            approved: true,
            reason: "已检查材料".into(),
        },
        verdicts: vec![],
    };
    assert!(
        f.repository
            .submit_evidence_review_for_turn(
                &review,
                &review_turn,
                &reviewer_sessions,
                f.change.revision,
                |_| Ok("basis".into()),
                result
            )
            .is_ok()
    );
}

#[test]
fn deleted_requester_does_not_block_review_submission_or_consumption() {
    use crate::session::{AgentTurnStatus, TurnId};
    let mut f = fixture();
    let requester_turn = TurnId::from("turn:request".to_owned());
    f.sessions
        .begin_turn(
            requester_turn.clone(),
            &f.first.id,
            "model".into(),
            None,
            None,
            None,
            "input".into(),
            "event".into(),
            1,
        )
        .unwrap();
    f.sessions
        .finish_turn(&requester_turn, AgentTurnStatus::Completed, None, None, 2)
        .unwrap();
    f.repository
        .seed_domains_for_test(
            &f.input.project_id,
            &FixtureSelection::Change(f.change.id.clone()),
            |work| {
                let action = work
                    .actions
                    .execution(&f.request.execution_id)
                    .unwrap()
                    .clone();
                work.actions
                    .update(&action.id, action.revision, 25, |a| {
                        a.status = ActionStatus::Completed;
                        a.result_reason = Some(
                            crate::action::ActionExecution::DISPATCH_TURN_COMPLETED_REASON.into(),
                        );
                        for step in &mut a.steps {
                            step.status = ActionStepStatus::Completed;
                        }
                    })
                    .map_err(ErrorInput::source)?;
                Ok(())
            },
        )
        .unwrap();
    let (mut sessions, reviewer_id) = reviewer(&f, &f.request);
    f.repository
        .admit_evidence_review_session(&f.request, &f.sessions, &sessions, &reviewer_id, &f.input)
        .unwrap();
    let revision = sessions.session(&f.first.id).unwrap().revision;
    sessions
        .delete_session(&f.first.id, "delete-requester".into(), revision)
        .unwrap();
    assert!(sessions.session(&f.first.id).is_none());
    let reviewer_session = sessions.session(&reviewer_id).unwrap();
    let review_turn = TurnId::from("review:initial".to_owned());
    sessions
        .begin_turn(
            review_turn.clone(),
            &reviewer_id,
            "model".into(),
            None,
            None,
            Some("requestApproval".into()),
            "review input".into(),
            "review event".into(),
            30,
        )
        .unwrap();
    let result = crate::evidence::review::ReviewResult {
        codebase: crate::evidence::review::CodebaseVerdict {
            summary: Some("代码可用".into()),
            approved: true,
            reason: "已检查材料".into(),
        },
        verdicts: vec![],
    };
    f.repository
        .submit_evidence_review_for_turn(
            &reviewer_session,
            &review_turn,
            &sessions,
            f.change.revision,
            |_| Ok("basis".into()),
            result,
        )
        .unwrap();
    sessions
        .finish_turn(&review_turn, AgentTurnStatus::Completed, None, None, 40)
        .unwrap();
    let (authority, work) = f
        .repository
        .read_change_fixture(&f.input.project_id, &f.change.id)
        .unwrap();
    AuthorityRepository::review_input_for_settlement(
        &reviewer_session,
        &review_turn,
        &sessions,
        &authority,
        &work.review_facts(),
        "basis",
    )
    .unwrap();
}
