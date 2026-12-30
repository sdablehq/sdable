#![cfg(test)]
use super::command_support::AgentTurnRegistrationState;
use super::*;
use sdable_core::error::ErrorInput;

struct RegistrationState {
    exit: crate::control_plane::exit::ExitCoordinator,
    registry: Arc<Mutex<ExecutionRegistry>>,
    sessions: Arc<agent_runtime::SessionController>,
    runtime: Option<sdable_core::change_runtime::ChangeRuntime>,
}

mod definition_projection;
mod review_stop;
mod work_round_pause;
pub(super) mod workspace_writers;

#[test]
fn project_closing_rejects_turn_before_session_write() {
    let project = ProjectId::from("project:close-admission".to_owned());
    let mut store = sdable_core::session::SessionStore::default();
    let session = store
        .open_global_session(
            &project,
            sdable_core::session::SessionSpace::Changes,
            "codex".into(),
            "open".into(),
        )
        .unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sessions.sqlite3");
    sdable_core::session::SessionStore::create_project_database(&path, &project, &store).unwrap();
    let sessions = Arc::new(agent_runtime::SessionController::new());
    sessions.register(&project, path.clone()).unwrap();
    let state = RegistrationState {
        exit: Default::default(),
        registry: Default::default(),
        sessions,
        runtime: None,
    };
    state
        .registry
        .lock()
        .unwrap()
        .closing_projects
        .insert(project.clone());
    assert!(register(&state, &session, "turn:rejected").is_err());
    assert_eq!(state.sessions.active_turn_count(), 0);
    assert!(
        sdable_core::session::SessionStore::read_project_snapshot(&path, &project)
            .unwrap()
            .turn(&sdable_core::session::TurnId::from(
                "turn:rejected".to_owned()
            ))
            .is_none()
    );
}
impl AgentTurnRegistrationState for RegistrationState {
    fn workflow_control(
        &self,
        session: &sdable_core::session::AgentSession,
    ) -> Result<Option<sdable_core::work_round::WorkflowControl>, ErrorInput> {
        let handle = self.sessions.lock(&session.project_id)?;
        let repository = sdable_core::authority_storage::AuthorityRepository::open_project(
            handle.path(),
            &session.project_id,
        )?;
        repository.read_workflow_control(
            &session.project_id,
            session.change_id().ok_or("Automatic Turn has no Change")?,
        )
    }
    fn exit(&self) -> &crate::control_plane::exit::ExitCoordinator {
        &self.exit
    }
    fn registry(&self) -> &Mutex<ExecutionRegistry> {
        &self.registry
    }
    fn require_workspace_writer(&self, _: &std::path::Path) -> Result<(), ErrorInput> {
        Ok(())
    }
    fn sessions(&self) -> &Arc<agent_runtime::SessionController> {
        &self.sessions
    }
    fn runtime(
        &self,
        _: &sdable_core::session::AgentSession,
    ) -> Result<Option<sdable_core::change_runtime::ChangeRuntime>, sdable_core::error::ErrorInput>
    {
        Ok(self.runtime.clone())
    }
}

fn register(
    state: &RegistrationState,
    session: &sdable_core::session::AgentSession,
    id: &str,
) -> Result<agent_runtime::SessionTurnGuard, sdable_core::error::ErrorInput> {
    register_in(state, session, id, &std::env::temp_dir())
}

fn register_in(
    state: &impl AgentTurnRegistrationState,
    session: &sdable_core::session::AgentSession,
    id: &str,
    workspace: &std::path::Path,
) -> Result<agent_runtime::SessionTurnGuard, ErrorInput> {
    register_in_with_basis(state, session, id, workspace, None)
}

fn register_in_with_basis(
    state: &impl AgentTurnRegistrationState,
    session: &sdable_core::session::AgentSession,
    id: &str,
    workspace: &std::path::Path,
    review_basis: Option<command_support::ReviewAdmissionBasis>,
) -> Result<agent_runtime::SessionTurnGuard, ErrorInput> {
    let (cancel, _) = mpsc::channel();
    register_with_cancel(state, session, id, workspace, review_basis, cancel)
}

fn register_with_cancel(
    state: &impl AgentTurnRegistrationState,
    session: &sdable_core::session::AgentSession,
    id: &str,
    workspace: &std::path::Path,
    review_basis: Option<command_support::ReviewAdmissionBasis>,
    cancel: mpsc::Sender<()>,
) -> Result<agent_runtime::SessionTurnGuard, ErrorInput> {
    let queued = state
        .sessions()
        .snapshot(&session.project_id)?
        .message_queue(&session.id)
        .map_err(sdable_core::error::ErrorInput::message)?
        .messages
        .into_iter()
        .any(|message| message.turn_id.as_str() == id);
    command_support::register_active_agent_turn(
        state,
        id.into(),
        sdable_core::session::TurnId::from(id.to_string()),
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
            provider_duration_ms: None,
            images: Vec::new(),
            source: Some(if queued {
                sdable_core::session::SessionMessageSource::Composer
            } else {
                sdable_core::session::SessionMessageSource::Sdable
            }),
            event_id: if queued {
                format!("user:{id}")
            } else {
                format!("human:{id}")
            },
            sequence: 0,
            kind: sdable_core::session::SessionEventKind::UserMessage,
            content: "new message".into(),
            parts: vec![],
            provider_turn_id: None,
            provider_turns: Vec::new(),
            interrupted: false,
            replaces_event_id: None,
        }),
        format!("assistant:{id}"),
        cancel,
        workspace,
        None,
        review_basis,
        None,
        None,
        None,
    )
}

#[test]
fn production_registration_rejects_idle_discussion_and_change_sessions_under_fence() {
    use sdable_core::{
        authority::{ChangeId, Stage},
        session::{SessionSpace, SessionStore},
    };
    for change in [false, true] {
        let project = ProjectId::from("project:admission-test".to_string());
        let mut store = SessionStore::default();
        let session = if change {
            store
                .open_change_session(
                    &project,
                    ChangeId::from("change:test".to_string()),
                    vec![],
                    Stage::Running,
                    None,
                    "codex".into(),
                    "open".into(),
                )
                .unwrap()
        } else {
            store
                .open_global_session(
                    &project,
                    SessionSpace::Changes,
                    "codex".into(),
                    "open".into(),
                )
                .unwrap()
        };
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("sessions.sqlite3");
        SessionStore::create_project_database(&path, &session.project_id, &store).unwrap();
        let sessions = Arc::new(agent_runtime::SessionController::new());
        sessions.register(&session.project_id, path).unwrap();
        let state = RegistrationState {
            exit: Default::default(),
            registry: Default::default(),
            sessions,
            runtime: None,
        };
        let before =
            serde_json::to_vec(&state.sessions.snapshot(&session.project_id).unwrap()).unwrap();
        assert_eq!(state.sessions.active_turn_count(), 0);
        state.exit.begin_update().unwrap();
        let error = register(&state, &session, "turn:blocked")
            .err()
            .expect("fence must reject production registration");
        assert_eq!(
            crate::response::NotAdmitted::in_input(&error),
            Some(crate::response::NotAdmitted::APPLICATION_CLOSING)
        );
        assert_eq!(state.sessions.active_turn_count(), 0);
        assert_eq!(
            before,
            serde_json::to_vec(&state.sessions.snapshot(&session.project_id).unwrap()).unwrap()
        );
        state.exit.finish_update();
        {
            let mut guard = register(&state, &session, "turn:allowed").unwrap();
            state.exit.begin_update().unwrap();
            state
                .sessions
                .signal_sessions(&[session.id.clone()])
                .unwrap();
            guard
                .mark_unknown("test cancelled after admission".into())
                .unwrap();
            drop(guard);
            assert_eq!(state.sessions.active_turn_count(), 0);
            let restored = SessionStore::load_project(
                &state.sessions.store_path(&session.project_id).unwrap(),
                &session.project_id,
            )
            .unwrap();
            let anchors = restored.anchors_for_session(&session.id);
            assert_eq!(
                anchors
                    .iter()
                    .find(|event| event.event_id == "human:turn:allowed")
                    .unwrap()
                    .source,
                Some(sdable_core::session::SessionMessageSource::Sdable)
            );
            assert!(
                state
                    .sessions
                    .snapshot(&session.project_id)
                    .unwrap()
                    .turn(&sdable_core::session::TurnId::from(
                        "turn:allowed".to_string()
                    ))
                    .is_some()
            );
        }
    }
}

#[test]
fn queued_message_is_consumed_with_the_real_turn_and_stop_preserves_next_message() {
    queue_stop(StopPoint::UnknownDelivery);
}

#[test]
fn stop_while_preparing_interrupts_without_dispatch_and_preserves_the_queue() {
    queue_stop(StopPoint::Preparing);
}

#[test]
fn stop_before_worker_write_persists_interrupted_and_never_resends() {
    queue_stop(StopPoint::BeforeWorkerWrite);
}

#[derive(PartialEq)]
enum StopPoint {
    Preparing,
    BeforeWorkerWrite,
    UnknownDelivery,
}

fn queue_stop(stop: StopPoint) {
    use sdable_core::session::{
        AgentTurnOutcome, QueueMessageState, QueuePauseReason, QueuedMessageInput, SessionSpace,
        SessionStore, TurnId,
    };
    let mut store = SessionStore::default();
    let adapter = if stop == StopPoint::BeforeWorkerWrite {
        "sdk-contract"
    } else {
        "codex"
    };
    let session = store
        .open_global_session(
            &ProjectId::from("queue-project".to_string()),
            SessionSpace::Changes,
            adapter.into(),
            "open".into(),
        )
        .unwrap();
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("sessions.sqlite3");
    SessionStore::create_project_database(&path, &session.project_id, &store).unwrap();
    let sessions = Arc::new(agent_runtime::SessionController::new());
    sessions
        .register(&session.project_id, path.clone())
        .unwrap();
    let mut current = sessions.lock(&session.project_id).unwrap();
    let mut queued = current.clone();
    for id in ["one", "two"] {
        queued
            .enqueue_message(
                &session.id,
                TurnId::from(id.to_string()),
                QueuedMessageInput {
                    image_offsets: Vec::new(),
                    intent_snapshot: None,
                    model: "model".into(),
                    reasoning_effort: None,
                    service_tier: None,
                    content: id.into(),
                    images: vec![],
                    output_locale: "zh-CN".into(),
                    permission_mode: "requestApproval".into(),
                },
            )
            .unwrap();
    }
    queued.claim_queued_message(&session.id).unwrap().unwrap();
    current.persist(queued).unwrap();
    drop(current);
    let state = RegistrationState {
        exit: Default::default(),
        registry: Default::default(),
        sessions,
        runtime: None,
    };
    let (cancel, receiver) = mpsc::channel();
    let mut guard =
        register_with_cancel(&state, &session, "one", temp.path(), None, cancel).unwrap();
    let snapshot = state.sessions.snapshot(&session.project_id).unwrap();
    assert_eq!(
        snapshot.message_queue(&session.id).unwrap().messages[0].state,
        QueueMessageState::Dispatched
    );
    assert!(
        snapshot
            .anchors_for_session(&session.id)
            .iter()
            .any(|event| event.event_id == "user:one")
    );
    if stop != StopPoint::Preparing {
        assert!(guard.start_or_interrupt("assistant:one").unwrap().is_none());
    }
    state.sessions.cancel_turn(session.id.as_str()).unwrap();
    if stop == StopPoint::Preparing {
        guard.start_or_interrupt("assistant:one").unwrap().unwrap();
    } else if stop == StopPoint::BeforeWorkerWrite {
        state
            .sessions
            .prepare(
                adapter,
                std::path::Path::new("/bin/true"),
                None,
                None,
                None,
                None,
                None,
            )
            .unwrap();
        let work = state.sessions.begin_turn_work(session.id.as_str()).unwrap();
        guard
            .dispatch_started_handle()
            .store(true, std::sync::atomic::Ordering::SeqCst);
        let result = work.run_turn_with_rework(
            adapter,
            agents::AgentTurnRequest {
                cwd: temp.path(),
                prompt: "one",
                provider_title: None,
                provider_session_id: None,
                fork_before_turn_id: None,
                permission_mode: agents::AgentPermissionMode::RequestApproval,
                permission_handler: None,
                elicitation_handler: None,
                writable_roots: &[],
                model: Some("model"),
                reasoning_effort: None,
                service_tier: None,
                images: &[],
                image_offsets: &[],
                cancel: receiver,
                dynamic_tools: &[],
            },
            None,
            |_| panic!("stopped worker emitted output"),
        );
        assert!(result.as_ref().unwrap().stopped_before_dispatch);
        guard
            .settle_if_stopped_before_dispatch(&result, "assistant:one")
            .unwrap()
            .unwrap();
    } else {
        let failure = agents::AgentTurnFailure::unknown("cancelled during provider dispatch");
        assert!(
            guard
                .settle_if_stopped_before_dispatch(&Err(failure), "assistant:one")
                .unwrap()
                .is_none()
        );
        guard
            .mark_unknown("cancelled during provider dispatch".into())
            .unwrap();
    }
    drop(guard);
    let mut restored = SessionStore::load_project(&path, &session.project_id).unwrap();
    assert!(restored.message_queue(&session.id).unwrap().paused);
    let turn = restored.turn(&TurnId::from("one".to_owned())).unwrap();
    if stop == StopPoint::UnknownDelivery {
        assert_eq!(turn.outcome, Some(AgentTurnOutcome::Unknown));
    } else {
        assert_eq!(turn.outcome, Some(AgentTurnOutcome::Interrupted));
        assert!(turn.provider_turns.is_empty() && turn.error.is_none());
        assert_eq!(
            restored.message_queue(&session.id).unwrap().pause_reason,
            Some(QueuePauseReason::Interrupted)
        );
    }
    assert!(
        restored
            .claim_queued_message(&session.id)
            .unwrap()
            .is_none()
    );
    restored.resume_message_queue(&session.id).unwrap();
    assert_eq!(
        restored
            .claim_queued_message(&session.id)
            .unwrap()
            .unwrap()
            .turn_id
            .as_str(),
        "two"
    );
}

#[test]
fn session_context_has_workspace_without_dynamic_write_permission() {
    use sdable_core::session_context::*;
    let context = SessionContextEnvelope {
        schema_version: SESSION_CONTEXT_SCHEMA_VERSION,
        output_locale: OutputLocale::ZhCn,
        lifecycle: lifecycle_definitions(),
        current_stage: Some(sdable_core::authority::Stage::Running),
        current_task: "Advance the Change".into(),
        implementation_execution: None,
        session_space: sdable_core::session::SessionSpace::Changes,
        subject: None,
        project_id: ProjectId::from("project:test".to_string()),
        workspace: "/workspace".into(),
        change_git: None,
        rework_context: None,
        workspace_observation: None,
        workspace_material_change: None,
        preview_context: None,
        peer_sessions: vec![],
        peer_sessions_omitted: 0,
        context_changes: vec![],
        context_changes_omitted: 0,
        initiative_goal: None,
        change: None,
        attempt: None,
        change_integrity: None,
        change_state: None,
        available_services: vec![],
        semantic_documents: vec![],
        evidence: vec![],
        evidence_bindings: vec![],
        candidates: vec![],
        guide_discovery: None,
        accepted_guide: vec![],
        guide_impacts: vec![],
    };
    let json = serde_json::to_value(context).unwrap();
    assert_eq!(json["workspace"], "/workspace");
    assert!(json.get("writable").is_none());
}

struct BasisRegistrationState {
    inner: RegistrationState,
    saw_basis: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

impl AgentTurnRegistrationState for BasisRegistrationState {
    fn workflow_control(
        &self,
        session: &sdable_core::session::AgentSession,
    ) -> Result<Option<sdable_core::work_round::WorkflowControl>, ErrorInput> {
        self.inner.workflow_control(session)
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
        session: &sdable_core::session::AgentSession,
    ) -> Result<Option<sdable_core::change_runtime::ChangeRuntime>, ErrorInput> {
        self.inner.runtime(session)
    }
    fn require_workspace_writer(&self, workspace: &std::path::Path) -> Result<(), ErrorInput> {
        self.inner.require_workspace_writer(workspace)
    }
    fn require_review_request(
        &self,
        _session: &sdable_core::session::AgentSession,
        basis: Option<&command_support::ReviewAdmissionBasis>,
        _turn: &sdable_core::session::TurnId,
    ) -> Result<(), ErrorInput> {
        if basis.is_none() {
            return Err("Reviewer admission requires a precomputed material basis".into());
        }
        self.saw_basis
            .store(true, std::sync::atomic::Ordering::Release);
        Ok(())
    }
}

#[test]
fn reviewer_admission_uses_the_precomputed_material_basis() {
    use super::evidence_review_submission::test_support::{Fixture, fixture};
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
    let fixture = fixture();
    let project = fixture.input.project_id.clone();
    let reviewer = fixture.reviewer.clone();
    let sessions = Arc::new(agent_runtime::SessionController::new());
    sessions
        .register(&project, fixture.directory.path().join("project.sqlite3"))
        .unwrap();
    let state = BasisRegistrationState {
        inner: RegistrationState {
            exit: Default::default(),
            registry: Default::default(),
            sessions,
            runtime: Some(runtime(&fixture)),
        },
        saw_basis: Arc::new(std::sync::atomic::AtomicBool::new(false)),
    };
    let mut guard = register_in_with_basis(
        &state,
        &reviewer,
        "review:precomputed-basis",
        &std::env::temp_dir(),
        Some(command_support::ReviewAdmissionBasis::new(
            "test-material-basis".into(),
        )),
    )
    .expect("reviewer registration");
    assert!(state.saw_basis.load(std::sync::atomic::Ordering::Acquire));
    guard.mark_unknown("test complete".into()).unwrap();
}

#[test]
fn admitted_turn_input_snapshot_records_the_exact_supplied_permission() {
    let project = ProjectId::from("project:permission-snapshot".to_string());
    let mut store = sdable_core::session::SessionStore::default();
    let session = store
        .open_global_session(
            &project,
            sdable_core::session::SessionSpace::Changes,
            "codex".into(),
            "open".into(),
        )
        .unwrap();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sessions.sqlite3");
    sdable_core::session::SessionStore::create_project_database(&path, &project, &store).unwrap();
    let sessions = Arc::new(agent_runtime::SessionController::new());
    sessions.register(&project, path).unwrap();
    let state = RegistrationState {
        exit: Default::default(),
        registry: Default::default(),
        sessions,
        runtime: None,
    };
    let (cancel, _) = mpsc::channel();
    command_support::register_active_agent_turn(
        &state,
        "turn:permission".into(),
        sdable_core::session::TurnId::from("turn:permission".to_string()),
        "fingerprint".into(),
        &session,
        &agents::AgentModelSelection {
            model: "model".into(),
            reasoning_effort: None,
            service_tier: None,
        },
        agents::AgentPermissionMode::FullAccess,
        None,
        "assistant:permission".into(),
        cancel,
        &std::env::temp_dir(),
        None,
        None,
        None,
        None,
        None,
    )
    .unwrap();
    let snapshot = state.sessions.snapshot(&project).unwrap();
    assert_eq!(
        snapshot
            .turn(&sdable_core::session::TurnId::from(
                "turn:permission".to_string()
            ))
            .unwrap()
            .permission_mode
            .as_deref(),
        Some("fullAccess")
    );
}
