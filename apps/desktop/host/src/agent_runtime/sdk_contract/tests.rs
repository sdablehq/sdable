#![cfg(test)]
use super::*;
use crate::agent_runtime::{AgentRuntimeSupervisor, PreparedAgentInput};
use crate::agents::{AgentPermissionMode, AgentTurnRequest};
use sdable_core::session::{SessionEventKind, SessionMessagePartKind, SessionMessageSource};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread;
use std::time::Instant;

const ADAPTER: &str = "sdk-contract";

struct Fixture {
    supervisor: Arc<AgentRuntimeSupervisor>,
    root: tempfile::TempDir,
}

fn fixture(config: SdkContractConfig) -> Fixture {
    let root = tempfile::Builder::new()
        .prefix("sdable-sdk-contract-")
        .tempdir()
        .unwrap();
    let supervisor = Arc::new(AgentRuntimeSupervisor::default());
    supervisor
        .prepare_sdk_contract(ADAPTER, config)
        .expect("SDK contract preparation");
    Fixture { supervisor, root }
}

fn host(fixture: &Fixture) -> Arc<SdkContractHost> {
    fixture
        .supervisor
        .sdk_contract_host(ADAPTER)
        .unwrap()
        .expect("SDK contract Host")
}

#[test]
fn registered_official_sdk_path_assembles_an_sdk_binding() {
    let supervisor = AgentRuntimeSupervisor::default();
    supervisor
        .prepare(
            ADAPTER,
            Path::new("/bin/true"),
            None,
            None,
            None,
            Some(Path::new("/tmp/mcp-host.mjs")),
            None,
        )
        .expect("registered SDK preparation");
    let host = supervisor.sdk_host(ADAPTER).unwrap().expect("SDK binding");
    assert!(host.is_initialized());
    assert!(
        supervisor.acp.lock().unwrap().get(ADAPTER).is_none(),
        "the registered access path must not start an ACP Host"
    );
    assert!(supervisor.is_connected(ADAPTER));
}

fn prepared_input() -> PreparedAgentInput {
    PreparedAgentInput::new(
        sdable_core::session_context::AgentInput {
            instructions: "Sdable instruction".into(),
            context: serde_json::json!({ "guide": "value" }),
            user_message: "Hello SDK".into(),
        },
        crate::agent_runtime::AgentInputBinding {
            session_id: "session:one".into(),
            turn_id: "turn:one".into(),
            user_event_id: "user:one".into(),
        },
        crate::agent_runtime::AgentInputDisplay {
            kind: SessionEventKind::UserMessage,
            source: SessionMessageSource::Composer,
            display_text: None,
            image_count: 0,
            image_offsets: Vec::new(),
            human_input: None,
        },
    )
    .expect("prepared Agent input")
}

fn request<'a>(
    cwd: &'a std::path::Path,
    prompt: &'a str,
    cancel: std::sync::mpsc::Receiver<()>,
) -> AgentTurnRequest<'a> {
    AgentTurnRequest {
        cwd,
        prompt,
        provider_title: None,
        provider_session_id: None,
        fork_before_turn_id: None,
        permission_mode: AgentPermissionMode::RequestApproval,
        permission_handler: None,
        elicitation_handler: None,
        writable_roots: &[],
        model: Some("sdk-model"),
        reasoning_effort: None,
        service_tier: None,
        images: &[],
        image_offsets: &[],
        cancel,
        dynamic_tools: &[],
    }
}

fn prepared_request<'a>(
    cwd: &'a std::path::Path,
    prompt: &'a PreparedAgentInput,
    cancel: std::sync::mpsc::Receiver<()>,
) -> AgentTurnRequest<'a, &'a PreparedAgentInput> {
    AgentTurnRequest {
        cwd,
        prompt,
        provider_title: None,
        provider_session_id: None,
        fork_before_turn_id: None,
        permission_mode: AgentPermissionMode::RequestApproval,
        permission_handler: None,
        elicitation_handler: None,
        writable_roots: &[],
        model: Some("sdk-model"),
        reasoning_effort: None,
        service_tier: None,
        images: &[],
        image_offsets: &[],
        cancel,
        dynamic_tools: &[],
    }
}

#[test]
fn streams_split_submission_and_keeps_the_provider_identity() {
    let fixture = fixture(SdkContractConfig::complete(ADAPTER));
    let prompt = prepared_input();
    let (_cancel_sender, cancel_receiver) = std::sync::mpsc::channel();
    let mut opened = Vec::new();
    let mut dispatched = 0;
    let mut deltas = Vec::new();
    let output = fixture
        .supervisor
        .run_turn_bound(
            "session:one",
            ADAPTER,
            prepared_request(fixture.root.path(), &prompt, cancel_receiver),
            None,
            |provider_id, cwd| {
                opened.push((provider_id.to_owned(), cwd.to_path_buf()));
                Ok(())
            },
            || {
                dispatched += 1;
                Ok(())
            },
            |snapshot, _| deltas.push(snapshot.assistant_text()),
        )
        .expect("SDK contract turn");
    assert_eq!(output.assistant_message, "SDK contract reply: Hello SDK");
    assert_eq!(dispatched, 1);
    assert_eq!(opened.len(), 1);
    assert_eq!(opened[0].1, fixture.root.path());
    assert_eq!(
        output.provider_session_id.as_deref(),
        Some(opened[0].0.as_str())
    );
    assert!(output.parts.iter().any(|part| {
        part.kind == SessionMessagePartKind::Text
            && part.status == sdable_core::session::SessionMessagePartStatus::Complete
    }));
    assert!(deltas.last().is_some_and(|text| text.contains("Hello SDK")));
    let deliveries = host(&fixture).deliveries();
    assert_eq!(deliveries.len(), 1);
    assert_eq!(deliveries[0].submission_id, "turn:one");
    assert_eq!(
        deliveries[0]
            .items
            .iter()
            .map(|item| item.kind)
            .collect::<Vec<_>>(),
        vec![SdkContractItemKind::Instruction, SdkContractItemKind::User]
    );
    assert_eq!(deliveries[0].items[1].text, "Hello SDK");
}

#[test]
fn resume_uses_the_original_identity_and_rejects_a_different_workspace() {
    let fixture = fixture(SdkContractConfig::complete(ADAPTER));
    let (sender, receiver) = std::sync::mpsc::channel();
    let first = fixture
        .supervisor
        .run_turn(
            "session:resume",
            ADAPTER,
            request(fixture.root.path(), "first", receiver),
            || Ok(()),
            |_| {},
        )
        .expect("first turn");
    let provider_session_id = first.provider_session_id.expect("provider Session");
    drop(sender);
    let other = tempfile::tempdir().unwrap();
    let (_sender, receiver) = std::sync::mpsc::channel();
    let mut resumed = request(fixture.root.path(), "second", receiver);
    resumed.provider_session_id = Some(provider_session_id.as_str());
    let output = fixture
        .supervisor
        .run_turn("session:resume", ADAPTER, resumed, || Ok(()), |_| {})
        .expect("resumed turn");
    assert_eq!(
        output.provider_session_id.as_deref(),
        Some(provider_session_id.as_str())
    );
    let (_sender, receiver) = std::sync::mpsc::channel();
    let mut mismatched = request(other.path(), "third", receiver);
    mismatched.provider_session_id = Some(provider_session_id.as_str());
    let failure = fixture
        .supervisor
        .run_turn("session:resume", ADAPTER, mismatched, || Ok(()), |_| {})
        .expect_err("Workspace mismatch");
    assert!(!failure.outcome_unknown);
    assert_eq!(
        fixture
            .supervisor
            .history_read_mode(
                ADAPTER,
                "session:resume",
                "sdk-model",
                AgentPermissionMode::RequestApproval
            )
            .unwrap(),
        crate::agent_runtime::AgentHistoryReadMode::ResumeOnly
    );
    assert!(
        !fixture.supervisor.steering_supported(ADAPTER).unwrap(),
        "an unverified SDK contract must not accept same-turn Steering"
    );
}

#[test]
fn missing_chat_capability_keeps_detection_only_and_does_not_dispatch() {
    let mut capabilities = SdkContractCapabilities::complete();
    capabilities.stop = false;
    let fixture = fixture(SdkContractConfig {
        capabilities,
        ..SdkContractConfig::complete(ADAPTER)
    });
    let (_sender, receiver) = std::sync::mpsc::channel();
    let mut dispatched = false;
    let failure = fixture
        .supervisor
        .run_turn(
            "session:incomplete",
            ADAPTER,
            request(fixture.root.path(), "hello", receiver),
            || {
                dispatched = true;
                Ok(())
            },
            |_| {},
        )
        .expect_err("incomplete contract");
    assert!(!failure.outcome_unknown);
    assert!(failure.message.contains("Stop"), "{}", failure.message);
    assert!(!dispatched);
    assert!(host(&fixture).deliveries().is_empty());
    assert!(host(&fixture).owned_session_ids().unwrap().is_empty());
    assert!(!host(&fixture).chat_capable());
}

#[test]
fn cancellation_deadline_starts_on_the_first_request_and_ignores_late_output() {
    let fixture = fixture(SdkContractConfig {
        cancel_timeout: std::time::Duration::from_millis(120),
        ..SdkContractConfig::complete(ADAPTER)
    });
    let contract = host(&fixture);
    contract.set_turn_end(SdkContractTurnEnd::Silent).unwrap();
    let (cancel_sender, cancel_receiver) = std::sync::mpsc::channel();
    let worker = thread::spawn(move || {
        thread::sleep(std::time::Duration::from_millis(20));
        let _ = cancel_sender.send(());
        thread::sleep(std::time::Duration::from_millis(10));
        let _ = cancel_sender.send(());
    });
    let started = Instant::now();
    let failure = fixture
        .supervisor
        .run_turn(
            "session:cancel",
            ADAPTER,
            request(fixture.root.path(), "slow", cancel_receiver),
            || Ok(()),
            |_| {},
        )
        .expect_err("cancel timeout");
    let elapsed = started.elapsed();
    worker.join().unwrap();
    assert!(failure.outcome_unknown);
    assert!(
        failure.message.contains("cancellation timed out"),
        "{}",
        failure.message
    );
    assert!(
        elapsed >= std::time::Duration::from_millis(100),
        "deadline starts after the first cancel request: {elapsed:?}"
    );
    assert!(
        elapsed < std::time::Duration::from_millis(360),
        "late output and repeated cancels cannot extend the deadline: {elapsed:?}"
    );
}

#[test]
fn acknowledged_cancel_keeps_partial_output_as_interrupted() {
    let fixture = fixture(SdkContractConfig {
        cancel_timeout: std::time::Duration::from_millis(120),
        ..SdkContractConfig::complete(ADAPTER)
    });
    let contract = host(&fixture);
    contract.set_turn_end(SdkContractTurnEnd::Silent).unwrap();
    contract.set_cancel_acknowledged(true).unwrap();
    let (cancel_sender, cancel_receiver) = std::sync::mpsc::channel();
    let worker = thread::spawn(move || {
        thread::sleep(std::time::Duration::from_millis(10));
        let _ = cancel_sender.send(());
    });
    let output = fixture
        .supervisor
        .run_turn(
            "session:acknowledged",
            ADAPTER,
            request(fixture.root.path(), "stop", cancel_receiver),
            || Ok(()),
            |_| {},
        )
        .expect("acknowledged cancel");
    worker.join().unwrap();
    assert!(output.interrupted);
    assert!(output.assistant_message.is_empty());
}

#[test]
fn failed_cancel_write_is_unknown_without_waiting_for_the_deadline() {
    let fixture = fixture(SdkContractConfig {
        cancel_timeout: std::time::Duration::from_millis(500),
        ..SdkContractConfig::complete(ADAPTER)
    });
    let contract = host(&fixture);
    contract.set_turn_end(SdkContractTurnEnd::Silent).unwrap();
    contract.set_cancel_write_failure(true).unwrap();
    let (cancel_sender, cancel_receiver) = std::sync::mpsc::channel();
    let worker = thread::spawn(move || {
        thread::sleep(std::time::Duration::from_millis(10));
        let _ = cancel_sender.send(());
    });
    let started = Instant::now();
    let failure = fixture
        .supervisor
        .run_turn(
            "session:write-failure",
            ADAPTER,
            request(fixture.root.path(), "stop", cancel_receiver),
            || Ok(()),
            |_| {},
        )
        .expect_err("cancel write failure");
    worker.join().unwrap();
    assert!(failure.outcome_unknown);
    assert!(started.elapsed() < std::time::Duration::from_millis(300));
}

#[test]
fn disconnect_after_dispatch_is_unknown_and_does_not_redeliver() {
    let fixture = fixture(SdkContractConfig::complete(ADAPTER));
    let contract = host(&fixture);
    contract
        .set_turn_end(SdkContractTurnEnd::DisconnectAfterDispatch)
        .unwrap();
    let (_sender, receiver) = std::sync::mpsc::channel();
    let mut dispatched = 0;
    let failure = fixture
        .supervisor
        .run_turn(
            "session:disconnect",
            ADAPTER,
            request(fixture.root.path(), "hello", receiver),
            || {
                dispatched += 1;
                Ok(())
            },
            |_| {},
        )
        .expect_err("transport disconnect");
    assert!(failure.outcome_unknown);
    assert_eq!(dispatched, 1);
    assert_eq!(contract.deliveries().len(), 1);
}

#[test]
fn terminal_failure_stays_explicit_instead_of_unknown() {
    let fixture = fixture(SdkContractConfig::complete(ADAPTER));
    host(&fixture)
        .set_turn_end(SdkContractTurnEnd::TerminalFailure)
        .unwrap();
    let (_sender, receiver) = std::sync::mpsc::channel();
    let failure = fixture
        .supervisor
        .run_turn(
            "session:failed",
            ADAPTER,
            request(fixture.root.path(), "hello", receiver),
            || Ok(()),
            |_| {},
        )
        .expect_err("terminal failure");
    assert!(!failure.outcome_unknown);
    assert!(failure.message.contains("reported failure"));
}

#[test]
fn concurrent_turn_on_the_same_binding_is_rejected() {
    let fixture = fixture(SdkContractConfig {
        cancel_timeout: std::time::Duration::from_millis(80),
        ..SdkContractConfig::complete(ADAPTER)
    });
    let contract = host(&fixture);
    contract.set_turn_end(SdkContractTurnEnd::Silent).unwrap();
    let supervisor = Arc::clone(&fixture.supervisor);
    let cwd = PathBuf::from(fixture.root.path());
    let (cancel_sender, cancel_receiver) = std::sync::mpsc::channel();
    let worker = thread::spawn(move || {
        let local_cwd = cwd.clone();
        supervisor.run_turn(
            "session:concurrent",
            ADAPTER,
            request(&local_cwd, "first", cancel_receiver),
            || Ok(()),
            |_| {},
        )
    });
    let mut provider_session_id = String::new();
    for _ in 0..200 {
        if let Some(delivery) = contract.deliveries().first() {
            provider_session_id = delivery.provider_session_id.clone();
            break;
        }
        thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(!provider_session_id.is_empty(), "first turn dispatched");
    let (_sender, receiver) = std::sync::mpsc::channel();
    let mut second = request(fixture.root.path(), "second", receiver);
    second.provider_session_id = Some(provider_session_id.as_str());
    let failure = fixture
        .supervisor
        .run_turn("session:concurrent", ADAPTER, second, || Ok(()), |_| {})
        .expect_err("concurrent turn");
    assert!(!failure.outcome_unknown);
    assert!(
        failure.message.contains("already has Turn"),
        "{}",
        failure.message
    );
    let _ = cancel_sender.send(());
    let _ = worker.join().unwrap();
}

#[test]
fn structured_tool_lifecycle_is_projected_as_a_completed_part() {
    let fixture = fixture(SdkContractConfig {
        tool_item: true,
        ..SdkContractConfig::complete(ADAPTER)
    });
    let (_sender, receiver) = std::sync::mpsc::channel();
    let output = fixture
        .supervisor
        .run_turn(
            "session:tool",
            ADAPTER,
            request(fixture.root.path(), "use a tool", receiver),
            || Ok(()),
            |_| {},
        )
        .expect("tool turn");
    let tool = output
        .parts
        .iter()
        .find(|part| part.kind == SessionMessagePartKind::ToolCall)
        .expect("structured tool part");
    assert_eq!(tool.tool_name.as_deref(), Some("sdk_contract_tool"));
    assert_eq!(
        tool.status,
        sdable_core::session::SessionMessagePartStatus::Complete
    );
    assert!(tool.provider_item_id.is_some());
}

#[test]
fn controller_turn_uses_the_sdk_binding_and_persists_its_identity() {
    use crate::agent_runtime::SessionController;
    use sdable_core::ProjectId;
    use sdable_core::session::{SessionStore, TurnId};

    let root = tempfile::tempdir().unwrap();
    let project = ProjectId::from("project:sdk".to_string());
    let mut store = SessionStore::default();
    let session = store
        .open_global_session(
            &project,
            sdable_core::session::SessionSpace::Changes,
            ADAPTER.to_string(),
            "open-sdk".to_string(),
        )
        .unwrap();
    let path = root.path().join("sessions.sqlite3");
    SessionStore::create_project_database(&path, &project, &store).unwrap();
    let controller = Arc::new(SessionController::new());
    controller.register(&project, path.clone()).unwrap();
    controller
        .runtime
        .prepare_sdk_contract(ADAPTER, SdkContractConfig::complete(ADAPTER))
        .expect("SDK contract preparation");
    let (cancel, _cancelled) = std::sync::mpsc::channel();
    let mut guard = controller
        .register_turn(
            "stream:sdk".to_string(),
            project.clone(),
            session.id.clone(),
            "sdk-model".to_string(),
            None,
            None,
            Some("requestApproval".to_string()),
            TurnId::from("turn:sdk".to_string()),
            "fingerprint-sdk".to_string(),
            "assistant:sdk".to_string(),
            cancel,
        )
        .expect("register SDK turn");
    guard.mark_running().unwrap();
    let (_sender, receiver) = std::sync::mpsc::channel();
    let work = controller.begin_turn_work(session.id.as_str()).unwrap();
    let cwd = root.path().to_path_buf();
    let mut updates = Vec::new();
    let output = work
        .run_turn_with_rework(
            ADAPTER,
            request(&cwd, "Hello controller", receiver),
            None,
            |update| updates.extend(update.parts.into_iter().map(|part| part.part.text)),
        )
        .expect("controller SDK turn");
    let provider_session_id = output.provider_session_id.expect("provider Session");
    guard.mark_terminal_persisted_for_test();
    drop(guard);
    let durable = SessionStore::read_project_snapshot(&path, &project)
        .unwrap()
        .session(&session.id)
        .unwrap();
    assert_eq!(
        durable.provider_session_id.as_deref(),
        Some(provider_session_id.as_str())
    );
    assert!(updates.iter().any(|text| text.contains("Hello controller")));
}

#[test]
fn driver_binding_rejects_a_second_owner_and_releases_only_the_original() {
    let fixture = fixture(SdkContractConfig::complete(ADAPTER));
    let supervisor = &fixture.supervisor;
    let original = host(&fixture);
    let session = "bound-session";
    let (_sender, receiver) = std::sync::mpsc::channel();
    let first = supervisor
        .run_turn(
            session,
            ADAPTER,
            request(fixture.root.path(), "first", receiver),
            || Ok(()),
            |_| {},
        )
        .unwrap();
    let key = first.provider_session_id.unwrap();
    let second = "second-adapter";
    supervisor
        .prepare_sdk_contract(second, SdkContractConfig::complete(second))
        .unwrap();
    assert!(
        supervisor
            .history_read_mode(
                ADAPTER,
                session,
                "model",
                AgentPermissionMode::RequestApproval
            )
            .is_ok()
    );
    assert!(
        supervisor
            .history_read_mode(
                second,
                session,
                "model",
                AgentPermissionMode::RequestApproval
            )
            .is_err()
    );
    let (_sender, receiver) = std::sync::mpsc::channel();
    assert!(
        supervisor
            .run_turn(
                session,
                second,
                request(fixture.root.path(), "other", receiver),
                || Ok(()),
                |_| {}
            )
            .is_err()
    );
    assert!(
        supervisor
            .sdk_contract_host(second)
            .unwrap()
            .unwrap()
            .deliveries()
            .is_empty()
    );
    let (_sender, receiver) = std::sync::mpsc::channel();
    let mut resumed = request(fixture.root.path(), "second", receiver);
    resumed.provider_session_id = Some(&key);
    let output = supervisor
        .run_turn(session, ADAPTER, resumed, || Ok(()), |_| {})
        .unwrap();
    assert_eq!(output.provider_session_id.as_deref(), Some(key.as_str()));
    supervisor
        .release_closed_sessions(&[session.to_owned()])
        .unwrap();
    assert!(original.owned_session_ids().unwrap().is_empty());
    assert!(
        supervisor
            .history_read_mode(
                second,
                session,
                "model",
                AgentPermissionMode::RequestApproval
            )
            .is_ok()
    );
}

#[test]
fn cancellation_during_open_prevents_sdk_delivery() {
    let fixture = fixture(SdkContractConfig::complete(ADAPTER));
    let (stop, cancel) = std::sync::mpsc::channel();
    let output = fixture
        .supervisor
        .run_turn_bound(
            "cancel-before-send",
            ADAPTER,
            request(fixture.root.path(), "not sent", cancel),
            None,
            |_, _| {
                stop.send(()).unwrap();
                Ok(())
            },
            || panic!("must not dispatch"),
            |_, _| panic!("must not emit"),
        )
        .unwrap();
    assert!(output.interrupted);
    assert!(host(&fixture).deliveries().is_empty());
}

#[test]
fn opening_turn_owns_its_route_until_completion() {
    let fixture = fixture(SdkContractConfig::complete(ADAPTER));
    let supervisor = &fixture.supervisor;
    let session = "opening";
    let (_sender, cancel) = std::sync::mpsc::channel();
    supervisor
        .run_turn_bound(
            session,
            ADAPTER,
            request(fixture.root.path(), "first", cancel),
            None,
            |_, _| {
                assert!(
                    supervisor
                        .release_closed_sessions(&[session.into()])
                        .is_err()
                );
                let (_peer, other) = std::sync::mpsc::channel();
                assert!(
                    supervisor
                        .run_turn(
                            session,
                            ADAPTER,
                            request(fixture.root.path(), "second", other),
                            || Ok(()),
                            |_| {}
                        )
                        .is_err()
                );
                Ok(())
            },
            || Ok(()),
            |_, _| {},
        )
        .unwrap();
    assert_eq!(host(&fixture).deliveries().len(), 1);
    supervisor
        .release_closed_sessions(&[session.into()])
        .unwrap();
    assert!(host(&fixture).owned_session_ids().unwrap().is_empty());
}

#[test]
fn failed_open_and_replaced_host_do_not_inherit_steering() {
    let fixture = fixture(SdkContractConfig::complete(ADAPTER));
    let supervisor = &fixture.supervisor;
    let session = "failed-open";
    let (_sender, cancel) = std::sync::mpsc::channel();
    supervisor
        .run_turn_bound(
            session,
            ADAPTER,
            request(fixture.root.path(), "first", cancel),
            None,
            |_, _| Err("binding rejected".into()),
            || Ok(()),
            |_, _| {},
        )
        .unwrap_err();
    assert!(
        supervisor
            .steering_driver(ADAPTER, session)
            .unwrap()
            .is_none()
    );
    let second = "test-replacement";
    supervisor
        .prepare_sdk_contract(second, SdkContractConfig::complete(second))
        .unwrap();
    let (_sender, cancel) = std::sync::mpsc::channel();
    supervisor
        .run_turn(
            session,
            second,
            request(fixture.root.path(), "next", cancel),
            || Ok(()),
            |_| {},
        )
        .unwrap();
    assert!(
        supervisor
            .steering_driver(second, session)
            .unwrap()
            .is_some()
    );
    supervisor.sdk.lock().unwrap().remove(second);
    supervisor
        .prepare_sdk_contract(second, SdkContractConfig::complete(second))
        .unwrap();
    assert!(
        supervisor
            .steering_driver(second, session)
            .unwrap()
            .is_none()
    );
    supervisor
        .release_closed_sessions(&[session.to_owned()])
        .unwrap();
}

#[test]
fn stop_before_the_contract_writer_is_available_keeps_the_input_unsent() {
    let fixture = fixture(SdkContractConfig::complete(ADAPTER));
    let sdk = host(&fixture);
    let writer = sdk.deliveries.lock().unwrap();
    let (stop, cancel) = std::sync::mpsc::channel();
    let result = thread::scope(|scope| {
        let worker = scope.spawn(|| {
            fixture.supervisor.run_turn(
                "held",
                ADAPTER,
                request(fixture.root.path(), "held input", cancel),
                || Ok(()),
                |_| {},
            )
        });
        let start = Instant::now();
        while sdk.turns.lock().unwrap().is_empty() && start.elapsed() < Duration::from_secs(5) {
            thread::sleep(Duration::from_millis(2));
        }
        thread::sleep(Duration::from_millis(45));
        stop.send(()).unwrap();
        drop(writer);
        worker.join().unwrap()
    });
    eprintln!(
        "D2 sdk blocked writes={} stopped={:?}",
        sdk.deliveries().len(),
        result.as_ref().map(|o| o.stopped_before_dispatch)
    );
    assert!(sdk.deliveries().is_empty());
    assert!(result.unwrap().stopped_before_dispatch);
}
