#![cfg(test)]
use super::*;
use crate::commands::work_round::worker_result::WorkerResultSource;
use crate::commands::{evidence_review_submission::test_support, work_round::admission};
use sdable_core::{
    session::{
        AgentSession, AgentTrigger, SessionEventKind, SessionMessageSource, SessionStore, TurnId,
    },
    work_round::WorkflowControl,
};
use std::sync::mpsc::{Receiver, Sender};

struct State {
    inner: RegistrationState,
    owner: Arc<crate::control_plane::change::ChangeController>,
    checked: Option<Sender<()>>,
    release: Mutex<Option<Receiver<()>>>,
}
impl AgentTurnRegistrationState for State {
    fn require_turn_admission(
        &self,
        session: &AgentSession,
        worker_source: Option<&WorkerResultSource>,
    ) -> Result<(), ErrorInput> {
        crate::commands::work_round::require_worker_turn_admission(
            &self.owner.authority,
            session,
            worker_source.is_some(),
        )
    }

    fn intent_snapshot(
        &self,
        session: &AgentSession,
    ) -> Result<Option<sdable_core::session::IntentPromptSnapshot>, ErrorInput> {
        Ok(
            (session.trigger == Some(AgentTrigger::EvidenceReview)).then(|| {
                sdable_core::session::IntentPromptSnapshot {
                    intent: sdable_core::session::AgentIntent::Review,
                    configuration_revision: 1,
                    prompt: sdable_core::evidence::review::POLICY.into(),
                    subagent_model_preference: None,
                }
            }),
        )
    }
    fn admit_automatic_turn(
        &self,
        session: &AgentSession,
        turn: &TurnId,
        previous: &SessionStore,
        next: &SessionStore,
        worker_basis: Option<sdable_core::work_round::WorkerTurnBasis<'_>>,
    ) -> Result<(), ErrorInput> {
        self.owner
            .authority
            .write_owned(&session.project_id, |repository| {
                admission::commit_turn(repository, session, turn, previous, next, worker_basis)
                    .map(|_| ())
            })
    }
    fn workflow_control(
        &self,
        session: &AgentSession,
    ) -> Result<Option<WorkflowControl>, ErrorInput> {
        self.owner
            .authority
            .read_owned(&session.project_id, |repository| {
                repository.read_workflow_control(&session.project_id, session.change_id().unwrap())
            })
    }
    fn exit(&self) -> &crate::control_plane::exit::ExitCoordinator {
        self.inner.exit()
    }
    fn registry(&self) -> &Mutex<ExecutionRegistry> {
        self.inner.registry()
    }
    fn sessions(&self) -> &Arc<agent_runtime::SessionController> {
        self.inner.sessions()
    }
    fn runtime(
        &self,
        session: &AgentSession,
    ) -> Result<Option<sdable_core::change_runtime::ChangeRuntime>, ErrorInput> {
        self.inner.runtime(session)
    }
    fn require_workspace_writer(&self, _: &std::path::Path) -> Result<(), ErrorInput> {
        if let Some(checked) = &self.checked {
            checked.send(()).unwrap();
            self.release
                .lock()
                .unwrap()
                .take()
                .unwrap()
                .recv_timeout(Duration::from_secs(5))
                .unwrap();
        }
        Ok(())
    }
}
fn fixture() -> (test_support::Fixture, State, AgentSession) {
    let mut f = test_support::fixture();
    let project = &f.input.project_id;
    let path = f.directory.path().join("project.sqlite3");
    let previous = SessionStore::read_project_snapshot(&path, project).unwrap();
    let mut next = previous.clone();
    next.record_model_selection(
        &f.reviewer.id,
        "select-review-model".into(),
        f.reviewer.revision,
        "model".into(),
        None,
        None,
    )
    .unwrap();
    f.reviewer = next.session(&f.reviewer.id).unwrap();
    let worker = next
        .open_change_session(
            project,
            f.input.change_id.clone(),
            vec![],
            sdable_core::authority::Stage::Running,
            Some(f.input.attempt_id.clone()),
            "codex".into(),
            "automatic-worker".into(),
        )
        .unwrap();
    let worker = next.bind_intent(&worker.id, AgentTrigger::Run).unwrap();
    next.finish_turn(
        &TurnId::from("worker-turn".to_string()),
        sdable_core::session::AgentTurnStatus::Completed,
        None,
        None,
        200,
    )
    .unwrap();
    next.persist_project_delta(&path, project, &previous)
        .unwrap();
    let owner = Arc::new(crate::control_plane::change::ChangeController::new(
        crate::control_plane::behavior::BehaviorController::new(
            crate::config_store::principle_fixture(&f.directory.path().join("principles.json")),
            f.directory.path().join("principles.json"),
            None,
        ),
    ));
    std::fs::create_dir_all(f.directory.path().join("resources")).unwrap();
    owner
        .register(
            project.clone(),
            sdable_core::authority_storage::AuthorityRepository::open_project(&path, project)
                .unwrap(),
            f.directory.path().join("resources"),
        )
        .unwrap();
    owner
        .authority
        .write_owned(project, |repository| {
            repository.save_workflow_control(
                project,
                &WorkflowControl::playing(f.input.change_id.clone(), 201),
            )
        })
        .unwrap();
    let sessions = Arc::new(agent_runtime::SessionController::new());
    sessions.register(project, path).unwrap();
    let (authority, work) = f
        .repository
        .read_change_fixture(project, &f.input.change_id)
        .unwrap();
    let runtime = sdable_core::change_runtime::ChangeRuntime::build(
        f.repository.change(project, &f.input.change_id).unwrap(),
        &authority,
        &next,
        &work.actions,
        &work.evidence,
        &work.candidates,
        &work.gates,
    );
    (
        f,
        State {
            inner: RegistrationState {
                exit: Default::default(),
                registry: Default::default(),
                sessions,
                runtime: Some(runtime),
            },
            owner,
            checked: None,
            release: Mutex::new(None),
        },
        worker,
    )
}
fn automatic(
    state: &State,
    session: &AgentSession,
    id: &str,
) -> Result<agent_runtime::SessionTurnGuard, ErrorInput> {
    register_notice(state, session, id, None)
}

fn register_notice(
    state: &State,
    session: &AgentSession,
    id: &str,
    worker_source: Option<&WorkerResultSource>,
) -> Result<agent_runtime::SessionTurnGuard, ErrorInput> {
    let (cancel, _) = mpsc::channel();
    command_support::register_active_agent_turn(
        state,
        id.into(),
        id.to_string().into(),
        id.into(),
        session,
        &agents::AgentModelSelection {
            model: "model".into(),
            reasoning_effort: None,
            service_tier: None,
        },
        agents::AgentPermissionMode::RequestApproval,
        Some(sdable_core::session::SessionEvent {
            image_offsets: Vec::new(),
            event_id: format!("user:{id}"),
            sequence: 0,
            kind: SessionEventKind::SystemNotice,
            source: Some(if worker_source.is_some() {
                SessionMessageSource::Delegated
            } else {
                SessionMessageSource::Sdable
            }),
            content: "Host automatic input".into(),
            images: vec![],
            parts: vec![],
            provider_turn_id: None,
            provider_turns: vec![],
            provider_duration_ms: None,
            interrupted: false,
            replaces_event_id: None,
        }),
        format!("assistant:{id}"),
        cancel,
        &std::env::temp_dir(),
        None,
        None,
        None,
        None,
        worker_source,
    )
}

#[test]
fn paused_worker_result_is_admitted_only_after_play() {
    use sdable_core::session::{AgentTurnStatus, SessionAnchorKind, initial_delegated_turn_id};
    let (f, state, worker) = fixture();
    let session = &worker.id;
    let project = &f.input.project_id;
    let change = &f.input.change_id;
    state
        .owner
        .authority
        .write_owned(project, |repo| {
            repo.ensure_work_round(project, change, &f.input.attempt_id, session, 210)?;
            Ok(())
        })
        .unwrap();
    let parent_turn: TurnId = "worker:delegated".to_owned().into();
    let mut owner = state.sessions().lock(project).unwrap();
    let mut next = owner.clone();
    let turn = next
        .begin_turn(
            parent_turn.clone(),
            session,
            "model".into(),
            None,
            None,
            Some("requestApproval".into()),
            "source".into(),
            "assistant:source".into(),
            211,
        )
        .unwrap();
    next.admit_human_anchor(
        session,
        &parent_turn,
        "user:worker:delegated",
        SessionAnchorKind::UserMessage,
        SessionMessageSource::Composer,
        "delegate",
    )
    .unwrap();
    next.mark_turn_running(&parent_turn).unwrap();
    let child = next
        .admit_delegated_session(
            session,
            &parent_turn,
            "create",
            "work",
            "codex",
            "model",
            None,
            None,
        )
        .unwrap()
        .session;
    owner.persist(next).unwrap();
    drop(owner);
    admission::pause(
        &state.inner.registry,
        &state.owner.authority,
        project,
        change,
    )
    .unwrap();
    let child_turn = initial_delegated_turn_id(&child.id);
    let mut owner = state.sessions().lock(project).unwrap();
    let mut next = owner.clone();
    next.finish_turn(&parent_turn, AgentTurnStatus::Completed, None, None, 212)
        .unwrap();
    next.mark_delegation_start_failed(&child.id, "launch failed".into())
        .unwrap();
    next.record_delegated_result(
        session,
        &parent_turn,
        &child.id,
        &child_turn,
        "child result",
    )
    .unwrap();
    owner.persist(next).unwrap();
    drop(owner);
    let result = TurnId::from(format!("subagent-result:{}", child_turn.as_str()));
    let source = WorkerResultSource::for_parent(&worker, &turn).unwrap();
    let attempt = || register_notice(&state, &worker, result.as_str(), Some(&source));
    let error = attempt()
        .err()
        .expect("paused worker admitted a child result");
    assert!(admission::is_paused(&error), "{error:?}");
    let snapshot = state.sessions().read(project).unwrap();
    assert!(snapshot.turn(&result).is_none());
    assert_eq!(
        snapshot
            .parent_delivery(&result)
            .unwrap()
            .content
            .as_deref(),
        Some("child result")
    );
    state
        .owner
        .authority
        .write_owned(project, |repo| {
            repo.save_workflow_control(project, &WorkflowControl::playing(change.clone(), 213))
        })
        .unwrap();
    let mut resumed = attempt().unwrap();
    assert_eq!(resumed.turn_id(), &result);
    resumed.mark_unknown("test complete".into()).unwrap();
}

#[test]
fn pause_committed_during_preparation_rejects_worker_and_reviewer_but_allows_human_input() {
    let (f, state, worker) = fixture();
    let state = Arc::new(state);
    let (prepared, ready) = mpsc::channel();
    let (release, resume) = mpsc::channel();
    let thread_state = state.clone();
    let thread_worker = worker.clone();
    let pending = std::thread::spawn(move || {
        prepared.send(()).unwrap();
        resume.recv_timeout(Duration::from_secs(5)).unwrap();
        automatic(&thread_state, &thread_worker, "automatic:after-pause").map(|_| ())
    });
    ready.recv_timeout(Duration::from_secs(5)).unwrap();
    let control = admission::pause(
        &state.inner.registry,
        &state.owner.authority,
        &f.input.project_id,
        &f.input.change_id,
    )
    .unwrap();
    release.send(()).unwrap();
    let error = pending.join().unwrap().unwrap_err();
    assert!(admission::is_paused(&error));
    let reviewer_error = automatic(&state, &f.reviewer, "review:after-pause")
        .err()
        .unwrap();
    assert!(admission::is_paused(&reviewer_error));
    let snapshot = state.sessions().read(&f.input.project_id).unwrap();
    assert!(
        snapshot
            .turn(&TurnId::from("automatic:after-pause".to_string()))
            .is_none()
    );
    assert!(
        snapshot
            .turn(&TurnId::from("review:after-pause".to_string()))
            .is_none()
    );
    assert_eq!(state.sessions().active_turn_count(), 0);
    let mut human = register_in(
        state.as_ref(),
        &worker,
        "human:while-paused",
        &std::env::temp_dir(),
    )
    .unwrap();
    human
        .mark_unknown("isolated observation complete".into())
        .unwrap();
    drop(human);
    assert_eq!(state.workflow_control(&worker).unwrap(), Some(control));
    state
        .owner
        .authority
        .write_owned(&f.input.project_id, |repository| {
            repository.save_workflow_control(
                &f.input.project_id,
                &WorkflowControl::playing(f.input.change_id.clone(), 300),
            )
        })
        .unwrap();
    let mut resumed = automatic(&state, &worker, "automatic:after-play").unwrap();
    resumed
        .mark_unknown("isolated observation complete".into())
        .unwrap();
}

#[test]
fn pause_waits_for_final_registration_and_keeps_the_already_admitted_turn() {
    let (f, mut state, worker) = fixture();
    let (checked, entered) = mpsc::channel();
    let (release, proceed) = mpsc::channel();
    state.checked = Some(checked);
    state.release = Mutex::new(Some(proceed));
    let state = Arc::new(state);
    let thread_state = state.clone();
    let thread_worker = worker.clone();
    let registration = std::thread::spawn(move || {
        automatic(&thread_state, &thread_worker, "automatic:before-pause")
    });
    entered.recv_timeout(Duration::from_secs(5)).unwrap();
    let pause_state = state.clone();
    let project = f.input.project_id.clone();
    let change = f.input.change_id.clone();
    let (paused, received) = mpsc::channel();
    let pause = std::thread::spawn(move || {
        let result = admission::pause(
            &pause_state.inner.registry,
            &pause_state.owner.authority,
            &project,
            &change,
        );
        paused.send(()).unwrap();
        result
    });
    let was_waiting = received.recv_timeout(Duration::from_millis(100)).is_err();
    release.send(()).unwrap();
    let mut guard = registration.join().unwrap().unwrap();
    pause.join().unwrap().unwrap();
    assert!(was_waiting, "pause must share the final registration lock");
    assert_eq!(state.sessions().active_turn_count(), 1);
    let turn = state
        .sessions()
        .read(&f.input.project_id)
        .unwrap()
        .turn(&TurnId::from("automatic:before-pause".to_string()))
        .unwrap();
    assert!(!turn.status.is_terminal());
    guard
        .mark_unknown("already admitted Turn may settle after pause".into())
        .unwrap();
    drop(guard);
    assert_eq!(state.sessions().active_turn_count(), 0);
    assert!(!state.workflow_control(&worker).unwrap().unwrap().playing);
}

#[test]
fn automatic_provenance_includes_original_workers_and_excludes_human_and_delegated_input() {
    let (f, _state, mut worker) = fixture();
    let mut event = sdable_core::session::SessionEvent {
        image_offsets: Vec::new(),
        event_id: "input".into(),
        sequence: 0,
        kind: SessionEventKind::SystemNotice,
        source: Some(SessionMessageSource::Sdable),
        content: "independent of text".into(),
        images: vec![],
        parts: vec![],
        provider_turn_id: None,
        provider_turns: vec![],
        provider_duration_ms: None,
        interrupted: false,
        replaces_event_id: None,
    };
    for trigger in [
        AgentTrigger::ApproveAndRun,
        AgentTrigger::Run,
        AgentTrigger::Rerun,
    ] {
        worker.trigger = Some(trigger);
        assert!(admission::is_automatic_input(&worker, Some(&event)));
    }
    assert!(admission::is_automatic_input(&f.reviewer, Some(&event)));
    event.kind = SessionEventKind::HumanCommand;
    assert!(!admission::is_automatic_input(&worker, Some(&event)));
    event.kind = SessionEventKind::UserMessage;
    assert!(!admission::is_automatic_input(&worker, Some(&event)));
    event.kind = SessionEventKind::SystemNotice;
    event.source = Some(SessionMessageSource::Delegated);
    assert!(!admission::is_automatic_input(&worker, Some(&event)));
}

#[test]
fn paused_worker_and_reviewer_resumes_keep_the_budget_until_actual_turn_admission() {
    for review in [false, true] {
        let (f, state, worker) = fixture();
        let round = state
            .owner
            .authority
            .write_owned(&f.input.project_id, |repository| {
                let round = repository.ensure_work_round(
                    &f.input.project_id,
                    &f.input.change_id,
                    &f.input.attempt_id,
                    &worker.id,
                    210,
                )?;
                repository.set_round_review_session(
                    &f.input.project_id,
                    &f.input.change_id,
                    &round.round_id,
                    &f.reviewer.id,
                    211,
                )
            })
            .unwrap();
        let session = if review { &f.reviewer } else { &worker };
        let mut initial = automatic(&state, session, "initial:automatic").unwrap();
        if review {
            let mut owner = state.sessions().lock(&f.input.project_id).unwrap();
            let mut next = owner.clone();
            next.finish_turn(
                initial.turn_id(),
                sdable_core::session::AgentTurnStatus::Completed,
                None,
                None,
                initial.started_at_ms().saturating_add(1),
            )
            .unwrap();
            owner.persist(next).unwrap();
            initial.mark_terminal_persisted_for_test();
        } else {
            initial
                .mark_unknown("previous transport outcome retained".into())
                .unwrap();
        }
        drop(initial);
        let session = state
            .sessions()
            .read_session(&session.id)
            .unwrap()
            .session(&session.id)
            .unwrap();
        let resume = if review {
            admission::reviewer_resume_turn(&f.input.change_id, &session.id)
        } else {
            crate::commands::startup_execution::target::turn_id(&admission::worker_resume_command(
                &round,
            ))
        };
        admission::pause(
            &state.inner.registry,
            &state.owner.authority,
            &f.input.project_id,
            &f.input.change_id,
        )
        .unwrap();
        let paused = automatic(&state, &session, resume.as_str()).err().unwrap();
        let counts = || {
            state
                .owner
                .authority
                .read_owned(&f.input.project_id, |repository| {
                    let rounds = repository.round_store(&f.input.project_id, &f.input.change_id)?;
                    let round = &rounds.rounds[&round.round_id];
                    Ok((round.worker_resume_count, round.reviewer_resume_count))
                })
                .unwrap()
        };
        assert_eq!(counts(), (0, 0));
        state
            .owner
            .authority
            .write_owned(&f.input.project_id, |repository| {
                repository.save_workflow_control(
                    &f.input.project_id,
                    &WorkflowControl::playing(f.input.change_id.clone(), 300),
                )
            })
            .unwrap();
        assert!(admission::is_paused(&paused));
        let mut admitted = automatic(&state, &session, resume.as_str()).unwrap();
        assert_eq!(counts(), if review { (0, 1) } else { (1, 0) });
        admitted
            .mark_unknown("bounded continuation observed".into())
            .unwrap();
        drop(admitted);
        assert!(automatic(&state, &session, resume.as_str()).is_err());
        assert_eq!(counts(), if review { (0, 1) } else { (1, 0) });
        assert!(state.workflow_control(&session).unwrap().unwrap().playing);
        assert!(
            f.work()
                .evidence
                .review_for_session(&f.reviewer.id)
                .unwrap()
                .failure
                .is_none()
        );
    }
}

#[test]
fn reviewer_missing_result_resumes_atomically_and_can_save_the_formal_result() {
    use sdable_core::error::ErrorScope;
    let (f, state, worker) = fixture();
    let round = state
        .owner
        .authority
        .write_owned(&f.input.project_id, |repo| {
            let round = repo.ensure_work_round(
                &f.input.project_id,
                &f.input.change_id,
                &f.input.attempt_id,
                &worker.id,
                210,
            )?;
            repo.set_round_review_session(
                &f.input.project_id,
                &f.input.change_id,
                &round.round_id,
                &f.reviewer.id,
                211,
            )
        })
        .unwrap();
    let mut initial = automatic(&state, &f.reviewer, "review:initial").unwrap();
    {
        let mut owner = state.sessions().lock(&f.input.project_id).unwrap();
        let mut next = owner.clone();
        next.finish_turn(
            initial.turn_id(),
            sdable_core::session::AgentTurnStatus::Completed,
            None,
            None,
            initial.started_at_ms() + 1,
        )
        .unwrap();
        owner.persist(next).unwrap();
        initial.mark_terminal_persisted_for_test();
    }
    let mut missing =
        ErrorScope::named("evidenceReviewResultMissing").rejection("no formal result");
    missing.context["ordinaryRejection"] = serde_json::json!(true);
    state
        .owner
        .authority
        .write_owned(&f.input.project_id, |repo| {
            let sessions = repo.read_session_scope(
                &f.input.project_id,
                &sdable_core::session::SessionReadScope::Change(f.input.change_id.clone()),
            )?;
            repo.fail_evidence_review_for_turn(
                &f.input.project_id,
                &f.input.change_id,
                &f.reviewer.id,
                initial.turn_id(),
                &sessions,
                &missing,
            )
        })
        .unwrap();
    drop(initial);
    let reviewer = state
        .sessions()
        .read_session(&f.reviewer.id)
        .unwrap()
        .session(&f.reviewer.id)
        .unwrap();
    let turn = admission::reviewer_resume_turn(&f.input.change_id, &reviewer.id);
    let mut resumed = automatic(&state, &reviewer, turn.as_str()).unwrap();
    let work = f.work();
    assert_eq!(work.rounds.rounds[&round.round_id].reviewer_resume_count, 1);
    assert!(
        work.evidence
            .review_for_session(&reviewer.id)
            .unwrap()
            .failure
            .is_none()
    );
    let source = work
        .evidence
        .review_for_session(&reviewer.id)
        .unwrap()
        .ready_request_id
        .as_ref()
        .unwrap();
    assert_eq!(
        work.actions.submission_by_id(source).unwrap().status,
        sdable_core::action::ready_request::ReadyRequestStatus::Working
    );
    state
        .owner
        .authority
        .write_owned(&f.input.project_id, |repo| {
            let sessions = repo.read_session_scope(
                &f.input.project_id,
                &sdable_core::session::SessionReadScope::Change(f.input.change_id.clone()),
            )?;
            repo.submit_evidence_review_for_turn(
                &reviewer,
                &turn,
                &sessions,
                f.revision(),
                |_| Ok(f.input.material_basis.clone()),
                f.result(true),
            )
            .map(|_| ())
        })
        .unwrap();
    assert!(
        f.work()
            .evidence
            .review_for_session(&reviewer.id)
            .unwrap()
            .result
            .is_some()
    );
    resumed
        .mark_unknown("test observation finished".into())
        .unwrap();
    drop(resumed);
    assert!(automatic(&state, &reviewer, turn.as_str()).is_err());
    assert_eq!(
        f.work().rounds.rounds[&round.round_id].reviewer_resume_count,
        1
    );
}

#[test]
fn reviewer_automatic_resume_does_not_reopen_failed_requests_or_explicit_failures() {
    use sdable_core::error::ErrorScope;
    for failed_request in [false, true] {
        let (f, state, worker) = fixture();
        let round = state
            .owner
            .authority
            .write_owned(&f.input.project_id, |repo| {
                let round = repo.ensure_work_round(
                    &f.input.project_id,
                    &f.input.change_id,
                    &f.input.attempt_id,
                    &worker.id,
                    210,
                )?;
                repo.set_round_review_session(
                    &f.input.project_id,
                    &f.input.change_id,
                    &round.round_id,
                    &f.reviewer.id,
                    211,
                )
            })
            .unwrap();
        let mut initial = automatic(&state, &f.reviewer, "review:initial").unwrap();
        {
            let mut owner = state.sessions().lock(&f.input.project_id).unwrap();
            let mut next = owner.clone();
            next.finish_turn(
                initial.turn_id(),
                sdable_core::session::AgentTurnStatus::Completed,
                None,
                None,
                initial.started_at_ms() + 1,
            )
            .unwrap();
            owner.persist(next).unwrap();
            initial.mark_terminal_persisted_for_test();
        }
        let failure = if failed_request {
            let mut missing = ErrorScope::named("evidenceReviewResultMissing")
                .rejection("historical missing formal result");
            missing.context["ordinaryRejection"] = serde_json::json!(true);
            missing
        } else {
            ErrorScope::named("agentTurnFailed")
                .source(std::io::Error::other("explicit review failure"))
        };
        state
            .owner
            .authority
            .write_owned(&f.input.project_id, |repo| {
                let sessions = repo.read_session_scope(
                    &f.input.project_id,
                    &sdable_core::session::SessionReadScope::Change(f.input.change_id.clone()),
                )?;
                repo.fail_evidence_review_for_turn(
                    &f.input.project_id,
                    &f.input.change_id,
                    &f.reviewer.id,
                    initial.turn_id(),
                    &sessions,
                    &failure,
                )?;
                if failed_request {
                    let work = repo.read_fixture_domains(
                        &f.input.project_id,
                        &f.scope().fixture_selection(),
                    )?;
                    let review = work.evidence.review_for_session(&f.reviewer.id).unwrap();
                    let request = work
                        .actions
                        .submission_by_id(review.ready_request_id.as_deref().unwrap())
                        .unwrap();
                    repo.settle_ready_request(
                        &f.input.project_id,
                        &request.execution_id,
                        &request.request_key,
                        Err(failure.clone().into()),
                        400,
                    )?;
                }
                Ok(())
            })
            .unwrap();
        drop(initial);
        let reviewer = state
            .sessions()
            .read_session(&f.reviewer.id)
            .unwrap()
            .session(&f.reviewer.id)
            .unwrap();
        let turn = admission::reviewer_resume_turn(&f.input.change_id, &reviewer.id);
        assert!(automatic(&state, &reviewer, turn.as_str()).is_err());
        let work = f.work();
        assert_eq!(work.rounds.rounds[&round.round_id].reviewer_resume_count, 0);
        assert!(
            state
                .sessions()
                .read_session(&reviewer.id)
                .unwrap()
                .turn(&turn)
                .is_none()
        );
        assert_eq!(
            work.evidence
                .review_for_session(&reviewer.id)
                .unwrap()
                .failure_diagnostic
                .as_ref()
                .unwrap()["data"]["errorId"],
            failure.error_id().unwrap()
        );
        if failed_request {
            let review = work.evidence.review_for_session(&reviewer.id).unwrap();
            assert_eq!(
                work.actions
                    .submission_by_id(review.ready_request_id.as_deref().unwrap())
                    .unwrap()
                    .status,
                sdable_core::action::ready_request::ReadyRequestStatus::Failed
            );
        }
    }
}
