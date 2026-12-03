#![cfg(test)]
use super::*;

#[test]
fn initial_dispatch_rechecks_material_and_requester_after_review_registration() {
    use crate::session::{AgentTurnStatus, TurnId};
    let mut f = fixture();
    let previous = f.sessions.clone();
    let requester_turn = TurnId::from("turn:request".to_owned());
    f.sessions
        .begin_turn(
            requester_turn.clone(),
            &f.first.id,
            "model".into(),
            None,
            None,
            None,
            "request".into(),
            "request".into(),
            1,
        )
        .unwrap();
    f.sessions
        .persist_project_delta(
            &f.directory.path().join("project.sqlite3"),
            &f.input.project_id,
            &previous,
        )
        .unwrap();
    let (sessions, reviewer_id) = reviewer(&f, &f.request);
    f.repository
        .admit_evidence_review_session(&f.request, &f.sessions, &sessions, &reviewer_id, &f.input)
        .unwrap();
    let reviewer = sessions.session(&reviewer_id).unwrap();
    let (authority, work) = f
        .repository
        .read_change_fixture(&f.input.project_id, &f.change.id)
        .unwrap();
    assert!(
        AuthorityRepository::review_initial_dispatch_input(
            &reviewer,
            &sessions,
            &authority,
            &work.review_facts(),
            "basis"
        )
        .is_ok()
    );
    assert!(
        AuthorityRepository::review_initial_dispatch_input(
            &reviewer,
            &sessions,
            &authority,
            &work.review_facts(),
            "changed-material"
        )
        .is_err()
    );
    let mut failed = sessions.clone();
    failed
        .finish_turn(
            &requester_turn,
            AgentTurnStatus::Failed,
            None,
            Some("requester failed".into()),
            2,
        )
        .unwrap();
    failed
        .persist_project_delta(
            &f.directory.path().join("project.sqlite3"),
            &f.input.project_id,
            &sessions,
        )
        .unwrap();
    let failed = SessionStore::read_project_snapshot(
        &f.directory.path().join("project.sqlite3"),
        &f.input.project_id,
    )
    .unwrap();
    assert!(
        AuthorityRepository::review_initial_dispatch_input(
            &reviewer,
            &failed,
            &authority,
            &work.review_facts(),
            "basis"
        )
        .is_err()
    );
    let mut completed = sessions.clone();
    completed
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
    let (authority, work) = f
        .repository
        .read_change_fixture(&f.input.project_id, &f.change.id)
        .unwrap();
    assert!(
        AuthorityRepository::review_initial_dispatch_input(
            &reviewer,
            &completed,
            &authority,
            &work.review_facts(),
            "basis"
        )
        .is_ok()
    );
    let failure = crate::error::ErrorScope::named("agentToolFailed").message("dispatch failed");
    f.repository
        .fail_evidence_review_before_first_turn(
            &f.input.project_id,
            &f.change.id,
            &reviewer_id,
            &sessions,
            &failure,
        )
        .unwrap();
    let (authority, work) = f
        .repository
        .read_change_fixture(&f.input.project_id, &f.change.id)
        .unwrap();
    assert!(
        AuthorityRepository::review_initial_dispatch_input(
            &reviewer,
            &sessions,
            &authority,
            &work.review_facts(),
            "basis"
        )
        .is_err()
    );
}
