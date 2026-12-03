#![cfg(test)]
use super::*;

#[test]
fn reviewer_turn_registration_obeys_stop_fence_and_persisted_await_run() {
    use crate::commands::evidence_review_submission::test_support::{Fixture, fixture};
    use sdable_core::{change_runtime::ChangeRuntime, session::SessionStore};

    let runtime = |fixture: &Fixture| {
        let (authority, work) = fixture
            .repository
            .read_change_fixture(&fixture.input.project_id, &fixture.input.change_id)
            .unwrap();
        let change = authority
            .changes()
            .find(|change| change.id == fixture.input.change_id)
            .unwrap()
            .clone();
        ChangeRuntime::build(
            change,
            &authority,
            &SessionStore::default(),
            &work.actions,
            &work.evidence,
            &work.candidates,
            &work.gates,
        )
    };
    let mut fixture = fixture();
    let project = fixture.input.project_id.clone();
    let change = fixture.input.change_id.clone();
    let reviewer = fixture.reviewer.clone();
    let sessions = Arc::new(agent_runtime::SessionController::new());
    sessions
        .register(&project, fixture.directory.path().join("project.sqlite3"))
        .unwrap();
    let mut state = RegistrationState {
        exit: Default::default(),
        registry: Default::default(),
        sessions,
        runtime: Some(runtime(&fixture)),
    };
    let before = serde_json::to_vec(&state.sessions.snapshot(&project).unwrap()).unwrap();
    state
        .registry
        .lock()
        .unwrap()
        .begin_change_stop(&project, &change)
        .unwrap();
    assert!(register(&state, &reviewer, "review:fenced").is_err());
    let stopped = fixture
        .repository
        .stop_change(
            &project,
            &change,
            "stop-before-turn".to_string().into(),
            state.runtime.as_ref().unwrap().change.revision,
        )
        .unwrap();
    state.runtime = Some(runtime(&fixture));
    state
        .registry
        .lock()
        .unwrap()
        .finish_change_stop(&project, &change);
    assert!(register(&state, &reviewer, "review:stopped").is_err());
    assert_eq!(state.sessions.active_turn_count(), 0);
    assert_eq!(
        before,
        serde_json::to_vec(&state.sessions.snapshot(&project).unwrap()).unwrap()
    );
    assert!(
        state
            .sessions
            .snapshot(&project)
            .unwrap()
            .turns_for_session(&reviewer.id)
            .is_empty()
    );
    assert!(
        state
            .sessions
            .snapshot(&project)
            .unwrap()
            .anchors_for_session(&reviewer.id)
            .is_empty()
    );

    let mut worker_turn = register(&state, &fixture.worker, "worker:discussion").unwrap();
    worker_turn
        .mark_unknown("test discussion complete".into())
        .unwrap();
    drop(worker_turn);

    fixture
        .repository
        .resume_change(
            &project,
            &change,
            "resume-review".to_string().into(),
            stopped.revision,
        )
        .unwrap();
    state.runtime = Some(runtime(&fixture));
    assert!(register(&state, &reviewer, "review:old-after-resume").is_err());
    let worker = {
        let mut owner = state.sessions.lock(&project).unwrap();
        let mut next = owner.clone();
        let worker = next
            .open_change_session(
                &project,
                change.clone(),
                vec![],
                sdable_core::authority::Stage::Running,
                fixture.input.attempt_id.clone().into(),
                "codex".into(),
                "new-worker".into(),
            )
            .unwrap();
        owner.persist(next).unwrap();
        worker
    };
    let mut requester = register(&state, &worker, "worker:new-ready").unwrap();
    requester.mark_running().unwrap();
    let mut previous = state.sessions.lock(&project).unwrap();
    let mut next = previous.clone();
    let reviewer = next
        .open_change_session(
            &project,
            change.clone(),
            vec![],
            sdable_core::authority::Stage::Running,
            fixture.input.attempt_id.clone().into(),
            "codex".into(),
            "new-reviewer".into(),
        )
        .unwrap();
    let reviewer = next
        .bind_intent(
            &reviewer.id,
            sdable_core::session::AgentTrigger::EvidenceReview,
        )
        .unwrap();
    let request = fixture
        .repository
        .seed_domains_for_test(
            &project,
            &sdable_core::work_storage::FixtureSelection::Change(change.clone()),
            |work| {
                Ok(work
                    .actions
                    .submit_ready_request(
                        &"implementation".to_string().into(),
                        "explicit-after-stop",
                        &worker.id,
                        &"worker:new-ready".to_string().into(),
                        "test: fixture",
                        300,
                    )
                    .map_err(ErrorInput::message)?
                    .0)
            },
        )
        .unwrap();
    fixture
        .repository
        .admit_evidence_review_session(&request, &previous, &next, &reviewer.id, &fixture.input)
        .unwrap();
    previous.adopt_committed(next).unwrap();
    drop(previous);
    {
        let mut owner = state.sessions.lock(&project).unwrap();
        let mut next = owner.clone();
        next.finish_turn(
            requester.turn_id(),
            sdable_core::session::AgentTurnStatus::Completed,
            None,
            None,
            requester.started_at_ms().saturating_add(1),
        )
        .unwrap();
        owner.persist(next).unwrap();
    }
    requester.mark_terminal_persisted_for_test();
    drop(requester);
    state.runtime = Some(runtime(&fixture));
    let mut reviewer_turn = register(&state, &reviewer, "review:resumed").unwrap();
    assert_eq!(state.sessions.active_turn_count(), 1);
    assert_eq!(
        state
            .sessions
            .snapshot(&project)
            .unwrap()
            .turns_for_session(&reviewer.id)
            .len(),
        1
    );
    assert!(
        !state
            .sessions
            .snapshot(&project)
            .unwrap()
            .anchors_for_session(&reviewer.id)
            .is_empty()
    );

    state
        .registry
        .lock()
        .unwrap()
        .begin_change_stop(&project, &change)
        .unwrap();
    fixture
        .repository
        .stop_change(
            &project,
            &change,
            "stop-after-turn".to_string().into(),
            state.runtime.as_ref().unwrap().change.revision,
        )
        .unwrap();
    state
        .sessions
        .signal_sessions(&[reviewer.id.clone()])
        .unwrap();
    assert!(reviewer_turn.cancellation_requested().unwrap());
    reviewer_turn
        .mark_unknown("stopped after admission".into())
        .unwrap();
    drop(reviewer_turn);
    state
        .registry
        .lock()
        .unwrap()
        .finish_change_stop(&project, &change);
    assert_eq!(state.sessions.active_turn_count(), 0);
}
