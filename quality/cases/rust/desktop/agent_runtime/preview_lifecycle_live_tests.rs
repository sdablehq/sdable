#![cfg(test)]
use super::*;
use crate::{
    commands::{AttemptStopMode, close_attempt_services_admitted},
    control_plane::{
        create_test_project_file,
        preview::{PreviewConsumerKind, PreviewController, environment},
    },
    preview_provider::PreviewProviderRegistry,
    resource_owner,
};
use sdable_core::{
    authority::{AttemptId, ChangeId},
    runtime::ServiceRuntimeRef,
    runtime::{
        AttemptServiceBinding, ChangeRuntimeSelection, ProjectServiceConfiguration, RuntimeStore,
        ServiceBundleReference, ServiceRuntimeState,
    },
    runtime_instance::RuntimePresentationKind,
    session::{AgentTurnStatus, TurnId},
};

struct OwnedResource(resource_owner::ResourceTicket);
impl Drop for OwnedResource {
    fn drop(&mut self) {
        let _ = resource_owner::stop(&self.0, resource_owner::CloseMode::Explicit);
    }
}

struct OwnedTurnTransport {
    sessions: Arc<SessionController>,
    session: SessionId,
    cancel: mpsc::Sender<()>,
    release: mpsc::Sender<()>,
    done: mpsc::Sender<()>,
    worker: Option<thread::JoinHandle<()>>,
    watchdog: Option<thread::JoinHandle<()>>,
}
impl Drop for OwnedTurnTransport {
    fn drop(&mut self) {
        let _ = self.release.send(());
        let _ = self.cancel.send(());
        let _ = self.done.send(());
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
        if let Some(watchdog) = self.watchdog.take() {
            let _ = watchdog.join();
        }
        mcp_registry::clear(self.session.as_str());
        self.sessions.invalidate("codex");
    }
}

#[test]
#[ignore = "requires installed Codex ACP, credentials and network access"]
fn real_codex_turn_continues_after_host_stops_owned_preview_service() {
    let executable =
        PathBuf::from(std::env::var_os("SDABLE_CODEX_EXECUTABLE").expect("installed Codex CLI"));
    let connector = PathBuf::from(
        std::env::var_os("SDABLE_CODEX_ACP_CONNECTOR").expect("installed Codex ACP connector"),
    );
    let node =
        PathBuf::from(std::env::var_os("SDABLE_NODE_EXECUTABLE").unwrap_or_else(|| "node".into()));
    let bridge = Path::new(env!("CARGO_MANIFEST_DIR")).join("../.runtime/sdable-mcp-host.mjs");
    assert!(executable.is_file() && connector.is_file() && bridge.is_file());
    let root = tempfile::tempdir().unwrap();
    let project = ProjectId::from("live-preview-lifecycle".to_owned());
    let change = ChangeId::from("change:live-preview-lifecycle".to_owned());
    let attempt = AttemptId::from("test:live-preview-lifecycle".to_owned());
    let mut runtime = RuntimeStore::default();
    let service = runtime
        .create_service(
            project.clone(),
            ProjectServiceConfiguration {
                format_version: 1,
                name: "Owned POSIX Preview Service".into(),
                bundle: ServiceBundleReference {
                    id: "web".into(),
                    version: "1".into(),
                    digest: "a".repeat(64),
                },
                configuration: json!({}),
                depends_on_service_ids: vec![],
                presentation: Some(RuntimePresentationKind::EmbeddedWeb),
                timeout_seconds: 5,
            },
        )
        .unwrap();
    runtime
        .set_selection(ChangeRuntimeSelection {
            project_id: project.clone(),
            change_id: change.clone(),
            inherit_project_defaults: false,
            selected_service_ids: vec![service.id.clone()],
            revision: 1,
            updated_at_ms: 1,
        })
        .unwrap();
    let basis = runtime
        .create_runtime_basis(&project, &change, attempt.clone(), Some("node".into()), 1)
        .unwrap();
    let mut binding = AttemptServiceBinding::new(&basis, &service, root.path().into());
    binding.state = ServiceRuntimeState::Ready;
    runtime.put_binding(binding.clone());
    let runtime_path = root.path().join("runtime.sqlite3");
    create_test_project_file(&runtime_path, &project, runtime);
    let previews = Arc::new(PreviewController::new());
    previews.register(&project, runtime_path).unwrap();
    let providers = Arc::new(PreviewProviderRegistry::new(
        root.path().into(),
        crate::application_configuration::test_preview_configuration(),
    ));
    let scope = crate::service_bundle::resource_scope(root.path(), &binding);
    let resource = OwnedResource(resource_owner::prepare(scope.clone()).unwrap());
    resource_owner::spawn_process(
        &resource.0,
        "printf 'live retained log\\n'; exec sleep 300",
        root.path(),
        &[],
        &scope.run_directory.join("runtime.log"),
    )
    .unwrap();
    let before = resource_owner::observe(&resource.0).unwrap();
    assert_eq!(before.phase, resource_owner::ResourcePhase::Spawned);
    assert!(
        !before.members.is_empty(),
        "the production owner must have a real process"
    );
    let instance = ServiceRuntimeRef::new(attempt.clone(), service.id.clone());
    previews
        .acquire_activity(
            root.path(),
            &project,
            &instance,
            PreviewConsumerKind::AgentCapture,
        )
        .unwrap();

    let mut session_store = SessionStore::default();
    let session = session_store
        .open_global_session(
            &project,
            sdable_core::session::SessionSpace::Changes,
            "codex".into(),
            "live-preview-open".into(),
        )
        .unwrap();
    let session_path = root.path().join("session.sqlite3");
    SessionStore::create_project_database(&session_path, &project, &session_store).unwrap();
    let sessions = Arc::new(SessionController::new());
    sessions.register(&project, session_path).unwrap();
    sessions
        .prepare(
            "codex",
            &executable,
            None,
            Some(&node),
            Some(&connector),
            Some(&bridge),
            None,
        )
        .unwrap();
    let (entered_tx, entered_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    let release_rx = Mutex::new(release_rx);
    let calls = Arc::new(AtomicU64::new(0));
    let tool_calls = calls.clone();
    let tool_previews = previews.clone();
    let tool_providers = providers.clone();
    let tool_project = project.clone();
    let tool_change = change.clone();
    let tool_attempt = attempt.clone();
    let tools = vec![agents::DynamicTool {
        effects: agents::ToolEffects::read_only(None), name: agents::ToolName::test("sdable_preview_lifecycle_status"),
        description: "Read current Host service state, retained logs and configured Preview context. The first call waits for the test Host to stop its owned service.".into(),
        input_schema: json!({"type":"object","additionalProperties":false,"properties":{}}),
        action_execution_id: None,
        handler: agents::tool_handler(move |_| {
            let Some(_usage) = tool_previews.observe_resources(&tool_project, &tool_attempt)? else {
                return Ok(json!({"available": false}));
            };
            if tool_calls.fetch_add(1, Ordering::SeqCst) == 0 {
                entered_tx.send(()).map_err(ErrorInput::source)?;
                release_rx.lock().unwrap().recv_timeout(Duration::from_secs(30)).map_err(ErrorInput::from)?;
            }
            let runtime = tool_previews.snapshot(&tool_project)?;
            let context = environment::from_runtime(&runtime, &tool_project, &tool_change, Some(&tool_attempt), |binding| tool_providers.browser_view(binding));
            let services = runtime.bindings_for_attempt(&tool_attempt);
            let logs = services.iter().flat_map(|binding| tool_providers.logs(binding, &Default::default())).collect::<Vec<_>>();
            assert!(logs.iter().all(|batch| batch.error.is_none()));
            assert!(logs.iter().any(|batch| batch.content.contains("live retained log")));
            Ok(json!({"services":services,"previewContext":context,"logs":logs}))
        }),
    }];
    publish_turn_tools(session.id.as_str(), Arc::new(tools.clone()));
    let (cancel, receiver) = mpsc::channel();
    let timeout_cancel = cancel.clone();
    let cleanup_cancel = cancel.clone();
    let cancelled = Arc::new(AtomicBool::new(false));
    let watchdog_cancelled = cancelled.clone();
    let (watchdog_done_tx, watchdog_done_rx) = mpsc::channel();
    let watchdog = thread::spawn(move || {
        if watchdog_done_rx
            .recv_timeout(Duration::from_secs(180))
            .is_err()
        {
            watchdog_cancelled.store(true, Ordering::SeqCst);
            let _ = timeout_cancel.send(());
        }
    });
    let turn_id = TurnId::from("turn:live-preview-stop".to_owned());
    let mut guard = sessions
        .register_turn(
            "preview:live".into(),
            project.clone(),
            session.id.clone(),
            "default".into(),
            None,
            None,
            Some("requestApproval".into()),
            turn_id.clone(),
            "synthetic-input".into(),
            "assistant:live-preview-stop".into(),
            cancel,
        )
        .unwrap();
    guard.mark_running().unwrap();
    let work = sessions.begin_turn_work(session.id.as_str()).unwrap();
    let cwd = root.path().to_path_buf();
    let (output_tx, output_rx) = mpsc::channel();
    let worker = thread::spawn(move || {
        let output = work.run_turn_with_rework("codex", AgentTurnRequest {
                                                                             image_offsets: &[],
            elicitation_handler: None,
            cwd: &cwd,
            prompt: "This is an isolated Preview lifecycle check. Call sdable_preview_lifecycle_status twice in sequence, waiting for each result. The Host will stop its own service during the first call. After the second result, report the actual service state and whether Preview capability is still configured, ending with SDABLE_PREVIEW_TURN_CONTINUED. Do not use shell, file, web or other tools.",
            provider_title: Some("Sdable Preview lifecycle verification"), provider_session_id: None,
            fork_before_turn_id: None, permission_mode: agents::AgentPermissionMode::RequestApproval,
            permission_handler: None,  writable_roots: &[], model: None, reasoning_effort: Some("low"),
            service_tier: None, images: &[], cancel: receiver, dynamic_tools: &tools,
        }, None, |_| {});
        let _ = output_tx.send(output);
    });
    let mut transport = OwnedTurnTransport {
        sessions: sessions.clone(),
        session: session.id.clone(),
        cancel: cleanup_cancel,
        release: release_tx.clone(),
        done: watchdog_done_tx.clone(),
        worker: Some(worker),
        watchdog: Some(watchdog),
    };
    entered_rx
        .recv_timeout(Duration::from_secs(120))
        .expect("real Codex must enter the Host status tool");
    assert_eq!(
        sessions
            .snapshot(&project)
            .unwrap()
            .turn(&turn_id)
            .unwrap()
            .status,
        AgentTurnStatus::Running
    );
    assert!(
        !resource_owner::observe(&resource.0)
            .unwrap()
            .members
            .is_empty(),
        "the child is still alive while the real Turn is active, immediately before common stop"
    );
    let stopped = {
        let _lease = previews.begin_stop_lifecycle(&attempt).unwrap();
        close_attempt_services_admitted(
            &previews,
            &providers,
            root.path(),
            &project,
            &attempt,
            AttemptStopMode::Explicit,
            None,
        )
        .unwrap()
        .require_settled()
        .unwrap()
    };
    assert_eq!(stopped[0].state, ServiceRuntimeState::Stopped);
    let after = resource_owner::observe(&resource.0).unwrap();
    assert_eq!(after.phase, resource_owner::ResourcePhase::Stopped);
    assert!(
        after.members.is_empty(),
        "normal common stop must settle the actual process group"
    );
    assert_eq!(
        sessions
            .snapshot(&project)
            .unwrap()
            .turn(&turn_id)
            .unwrap()
            .status,
        AgentTurnStatus::Running
    );
    assert!(
        !cancelled.load(Ordering::SeqCst),
        "normal Preview stop did not invoke the test timeout cancellation"
    );
    release_tx.send(()).unwrap();
    let output = output_rx
        .recv_timeout(Duration::from_secs(120))
        .expect("same real Turn must finish after stop")
        .expect("real Codex ACP Turn");
    let _ = watchdog_done_tx.send(());
    transport.watchdog.take().unwrap().join().unwrap();
    transport.worker.take().unwrap().join().unwrap();
    mcp_registry::clear(session.id.as_str());
    assert!(!output.interrupted);
    assert!(
        calls.load(Ordering::SeqCst) >= 2,
        "same Turn queried fresh Host facts after service settlement"
    );
    assert!(
        output
            .assistant_message
            .contains("SDABLE_PREVIEW_TURN_CONTINUED")
    );
    assert!(!cancelled.load(Ordering::SeqCst));
    guard.mark_settling().unwrap();
    sessions
        .set_final_history_assistant(
            session.id.as_str(),
            "assistant:live-preview-stop",
            output.assistant_message.clone(),
            output.parts.clone(),
        )
        .unwrap();
    sessions
        .finish_history_assistant(
            session.id.as_str(),
            "assistant:live-preview-stop",
            false,
            output.provider_turn_id.clone(),
        )
        .unwrap();
    {
        let mut current = sessions.lock(&project).unwrap();
        let mut committed = current.clone();
        committed
            .finish_turn(
                &turn_id,
                AgentTurnStatus::Completed,
                output.provider_turn_id,
                None,
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_millis() as u64,
            )
            .unwrap();
        current.persist(committed).unwrap();
    }
    guard.mark_terminal_persisted_for_test();
    drop(guard);
    assert_eq!(
        sessions
            .snapshot(&project)
            .unwrap()
            .turn(&turn_id)
            .unwrap()
            .status,
        AgentTurnStatus::Completed
    );
    let (next_cancel, _next_receiver) = mpsc::channel();
    let _next = sessions
        .register_turn(
            "preview:next".into(),
            project.clone(),
            session.id.clone(),
            "default".into(),
            None,
            None,
            Some("requestApproval".into()),
            TurnId::from("turn:after-preview-stop".to_owned()),
            "next-input".into(),
            "assistant:after-preview-stop".into(),
            next_cancel,
        )
        .unwrap();
    let context = environment::from_runtime(
        &previews.snapshot(&project).unwrap(),
        &project,
        &change,
        Some(&attempt),
        |_| panic!("stopped environment must not probe"),
    );
    assert_eq!(context.services.len(), 1);
    assert_eq!(
        context.services[0].state,
        Some(ServiceRuntimeState::Stopped)
    );
    let proof = json!({"boundary":"isolated production Host common stop + real POSIX child + SessionController + real Codex ACP", "turnActiveDuringStop":true,"normalStopCancelledTurn":false,"processGroupSettled":true,"sameTurnToolCalls":calls.load(Ordering::SeqCst),"retainedLogsReadWithOwnerUse":true,"turnCompleted":true,"nextTurnRegistered":true,"previewContext":context,"nativeWindowVerified":false,"wryCommandWrapperVerified":false});
    let proof_path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../target/attempt-runtime-lifecycle/live-preview-proof.json");
    std::fs::write(&proof_path, serde_json::to_vec_pretty(&proof).unwrap()).unwrap();
    println!(
        "Real Preview lifecycle: service process settled, Turn stayed Active, {} status calls, same Turn Completed, next Turn registered",
        calls.load(Ordering::SeqCst)
    );
    sessions.invalidate("codex");
}
