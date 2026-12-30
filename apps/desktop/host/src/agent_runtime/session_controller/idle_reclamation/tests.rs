#![cfg(test)]
use super::*;
use sdable_core::session::{QueuedMessage, QueuedMessageInput, TurnId};

#[path = "maintenance_tests.rs"]
mod maintenance;

#[test]
fn paused_messages_are_preserved_but_unknown_and_admitted_work_still_protects_resources() {
    let input = QueuedMessageInput {
        image_offsets: Vec::new(),
        intent_snapshot: None,
        model: "model".into(),
        reasoning_effort: None,
        service_tier: None,
        content: "keep this message".into(),
        images: vec![],
        output_locale: "zh-CN".into(),
        permission_mode: "requestApproval".into(),
    };
    let mut queue = MessageQueue {
        paused: true,
        messages: vec![QueuedMessage {
            structured: None,
            turn_id: TurnId::from("turn".to_owned()),
            transcript_sequence: None,
            input: input.clone(),
            original_input: input,
            original_input_digest: "digest".into(),
            revision: 1,
            state: QueueMessageState::Suspended,
        }],
        ..Default::default()
    };
    let retained = queue.clone();
    assert!(!queue_uses_connection(&queue));
    assert_eq!(queue, retained);
    queue.messages[0].state = QueueMessageState::Pending;
    assert!(!queue_uses_connection(&queue));
    queue.paused = false;
    assert!(queue_uses_connection(&queue));
    for state in [
        QueueMessageState::Dispatching,
        QueueMessageState::Steering,
        QueueMessageState::Uncertain,
    ] {
        queue.paused = true;
        queue.messages[0].state = state;
        assert!(queue_uses_connection(&queue));
    }
}

#[test]
fn actual_history_load_owns_idle_boundary_and_cached_projection_does_not_reset_it() {
    let history = history::HistoryCache::default();
    assert_eq!(
        history
            .try_begin_load("session", "original", "/workspace", false, false)
            .unwrap(),
        Some(true)
    );
    assert!(history.with_idle("session", |_| Ok(())).unwrap().is_none());
    let finished = Instant::now();
    history.finish_load("session", Ok(Vec::new())).unwrap();
    let last = history.with_idle("session", Ok).unwrap().unwrap().unwrap();
    assert!(last >= finished);
    assert_eq!(
        history
            .try_begin_load("session", "original", "/workspace", false, false)
            .unwrap(),
        Some(false)
    );
    assert_eq!(history.with_idle("session", Ok).unwrap(), Some(Some(last)));
    assert_eq!(
        history
            .try_begin_load("session", "original", "/workspace", true, false)
            .unwrap(),
        Some(true)
    );
    history
        .finish_load("session", Err(("temporary failure".into(), true)))
        .unwrap();
    assert!(history.cached_read("session", false).unwrap());
    assert!(!history.cached_read("session", true).unwrap());
}

struct RuntimeFixture {
    root: tempfile::TempDir,
    controller: Arc<SessionController>,
    host: Arc<AcpHost>,
    session: SessionId,
    server: Arc<AcpServer>,
}

impl RuntimeFixture {
    fn new() -> Self {
        use sdable_core::session::SessionSpace;
        let root = tempfile::tempdir().unwrap();
        let project = ProjectId::from("idle-reclamation".to_owned());
        let mut store = SessionStore::default();
        let session = store
            .open_global_session(
                &project,
                SessionSpace::Changes,
                "opencode".into(),
                "open-idle".into(),
            )
            .unwrap()
            .id;
        store
            .record_provider_session(
                &session,
                "original-provider".into(),
                root.path().to_string_lossy().into_owned(),
            )
            .unwrap();
        store
            .enqueue_message(
                &session,
                TurnId::from("paused-input".to_owned()),
                QueuedMessageInput {
                    image_offsets: Vec::new(),
                    intent_snapshot: None,
                    model: "fixture".into(),
                    reasoning_effort: None,
                    service_tier: None,
                    content: "retain this unsent input".into(),
                    images: vec![],
                    output_locale: "zh-CN".into(),
                    permission_mode: "requestApproval".into(),
                },
            )
            .unwrap();
        store.pause_message_queue(&session, None);
        let database = root.path().join("project.sqlite3");
        SessionStore::create_project_database(&database, &project, &store).unwrap();
        let controller = Arc::new(SessionController::new());
        controller.register(&project, database).unwrap();
        {
            let mut store = controller.lock_session(&session).unwrap();
            let revision = store.session(&session).unwrap().revision;
            let mut next = store.clone();
            next.record_connection(
                &session,
                "connected".into(),
                revision,
                SessionStatus::Connected,
                None,
            )
            .unwrap();
            store.persist(next).unwrap();
        }
        let script = root.path().join("idle-owner.mjs");
        std::fs::write(&script, r#"
import { createInterface } from 'node:readline';
import { appendFileSync, existsSync } from 'node:fs';
const input = createInterface({input:process.stdin});
const send=(id,result)=>process.stdout.write(JSON.stringify({jsonrpc:'2.0',id,result})+'\n');
input.on('line',line=>{
 const r=JSON.parse(line);
 if(r.method==='initialize') send(r.id,{protocolVersion:1,agentInfo:{name:'OpenCode',version:'fixture'},agentCapabilities:{loadSession:true,sessionCapabilities:{close:{}}}});
 else if(r.method==='session/close') {
  appendFileSync('close.log',r.params.sessionId+'\n');
  if (existsSync('refuse-close')) process.stdout.write(JSON.stringify({jsonrpc:'2.0',id:r.id,error:{code:-32001,message:'original close refused'}})+'\n');
  else setTimeout(()=>send(r.id,{}),30);
 }
});
input.on('close',()=>process.exit(0));
"#).unwrap();
        let mut config = direct_acp_launch_config(
            "opencode",
            "idle-owner",
            AcpProviderId::OpenCode,
            Some(Path::new("node")),
            Path::new("node"),
            &root.path().join("unused"),
        );
        config.args = vec![script.into_os_string()];
        config.current_dir = root.path().to_path_buf();
        let host =
            Arc::new(AcpHost::start_owned(config, Arc::clone(&controller.runtime.owners)).unwrap());
        let server = host
            .ensure_session_server(
                session.as_str(),
                "",
                agents::AgentPermissionMode::RequestApproval,
            )
            .unwrap();
        host.sessions.lock().unwrap().insert(
            session.as_str().to_owned(),
            AcpSessionRecord {
                cwd: root.path().to_path_buf(),
                permission_mode: agents::AgentPermissionMode::RequestApproval,
                writable_roots: vec![],
                provider_session_id: "original-provider".into(),
                mcp_launcher: host.config.mcp_launcher.clone(),
                projection_digest: None,
                material_receipt: Default::default(),
            },
        );
        server
            .process
            .register_provider_session("original-provider")
            .unwrap();
        host.ensure_bridge(session.as_str()).unwrap();
        controller
            .runtime
            .acp
            .lock()
            .unwrap()
            .insert("opencode".into(), Arc::clone(&host));
        controller
            .runtime
            .register_history_session(session.as_str())
            .unwrap();
        Self {
            root,
            controller,
            host,
            session,
            server,
        }
    }

    fn sweep_due(&self) {
        let result = self
            .controller
            .sweep_at(Instant::now() + RECENT_SESSION_TTL + Duration::from_secs(1));
        assert!(result.failures.is_empty(), "{:?}", result.failures);
    }

    fn saved(&self) -> SessionStore {
        SessionStore::read_project_snapshot(
            &self.root.path().join("project.sqlite3"),
            &ProjectId::from("idle-reclamation".to_owned()),
        )
        .unwrap()
    }

    fn assert_preserved_and_released(&self) {
        let store = self.saved();
        let session = store.session(&self.session).unwrap();
        assert_eq!(session.status, SessionStatus::Disconnected);
        assert_eq!(
            session.provider_session_id.as_deref(),
            Some("original-provider")
        );
        assert_eq!(
            session.provider_workspace.as_deref().map(Path::new),
            Some(self.root.path())
        );
        let queue = store.message_queue(&self.session).unwrap();
        assert!(queue.paused);
        assert_eq!(queue.messages[0].input.content, "retain this unsent input");
        assert_eq!(queue.messages[0].state, QueueMessageState::Suspended);
        assert!(
            self.host
                .servers
                .lock()
                .unwrap()
                .get(self.session.as_str())
                .is_none()
        );
        assert!(self.server.process.is_settled());
        assert_eq!(
            std::fs::read_to_string(self.root.path().join("close.log"))
                .unwrap()
                .lines()
                .count(),
            1
        );
    }
}

#[test]
fn idle_sweep_protects_actual_use_and_history_then_commits_complete_release() {
    let fixture = RuntimeFixture::new();
    let peer = fixture
        .host
        .ensure_session_server("peer", "", agents::AgentPermissionMode::RequestApproval)
        .unwrap();
    let discovery = fixture
        .host
        .ensure_server("", agents::AgentPermissionMode::RequestApproval)
        .unwrap();
    let use_guard = fixture
        .controller
        .begin_session_use(fixture.session.as_str())
        .unwrap();
    fixture.sweep_due();
    assert!(fixture.server.process.accepts_work());
    drop(use_guard);
    assert!(
        fixture
            .controller
            .begin_history_load(
                fixture.session.as_str(),
                "original-provider",
                fixture.root.path().to_str().unwrap(),
                false
            )
            .unwrap()
    );
    fixture.sweep_due();
    assert!(fixture.server.process.accepts_work());
    fixture
        .controller
        .finish_history_load(fixture.session.as_str(), Ok(Vec::new()))
        .unwrap();
    assert!(fixture.controller.sweep().failures.is_empty());
    assert!(
        fixture.server.process.accepts_work(),
        "last history finish starts a fresh idle interval"
    );
    fixture.sweep_due();
    fixture
        .host
        .wait_idle_close(
            fixture.session.as_str(),
            &fixture.server.process.instance_id,
            Instant::now() + Duration::from_secs(3),
        )
        .unwrap();
    fixture.sweep_due();
    fixture.assert_preserved_and_released();
    let project = ProjectId::from("idle-reclamation".to_owned());
    let before = fixture.controller.snapshot(&project).unwrap();
    assert!(
        !fixture
            .controller
            .project_stop_sessions(&project)
            .unwrap()
            .iter()
            .any(|session| session.id == fixture.session)
    );
    fixture
        .controller
        .signal_project_session_families(&project)
        .unwrap();
    let after = fixture.controller.snapshot(&project).unwrap();
    assert_eq!(
        before.session(&fixture.session),
        after.session(&fixture.session)
    );
    assert_eq!(
        before.message_queue(&fixture.session).unwrap(),
        after.message_queue(&fixture.session).unwrap()
    );
    assert!(peer.is_alive() && discovery.is_alive());
    assert_eq!(
        fixture.controller.runtime.owners.unsettled_count().unwrap(),
        2
    );
    fixture
        .controller
        .close_agent_connections(Duration::from_secs(3))
        .unwrap();
}

#[test]
fn new_use_after_idle_admission_waits_for_the_original_owner_and_commit() {
    let fixture = RuntimeFixture::new();
    fixture.sweep_due();
    assert!(!fixture.server.process.accepts_work());
    let use_guard = fixture
        .controller
        .begin_session_use(fixture.session.as_str())
        .unwrap();
    fixture.assert_preserved_and_released();
    let project = ProjectId::from("idle-reclamation".to_owned());
    assert!(
        fixture
            .controller
            .project_stop_sessions(&project)
            .unwrap()
            .iter()
            .any(|session| session.id == fixture.session)
    );
    assert_eq!(
        fixture.controller.runtime.owners.unsettled_count().unwrap(),
        0
    );
    drop(use_guard);
}

#[test]
fn accept_and_exit_receive_idle_completion_without_a_second_close() {
    for accepting in [true, false] {
        let fixture = RuntimeFixture::new();
        fixture.sweep_due();
        if accepting {
            let closing = fixture
                .controller
                .close_session_runtimes(
                    &[fixture.session.as_str().to_owned()],
                    None,
                    Instant::now() + Duration::from_secs(3),
                    None,
                )
                .unwrap();
            assert!(closing.remaining.is_empty(), "{:?}", closing.remaining);
        } else {
            let closing = fixture
                .controller
                .request_close_agent_connections(Duration::from_secs(3))
                .unwrap();
            assert!(closing.pending.is_empty(), "{:?}", closing.pending);
        }
        fixture.assert_preserved_and_released();
        assert_eq!(
            fixture.controller.runtime.owners.unsettled_count().unwrap(),
            0
        );
    }
}

#[test]
fn project_stop_receives_idle_commit_before_reporting_transport_stopped() {
    let fixture = RuntimeFixture::new();
    let connected = fixture.saved().session(&fixture.session).unwrap();
    assert_eq!(connected.status, SessionStatus::Connected);
    fixture.sweep_due();
    fixture
        .controller
        .stop_session_runtime(fixture.session.as_str())
        .unwrap();
    fixture.assert_preserved_and_released();
    assert_eq!(
        fixture.saved().session(&fixture.session).unwrap().revision,
        connected.revision + 1
    );
    assert_eq!(fixture.controller.connection_work_count().unwrap(), 0);
}

#[test]
fn quiescing_project_and_app_exit_share_one_idle_disconnect_commit() {
    let fixture = RuntimeFixture::new();
    let connected = fixture.saved().session(&fixture.session).unwrap();
    assert_eq!(connected.status, SessionStatus::Connected);
    let permit = fixture
        .controller
        .lock_session(&fixture.session)
        .unwrap()
        .continuation()
        .unwrap();
    fixture.sweep_due();
    permit.set_phase_for_test("Quiescing");
    assert!(fixture.controller.lock_session(&fixture.session).is_err());
    let together = std::sync::Barrier::new(2);
    std::thread::scope(|scope| {
        let app = scope.spawn(|| {
            together.wait();
            fixture
                .controller
                .request_close_agent_connections(Duration::from_secs(3))
        });
        together.wait();
        fixture
            .controller
            .stop_session_runtime(fixture.session.as_str())
            .unwrap();
        assert!(app.join().unwrap().unwrap().pending.is_empty());
    });
    fixture.assert_preserved_and_released();
    assert_eq!(
        fixture.saved().session(&fixture.session).unwrap().revision,
        connected.revision + 1
    );
    assert_eq!(fixture.controller.connection_work_count().unwrap(), 0);
}

#[test]
fn project_stop_preserves_idle_disconnect_write_failure_for_original_retry() {
    let fixture = RuntimeFixture::new();
    let connected = fixture.saved().session(&fixture.session).unwrap();
    assert_eq!(connected.status, SessionStatus::Connected);
    let sid = fixture.session.as_str();
    fixture.sweep_due();
    let database = fixture.root.path().join("project.sqlite3");
    let connection = rusqlite::Connection::open(&database).unwrap();
    connection.execute_batch("BEGIN IMMEDIATE").unwrap();
    let scope = ErrorScope::named("agentTransportFailed");
    let first = fixture.controller.stop_session_runtime(sid).unwrap_err();
    assert!(
        first
            .find_source::<sdable_core::session::SessionError>()
            .is_some_and(|error| error.is_project_begin_busy()),
        "{first:?}"
    );
    let first = scope.capture(first);
    assert_eq!(first.context["phase"], "recordCommit", "{first:?}");
    assert_eq!(first.context["closeStatus"], "failed");
    assert!(fixture.server.process.is_settled());
    assert!(fixture.controller.idle_close_pending(sid).unwrap());
    assert_eq!(
        fixture.saved().session(&fixture.session).unwrap().revision,
        connected.revision
    );
    let exit = fixture
        .controller
        .request_close_agent_connections(Duration::from_secs(3))
        .unwrap_err();
    assert_eq!(scope.capture(exit).error_id(), first.error_id());
    let repeated = fixture.controller.stop_session_runtime(sid).unwrap_err();
    assert_eq!(scope.capture(repeated).error_id(), first.error_id());
    connection.execute_batch("ROLLBACK").unwrap();
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .unwrap();
    let supervisor = crate::control_plane::task_supervisor::TaskSupervisor::new(
        runtime.handle().clone(),
        || {},
        |error| panic!("unexpected supervisor failure: {error:?}"),
    );
    let deadline = Instant::now() + Duration::from_secs(4);
    let retry = fixture
        .controller
        .request_stop_connections(
            &supervisor,
            crate::control_plane::shutdown::StopMode::Normal,
            deadline,
            true,
        )
        .unwrap();
    fixture.controller.stop_session_runtime(sid).unwrap();
    runtime.block_on(async {
        supervisor.wait_settled(deadline, true).await.unwrap();
        let report = retry.wait_settled(deadline).await;
        assert!(report.settled(), "{:?}", report.pending);
    });
    fixture.assert_preserved_and_released();
    assert_eq!(
        fixture.saved().session(&fixture.session).unwrap().revision,
        connected.revision + 1
    );
    assert_eq!(fixture.controller.connection_work_count().unwrap(), 0);
}

#[test]
fn supervised_app_exit_receives_idle_commit_even_after_observer_leaves() {
    use crate::control_plane::{shutdown::StopMode, task_supervisor::TaskSupervisor};
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .unwrap();
    for leave_observer in [false, true] {
        let fixture = RuntimeFixture::new();
        let errors = Arc::new(Mutex::new(Vec::new()));
        let reported = Arc::clone(&errors);
        let supervisor = TaskSupervisor::new(
            runtime.handle().clone(),
            || {},
            move |error| reported.lock().unwrap().push(error),
        );
        fixture.sweep_due();
        let deadline = Instant::now() + Duration::from_secs(4);
        let observation = fixture
            .controller
            .request_stop_connections(&supervisor, StopMode::Normal, deadline, false)
            .unwrap();
        let observation = if leave_observer {
            drop(observation);
            None
        } else {
            Some(observation)
        };
        runtime.block_on(async {
            assert!(supervisor.wait_settled(deadline, true).await.unwrap());
            if let Some(observation) = observation {
                let report = observation.wait_settled(deadline).await;
                assert!(report.settled(), "{:?}", report.pending);
            }
        });
        assert!(errors.lock().unwrap().is_empty());
        fixture.assert_preserved_and_released();
        assert_eq!(fixture.controller.connection_work_count().unwrap(), 0);
    }
}

#[test]
fn idle_completion_survives_runtime_invalidation_and_recent_session_removal() {
    for invalidate in [true, false] {
        let fixture = RuntimeFixture::new();
        fixture.sweep_due();
        assert!(matches!(
            fixture
                .host
                .wait_idle_close(
                    fixture.session.as_str(),
                    &fixture.server.process.instance_id,
                    Instant::now() + Duration::from_secs(3),
                )
                .unwrap(),
            IdleCloseState::ResourcesReleased
        ));
        if invalidate {
            fixture.controller.invalidate("opencode");
        } else {
            fixture.controller.drop_session(fixture.session.as_str());
        }
        fixture.sweep_due();
        fixture.assert_preserved_and_released();
        assert_eq!(fixture.controller.connection_work_count().unwrap(), 0);
    }
}

#[test]
fn idle_commit_failure_remains_retryable_after_runtime_invalidation() {
    let fixture = RuntimeFixture::new();
    fixture.sweep_due();
    assert!(matches!(
        fixture
            .host
            .wait_idle_close(
                fixture.session.as_str(),
                &fixture.server.process.instance_id,
                Instant::now() + Duration::from_secs(3),
            )
            .unwrap(),
        IdleCloseState::ResourcesReleased
    ));
    let original = fixture
        .server
        .process
        .remember_idle_commit_failure(ErrorInput::message("fixture disconnect commit failed"))
        .unwrap();
    fixture.controller.invalidate("opencode");
    let failure = fixture
        .controller
        .wait_for_idle_release(fixture.session.as_str(), false)
        .expect_err("invalidation must retain the original failed close");
    assert_eq!(
        ErrorScope::named("agentTransportFailed")
            .capture(failure)
            .error_id(),
        original.error_id()
    );
    fixture
        .controller
        .wait_for_idle_release(fixture.session.as_str(), true)
        .unwrap();
    fixture.assert_preserved_and_released();
    assert_eq!(fixture.controller.connection_work_count().unwrap(), 0);
}

#[test]
fn idle_completion_outlives_the_retired_host_without_retaining_its_other_servers() {
    let fixture = RuntimeFixture::new();
    let peer = fixture
        .host
        .ensure_session_server(
            "unrelated-peer",
            "",
            agents::AgentPermissionMode::RequestApproval,
        )
        .unwrap();
    let peer_ref = Arc::downgrade(&peer);
    drop(peer);
    fixture.sweep_due();
    let RuntimeFixture {
        root,
        controller,
        host,
        session,
        server,
    } = fixture;
    let host_ref = Arc::downgrade(&host);
    controller.invalidate("opencode");
    drop(host);
    assert!(
        host_ref.upgrade().is_none(),
        "completion does not retain the adapter Host"
    );
    assert!(
        peer_ref.upgrade().is_none(),
        "other servers follow normal Host retirement"
    );
    controller
        .wait_for_idle_release(session.as_str(), false)
        .unwrap();
    let store = SessionStore::load_project(
        &root.path().join("project.sqlite3"),
        &ProjectId::from("idle-reclamation".to_owned()),
    )
    .unwrap();
    let current = store.session(&session).unwrap();
    assert_eq!(current.status, SessionStatus::Disconnected);
    assert_eq!(
        current.provider_session_id.as_deref(),
        Some("original-provider")
    );
    assert!(server.process.is_settled());
    assert!(!controller.idle_close_pending(session.as_str()).unwrap());
    controller
        .close_agent_connections(Duration::from_secs(3))
        .unwrap();
    assert_eq!(controller.connection_work_count().unwrap(), 0);
}

#[test]
fn already_received_idle_completion_cannot_remove_new_use_or_disconnect_a_new_instance() {
    let fixture = RuntimeFixture::new();
    fixture.sweep_due();
    let old = fixture
        .controller
        .runtime
        .idle_closes()
        .unwrap()
        .pop()
        .unwrap();
    let use_guard = fixture
        .controller
        .begin_session_use(fixture.session.as_str())
        .unwrap();
    let replacement = fixture
        .host
        .ensure_session_server(
            fixture.session.as_str(),
            "",
            agents::AgentPermissionMode::RequestApproval,
        )
        .unwrap();
    assert_ne!(replacement.process.instance_id, old.snapshot.instance_id);
    {
        let mut store = fixture.controller.lock_session(&fixture.session).unwrap();
        let revision = store.session(&fixture.session).unwrap().revision;
        let mut next = store.clone();
        next.record_connection(
            &fixture.session,
            "replacement".into(),
            revision,
            SessionStatus::Connected,
            None,
        )
        .unwrap();
        store.persist(next).unwrap();
    }
    fixture.controller.commit_idle_release(&old).unwrap();
    assert!(
        fixture
            .controller
            .runtime
            .has_session_turn_work(fixture.session.as_str())
            .unwrap()
    );
    assert_eq!(
        fixture
            .controller
            .lock_session(&fixture.session)
            .unwrap()
            .session(&fixture.session)
            .unwrap()
            .status,
        SessionStatus::Connected
    );
    assert_eq!(
        fixture
            .host
            .session_runtime_snapshot(fixture.session.as_str())
            .unwrap()
            .unwrap()
            .instance_id,
        replacement.process.instance_id
    );
    drop(use_guard);
    fixture
        .controller
        .close_agent_connections(Duration::from_secs(3))
        .unwrap();
}

#[test]
fn history_admission_close_failure_is_cached_until_explicit_original_retry() {
    let fixture = RuntimeFixture::new();
    let sid = fixture.session.as_str();
    let workspace = fixture.root.path().to_str().unwrap();
    fixture
        .controller
        .finish_history_load(sid, Ok(Vec::new()))
        .unwrap();
    let loaded = fixture.controller.history_page(sid, None, 50).unwrap();
    assert!(matches!(loaded.history, crate::AgentHistoryStatus::Loaded));
    std::fs::write(fixture.root.path().join("refuse-close"), "refuse").unwrap();
    fixture.sweep_due();
    assert!(matches!(
        fixture
            .server
            .process
            .wait_idle_close(Instant::now() + Duration::from_secs(3))
            .unwrap(),
        IdleCloseState::Failed(_)
    ));

    let error = fixture
        .controller
        .begin_history_load(sid, "original-provider", workspace, true)
        .expect_err("failed close preparation must be part of this history result");
    let original = ErrorScope::named("list_agent_events").capture(error);
    let failed = fixture.controller.history_page(sid, None, 50).unwrap();
    assert!(matches!(
        failed.history,
        crate::AgentHistoryStatus::Unavailable {
            retryable: true,
            ..
        }
    ));
    assert_eq!(
        failed.history_snapshot_generation,
        loaded.history_snapshot_generation
    );
    let diagnostic = serde_json::to_value(failed.history_error.as_ref().unwrap()).unwrap();
    assert!(
        diagnostic
            .to_string()
            .contains(original.error_id().unwrap())
    );
    assert!(fixture.controller.idle_close_pending(sid).unwrap());
    let attempts = std::fs::read_to_string(fixture.root.path().join("close.log")).unwrap();

    assert!(
        !fixture
            .controller
            .begin_history_load(sid, "original-provider", workspace, false)
            .unwrap()
    );
    let passive = fixture.controller.history_page(sid, None, 50).unwrap();
    assert_eq!(
        serde_json::to_value(&passive.history).unwrap(),
        serde_json::to_value(&failed.history).unwrap()
    );
    assert_eq!(
        serde_json::to_value(passive.history_error).unwrap(),
        diagnostic
    );
    assert_eq!(
        std::fs::read_to_string(fixture.root.path().join("close.log")).unwrap(),
        attempts
    );
    assert!(!fixture.server.process.is_settled());

    std::fs::remove_file(fixture.root.path().join("refuse-close")).unwrap();
    assert!(
        fixture
            .controller
            .begin_history_load(sid, "original-provider", workspace, true)
            .unwrap()
    );
    assert!(fixture.server.process.is_settled());
    assert!(!fixture.controller.idle_close_pending(sid).unwrap());
    fixture
        .controller
        .finish_history_load(sid, Ok(Vec::new()))
        .unwrap();
    let restored = fixture.controller.history_page(sid, None, 50).unwrap();
    assert!(matches!(
        restored.history,
        crate::AgentHistoryStatus::Loaded
    ));
    assert!(restored.history_error.is_none());
    assert!(restored.history_snapshot_generation > failed.history_snapshot_generation);
    assert_eq!(
        fixture
            .controller
            .lock_session(&fixture.session)
            .unwrap()
            .session(&fixture.session)
            .unwrap()
            .provider_session_id
            .as_deref(),
        Some("original-provider")
    );
    fixture
        .controller
        .close_agent_connections(Duration::from_secs(3))
        .unwrap();
}

#[test]
fn committed_idle_owner_does_not_block_reacquisition_after_invalidation() {
    let fixture = RuntimeFixture::new();
    let runtime = &fixture.controller.runtime;
    let session = fixture.session.as_str();
    let permission = agents::AgentPermissionMode::RequestApproval;
    let mode = || runtime.history_read_mode("opencode", session, "", permission);
    assert_eq!(mode().unwrap(), AgentHistoryReadMode::FullReplay);
    fixture.sweep_due();
    fixture
        .controller
        .wait_for_idle_release(session, false)
        .unwrap();
    fixture.assert_preserved_and_released();
    runtime.invalidate("opencode", || {});
    let script = fixture.root.path().join("idle-owner.mjs");
    let code = std::fs::read_to_string(&script).unwrap();
    std::fs::write(&script,format!("{code}\n{}",r#"
input.on('line',line=>{
  const {method,id,params}=JSON.parse(line);
  if(method==='session/load'){
    appendFileSync('restored.log',params.sessionId+'\n');
    send(id,{configOptions:[{id:'mode',category:'mode',type:'select',currentValue:'plan',options:[{value:'plan',name:'Plan'},{value:'build',name:'Build'}]}]});
  }
  if(method==='session/prompt'){
    appendFileSync('restored.log',params.prompt[0].text+'\n');
    send(id,{stopReason:'end_turn'});
  }
});
"#)).unwrap();
    let next = Arc::new(
        AcpHost::start_owned(fixture.host.config.clone(), runtime.owners.clone()).unwrap(),
    );
    runtime.acp.lock().unwrap().insert("opencode".into(), next);
    let after = mode();
    eprintln!(
        "P06 idle committed={} new mode={after:?}",
        fixture.server.process.instance_id
    );
    assert_eq!(after.unwrap(), AgentHistoryReadMode::FullReplay);
    let request = AgentTurnRequest {
        prompt: "fresh",
        cwd: fixture.root.path(),
        provider_title: None,
        provider_session_id: Some("original-provider"),
        fork_before_turn_id: None,
        permission_mode: permission,
        permission_handler: None,
        elicitation_handler: None,
        writable_roots: &[],
        model: None,
        reasoning_effort: None,
        service_tier: None,
        images: &[],
        image_offsets: &[],
        cancel: mpsc::channel().1,
        dynamic_tools: &[],
    };
    let output = runtime
        .run_turn(session, "opencode", request, || Ok(()), |_| {})
        .unwrap();
    assert_eq!(
        output.provider_session_id.as_deref(),
        Some("original-provider")
    );
    fixture.controller.stop_session_runtime(session).unwrap();
    assert_eq!(
        std::fs::read_to_string(fixture.root.path().join("restored.log")).unwrap(),
        "original-provider\nfresh\n"
    );
}
