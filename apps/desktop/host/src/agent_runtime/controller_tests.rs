#![cfg(test)]
use super::*;
use std::fs;

#[cfg(unix)]
fn make_executable(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let mut permissions = fs::metadata(path).expect("script metadata").permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(path, permissions).expect("executable test script");
}

#[test]
fn controller_allows_one_active_turn_per_session_and_projects_it() {
    let project_id = ProjectId::from("project:one".to_string());
    let change_id = sdable_core::authority::ChangeId::from("change:one".to_string());
    let mut store = SessionStore::default();
    let session_id = store
        .open_change_session(
            &project_id,
            change_id.clone(),
            Vec::new(),
            sdable_core::authority::Stage::Running,
            None,
            "codex".to_string(),
            "open-live-turn".to_string(),
        )
        .expect("open session")
        .id;
    let peer_session_id = store
        .open_change_session(
            &project_id,
            change_id,
            Vec::new(),
            sdable_core::authority::Stage::Running,
            None,
            "codex".to_string(),
            "open-peer-turn".to_string(),
        )
        .expect("open peer session")
        .id;
    let directory = tempfile::tempdir().unwrap();
    let store_path = directory.path().join("sessions.sqlite3");
    SessionStore::create_project_database(&store_path, &project_id, &store).unwrap();
    let controller = Arc::new(SessionController::new());
    controller
        .register(&project_id, store_path.clone())
        .unwrap();
    let (cancel, cancelled) = mpsc::channel();
    let guard = controller
        .register_turn(
            "stream:one".to_string(),
            project_id.clone(),
            session_id.clone(),
            "gpt-one".to_string(),
            Some("high".to_string()),
            Some("fast".to_string()),
            Some("requestApproval".to_string()),
            sdable_core::session::TurnId::from("turn:one".to_string()),
            "fingerprint-one".to_string(),
            "assistant:one".to_string(),
            cancel,
        )
        .expect("register turn");
    assert_eq!(
        controller
            .inspect_session_turn(&session_id, |_, turn| Ok(turn.cloned()))
            .unwrap(),
        Some(sdable_core::session::TurnId::from("turn:one".to_string()))
    );
    assert_eq!(
        controller
            .inspect_session_turn(&peer_session_id, |_, turn| Ok(turn.cloned()))
            .unwrap(),
        None
    );
    controller
        .bind_opened_provider_session(
            session_id.as_str(),
            "provider-before-prompt",
            directory.path(),
        )
        .expect("persist Provider identity before prompt dispatch");
    let durable = SessionStore::read_project_snapshot(&store_path, &project_id)
        .unwrap()
        .session(&session_id)
        .unwrap();
    assert_eq!(
        durable.provider_session_id.as_deref(),
        Some("provider-before-prompt")
    );
    assert_eq!(
        durable.provider_workspace.as_deref(),
        Some(directory.path().to_str().unwrap())
    );
    assert!(controller.has_active_adapter_turn("codex").unwrap());
    let mut changed = false;
    assert!(
        controller
            .with_idle_adapter("codex", || {
                changed = true;
                Ok(())
            })
            .is_err()
    );
    assert!(
        !changed,
        "rejection must happen before any configuration write"
    );
    assert!(controller.with_idle_connector("codex", || Ok(())).is_err());
    assert_eq!(cancelled.try_recv(), Err(mpsc::TryRecvError::Empty));
    assert_eq!(
        controller.with_idle_connector("claude", || Ok(7)).unwrap(),
        7
    );
    assert_eq!(controller.with_idle_adapter("claude", || Ok(7)).unwrap(), 7);
    let (duplicate_cancel, _) = mpsc::channel();
    assert!(
        controller
            .register_turn(
                "stream:two".to_string(),
                project_id.clone(),
                session_id.clone(),
                "gpt-two".to_string(),
                None,
                None,
                None,
                sdable_core::session::TurnId::from("turn:two".to_string()),
                "fingerprint-two".to_string(),
                "assistant:two".to_string(),
                duplicate_cancel,
            )
            .is_err()
    );
    let (duplicate_key_cancel, _) = mpsc::channel();
    assert!(
        controller
            .register_turn(
                "stream:one".to_string(),
                project_id.clone(),
                peer_session_id.clone(),
                "gpt-peer".to_string(),
                None,
                None,
                None,
                sdable_core::session::TurnId::from("turn:duplicate-key".to_string()),
                "fingerprint:duplicate-key".to_string(),
                "assistant:duplicate-key".to_string(),
                duplicate_key_cancel,
            )
            .is_err()
    );
    let (peer_cancel, peer_cancelled) = mpsc::channel();
    let peer_guard = controller
        .register_turn(
            "stream:peer".to_string(),
            project_id.clone(),
            peer_session_id.clone(),
            "gpt-peer".to_string(),
            None,
            None,
            None,
            sdable_core::session::TurnId::from("turn:peer".to_string()),
            "fingerprint-peer".to_string(),
            "assistant:peer".to_string(),
            peer_cancel,
        )
        .expect("a different Session can run concurrently");
    controller
        .signal_sessions(&[peer_session_id.clone()])
        .expect("cancel selected session");
    assert_eq!(peer_cancelled.try_recv(), Ok(()));
    assert_eq!(cancelled.try_recv(), Err(mpsc::TryRecvError::Empty));
    assert!(controller.any_session_active(&[peer_session_id.clone()]));
    drop(peer_guard);
    assert!(!controller.any_session_active(&[peer_session_id]));
    assert!(controller.has_active_turn(session_id.as_str()));

    guard.mark_running().unwrap();
    controller
        .mark_session_turn_dispatched(session_id.as_str())
        .unwrap();
    assert_eq!(
        controller
            .snapshot(&project_id)
            .unwrap()
            .session(&session_id)
            .unwrap()
            .status,
        sdable_core::session::SessionStatus::Connected
    );
    controller
        .update_snapshot(
            session_id.as_str(),
            &AgentTurnSnapshot {
                acp_message_parts: Default::default(),
                provider_duration_ms: None,
                internal_retry: None,
                provider_turns: Vec::new(),
                native_tool_bindings: Vec::new(),
                tool_invocation_bindings: Vec::new(),
                context_preparation: None,
                parts: vec![sdable_core::session::SessionMessagePart {
                    provider_turn_id: None,
                    provider_item_id: None,
                    activity_kind: None,
                    message_phase: None,
                    id: "text:one".to_string(),
                    kind: SessionMessagePartKind::Text,
                    text: "still working".to_string(),
                    content: None,
                    tool_name: None,
                    tool_data: None,
                    arguments: None,
                    arguments_truncated: false,
                    result: None,
                    result_truncated: false,
                    action_execution_id: None,
                    status: SessionMessagePartStatus::Running,
                }],
            },
        )
        .unwrap();
    let event = controller
        .history_messages(session_id.as_str())
        .unwrap()
        .0
        .into_iter()
        .find(|event| event.event_id == "assistant:one")
        .expect("live projection");
    assert_eq!(event.event_id, "assistant:one");
    assert_eq!(event.sequence, 0);
    assert_eq!(event.content, "still working");
    assert_eq!(
        controller
            .signal_project_turns(&project_id)
            .expect("signal project"),
        vec![session_id.as_str().to_string()]
    );
    assert_eq!(cancelled.try_recv(), Ok(()));

    let waiting = Arc::clone(&controller);
    let waiting_session = session_id.clone();
    let waiter = std::thread::spawn(move || {
        waiting
            .wait_for_sessions_inactive(&[waiting_session], Duration::from_secs(1))
            .expect("wait for inactive session")
    });
    std::thread::sleep(Duration::from_millis(10));
    drop(guard);
    assert!(waiter.join().expect("join session waiter"));
    assert!(!controller.has_active_turn(session_id.as_str()));
    assert!(!controller.has_active_adapter_turn("codex").unwrap());
    assert_eq!(controller.with_idle_adapter("codex", || Ok(9)).unwrap(), 9);
    assert_eq!(
        controller.history_messages(session_id.as_str()).unwrap().0[0].content,
        "still working"
    );
}

#[test]
fn failed_claim_commit_leaves_neither_human_event_nor_turn_in_memory() {
    let project_id = ProjectId::from("project:claim-failure".to_string());
    let mut store = SessionStore::default();
    let session = store
        .open_global_session(
            &project_id,
            sdable_core::session::SessionSpace::Changes,
            "codex".to_string(),
            "open-claim-failure".to_string(),
        )
        .unwrap();
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("sessions.sqlite3");
    SessionStore::create_project_database(&path, &project_id, &store).unwrap();
    let controller = Arc::new(SessionController::new());
    controller.register(&project_id, path.clone()).unwrap();
    let db = rusqlite::Connection::open(&path).unwrap();
    db.execute_batch("BEGIN IMMEDIATE;").unwrap();
    let (cancel, _) = mpsc::channel();
    let result = controller.register_turn_with_human_event(
        "stream:claim-failure".to_string(),
        project_id,
        session.id.clone(),
        "model".to_string(),
        None,
        None,
        Some("requestApproval".to_string()),
        sdable_core::session::TurnId::from("turn:claim-failure".to_string()),
        "fingerprint-claim-failure".to_string(),
        "assistant:claim-failure".to_string(),
        Some(SessionEvent {
            image_offsets: Vec::new(),
            provider_duration_ms: None,
            provider_turns: Vec::new(),
            images: Vec::new(),
            source: None,
            event_id: "human:claim-failure".to_string(),
            sequence: 0,
            kind: SessionEventKind::UserMessage,
            content: "do not partially accept me".to_string(),
            parts: Vec::new(),
            provider_turn_id: None,
            interrupted: false,
            replaces_event_id: None,
        }),
        None,
        cancel,
    );
    assert!(result.is_err());
    assert!(!controller.has_active_turn(session.id.as_str()));
    db.execute_batch("ROLLBACK;").unwrap();
    let snapshot = controller.snapshot(&session.project_id).unwrap();
    assert!(snapshot.anchors_for_session(&session.id).is_empty());
    assert!(snapshot.turns_for_session(&session.id).is_empty());
}

#[cfg(unix)]
#[test]
fn codex_profile_reuses_one_initialized_acp_server() {
    let temporary_root = tempfile::Builder::new()
        .prefix("sdable-codex-host-")
        .tempdir()
        .unwrap();
    let root = temporary_root.path().to_path_buf();

    let executable = root.join("fake-codex-acp.mjs");
    let counter = root.join("initializations");
    fs::write(
            &executable,
            format!(
                r#"import {{ appendFileSync }} from 'node:fs';
import {{ createInterface }} from 'node:readline';
const lines = createInterface({{ input: process.stdin }});
lines.on('line', (line) => {{
  const request = JSON.parse(line);
  if (request.method === 'initialize') {{
    appendFileSync('{}', 'initialized\n');
    process.stdout.write(JSON.stringify({{ jsonrpc: '2.0', id: request.id, result: {{ protocolVersion: 1, agentInfo: {{ name: '@agentclientprotocol/codex-acp', version: 'test' }}, agentCapabilities: {{}} }} }}) + '\n');
  }} else if (request.method === 'session/new') {{
    process.stdout.write(JSON.stringify({{ jsonrpc: '2.0', id: request.id, result: {{ sessionId: 'codex:one', configOptions: [] }} }}) + '\n');
  }} else if (request.method === 'session/set_mode') {{
    process.stdout.write(JSON.stringify({{ jsonrpc: '2.0', id: request.id, result: {{}} }}) + '\n');
  }}
}});
"#,
                counter.display()
            ),
        )
        .expect("fake Codex Host");
    crate::agent_runtime::acp_profiles::install_fixture_managed_entry(&root);
    let supervisor = AgentRuntimeSupervisor::default();
    supervisor
        .prepare(
            "codex",
            Path::new("/bin/true"),
            None,
            Some(Path::new("node")),
            Some(&executable),
            Some(&root.join("mcp-host.mjs")),
            None,
        )
        .expect("first preparation");
    assert!(supervisor.is_connected("codex"));
    supervisor
        .prepare(
            "codex",
            Path::new("/bin/true"),
            None,
            Some(Path::new("node")),
            Some(&executable),
            Some(&root.join("mcp-host.mjs")),
            None,
        )
        .expect("second preparation");
    assert_eq!(
        fs::read_to_string(&counter)
            .expect("initialization counter")
            .lines()
            .count(),
        1
    );
    supervisor.invalidate("codex", || {});
    assert!(!supervisor.is_connected("codex"));
    drop(supervisor);
    temporary_root.close().expect("temporary Host cleanup");
}

#[cfg(unix)]
mod native_acp;

#[test]
fn stop_terminal_turn_is_idempotent_and_action_receipt_survives_guard_release() {
    use sdable_core::session::{AgentTurnOutcome, SessionSpace, TurnId};
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("sessions.sqlite3");
    let project = ProjectId::from("project:stop".to_string());
    let mut store = SessionStore::default();
    let session = store
        .open_global_session(
            &project,
            SessionSpace::Changes,
            "codex".into(),
            "open".into(),
        )
        .unwrap();
    SessionStore::create_project_database(&path, &project, &store).unwrap();
    let controller = Arc::new(SessionController::new());
    controller.register(&project, path.clone()).unwrap();
    let (cancel, cancelled) = mpsc::channel();
    let mut guard = controller
        .register_turn(
            "stream:stop".into(),
            project,
            session.id.clone(),
            "model".into(),
            None,
            None,
            None,
            TurnId::from("turn:stop".to_string()),
            "fingerprint".into(),
            "assistant:stop".into(),
            cancel,
        )
        .unwrap();
    guard.bind_turn_receipt("outer-action".into()).unwrap();
    guard.mark_running().unwrap();
    controller.cancel_turn(session.id.as_str()).unwrap();
    cancelled.recv_timeout(Duration::from_secs(1)).unwrap();
    let terminal = guard
        .settle(SessionTurnSettlement::Completed(TurnOutputSettlement {
            assistant_event_id: "assistant:stop".into(),
            assistant_message: String::new(),
            parts: Vec::new(),
            provider_turn_id: None,
            provider_turns: Vec::new(),
            correction: None,
        }))
        .unwrap();
    assert_eq!(terminal.outcome, Some(AgentTurnOutcome::Interrupted));
    controller.cancel_turn(session.id.as_str()).unwrap();
    drop(guard);
    controller.cancel_turn(session.id.as_str()).unwrap();
    let reloaded = SessionStore::load_project(&path, &session.project_id).unwrap();
    assert_eq!(reloaded.turn(&terminal.id), Some(terminal));
    assert_eq!(reloaded.pending_terminal_receipts().len(), 1);
    assert_eq!(controller.active_turn_count(), 0);
}
