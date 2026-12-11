#![cfg(test)]
use super::*;
use crate::agent_runtime::acp_host::{AcpHost, AcpLaunchConfig};
use crate::agent_runtime::{
    AcpProviderId, SessionController, SessionId, SessionTurnGuard, SteeringConnection,
};
use crate::agents::{self, AgentTurnFailure, AgentTurnOutput};
use sdable_core::session::{
    QueueMessageState, QueuedMessageInput, SessionStore, SteeringSettlement, TurnId,
};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc;

fn declaration(supported: bool) -> Value {
    json!({"agentInfo": {"name": "OpenCode", "version": "2.5.1"}, "_meta": {"steering": {"supported": supported}}})
}

#[test]
fn opencode_declares_only_its_own_supported_steering_contract() {
    verify(&declaration(true)).unwrap();
    assert_eq!(
        verify(&declaration(false)),
        Err(SteeringUnavailable::NotDeclared)
    );
    assert_eq!(
        verify(&json!({"agentInfo": {"name": "OpenCode"}})),
        Err(SteeringUnavailable::NotDeclared)
    );
}

#[test]
fn opencode_reads_only_its_own_receipts() {
    assert!(matches!(
        decode(&json!({"outcome": "injected"})).unwrap(),
        Receipt::Injected
    ));
    assert!(matches!(
        decode(&json!({"outcome": "promptRequired", "reason": "noRunningTurn"})).unwrap(),
        Receipt::NoRunningTurn
    ));
    for unknown in [
        json!({}),
        json!({"outcome": "promptRequired"}),
        json!({"outcome": "promptRequired", "reason": "unsupportedContent"}),
        json!({"outcome": "injected", "reason": "noRunningTurn"}),
    ] {
        assert!(decode(&unknown).is_err(), "{unknown}");
    }
}

#[test]
fn opencode_reads_visible_and_reasoning_output_of_the_same_assistant_message() {
    let visible = json!({"sessionUpdate": "agent_message_chunk", "messageId": "message-a"});
    let reasoning =
        json!({"sessionUpdate": "agent_thought_chunk", "messageId": "message-a:reasoning:0"});
    assert_eq!(assistant_message_identity(&visible), Some("message-a"));
    assert_eq!(assistant_message_identity(&reasoning), Some("message-a"));
    for other in [
        json!({"sessionUpdate": "tool_call", "messageId": "message-b"}),
        json!({"sessionUpdate": "agent_message_chunk"}),
        json!({"sessionUpdate": "agent_message_chunk", "messageId": ""}),
    ] {
        assert_eq!(assistant_message_identity(&other), None);
    }
}

fn peer_script() -> &'static str {
    r#"
import {createInterface} from 'node:readline';
import {appendFileSync} from 'node:fs';
let promptId, steered = false;
const mode = process.env.STEERING_MODE;
const send = value => process.stdout.write(JSON.stringify({jsonrpc:'2.0',...value})+'\n');
const update = payload => send({method:'session/update',params:{sessionId:'native-session',update:payload}});
const text = (messageId, value) => update({sessionUpdate:'agent_message_chunk',messageId,content:{type:'text',text:value}});
const select = (id,currentValue,values) => ({id,category:id,name:id,type:'select',currentValue,options:values.map(value=>({value,name:value}))});
const options = () => [select('model','test/model',['test/model']), select('thought_level','low',['low'])];
createInterface({input:process.stdin}).on('line',line=>{
  const request = JSON.parse(line);
  appendFileSync(process.env.STEERING_LOG, JSON.stringify(request)+'\n');
  if (request.id === undefined) {
    if (request.method === 'session/cancel' && promptId !== undefined) {
      send({id:promptId,result:{stopReason:'cancelled'}});
      promptId = undefined;
    }
    return;
  }
  if (request.method === 'initialize') send({id:request.id,result:{protocolVersion:1,agentInfo:{name:'OpenCode',version:'2.5.1'},agentCapabilities:{loadSession:true},_meta:{steering:{supported:true}}}});
  else if (request.method === 'session/new') send({id:request.id,result:{sessionId:'native-session',configOptions:options()}});
  else if (request.method === 'session/set_config_option') send({id:request.id,result:{configOptions:options()}});
  else if (request.method === '_session/steering') {
    steered = true;
    if (mode === 'output-first') {
      update({sessionUpdate:'agent_thought_chunk',messageId:'message-b:reasoning:0',content:{type:'text',text:'思考'}});
      text('message-b','后段正文');
      send({id:request.id,result:{outcome:'injected'}});
      send({id:promptId,result:{stopReason:'end_turn'}});
      promptId = undefined;
      return;
    }
    send({id:request.id,result:{outcome:'injected'}});
    text('message-a','前段续写');
    if (mode === 'disconnect') process.exit(1);
    if (mode === 'no-switch') {
      text('message-a','同一段继续');
      send({id:promptId,result:{stopReason:'end_turn'}});
      promptId = undefined;
      return;
    }
    if (mode === 'cancel') return;
    update({sessionUpdate:'agent_thought_chunk',messageId:'message-b:reasoning:0',content:{type:'text',text:'思考'}});
    text('message-b','后段正文');
    send({id:promptId,result:{stopReason:'end_turn'}});
    promptId = undefined;
  }
  else if (request.method === 'session/prompt') {
    promptId = request.id;
    text('message-a','前段正文');
    text('message-a','前段续写二');
    update({sessionUpdate:'tool_call',toolCallId:'tool-1',title:'Synthetic tool',kind:'read',status:'in_progress',locations:[],rawInput:{}});
  }
});
"#
}

struct Peer {
    _directory: tempfile::TempDir,
    config: AcpLaunchConfig,
    log: PathBuf,
}

fn peer(mode: &str) -> Peer {
    let directory = tempfile::tempdir().unwrap();
    let script = directory.path().join("peer.mjs");
    fs::write(&script, peer_script()).unwrap();
    let log = directory.path().join("requests.jsonl");
    let config = AcpLaunchConfig {
        adapter_id: "opencode".into(),
        display_name: "OpenCode".into(),
        provider: AcpProviderId::OpenCode,
        profile_executable: "node".into(),
        program: "node".into(),
        node_runtime: Some("node".into()),
        args: vec![script.into_os_string()],
        current_dir: directory.path().to_owned(),
        environment: std::collections::BTreeMap::from([
            ("STEERING_MODE".into(), mode.into()),
            ("STEERING_LOG".into(), log.clone().into_os_string()),
        ]),
        removed_environment: std::collections::BTreeSet::new(),
        default_model: String::new(),
        mcp_launcher: None,
    };
    Peer {
        _directory: directory,
        config,
        log,
    }
}

struct Fixture {
    _directory: tempfile::TempDir,
    controller: Arc<SessionController>,
    guard: SessionTurnGuard,
    session: SessionId,
}

fn fixture() -> Fixture {
    let directory = tempfile::tempdir().unwrap();
    let project = sdable_core::ProjectId::from("project:opencode-steering".to_owned());
    let mut store = SessionStore::default();
    let session = store
        .open_global_session(
            &project,
            sdable_core::session::SessionSpace::Changes,
            "opencode".into(),
            "open".into(),
        )
        .unwrap()
        .id;
    let path = directory.path().join("sessions.sqlite3");
    SessionStore::create_project_database(&path, &project, &store).unwrap();
    let controller = Arc::new(SessionController::new());
    controller.register(&project, path).unwrap();
    let (cancel, _) = mpsc::channel();
    let guard = controller
        .register_turn(
            "stream:input".into(),
            project,
            session.clone(),
            "model".into(),
            None,
            None,
            None,
            TurnId::from("turn:input".to_owned()),
            "fingerprint".into(),
            "assistant:input".into(),
            cancel,
        )
        .unwrap();
    Fixture {
        _directory: directory,
        controller,
        guard,
        session,
    }
}

fn steering_input() -> QueuedMessageInput {
    QueuedMessageInput {
        image_offsets: Vec::new(),
        intent_snapshot: None,
        model: "model".into(),
        reasoning_effort: None,
        service_tier: None,
        content: "调整方向".into(),
        images: Vec::new(),
        output_locale: "zh-CN".into(),
        permission_mode: "requestApproval".into(),
    }
}

fn claim_steering(controller: &SessionController, session: &SessionId, message: &TurnId) {
    let mut store = controller.lock_session(session).unwrap();
    let mut next = store.clone();
    let active = next.active_turn_for_session(session).unwrap().id.clone();
    next.enqueue_message(session, message.clone(), steering_input())
        .unwrap();
    store.persist(next).unwrap();
    let mut next = store.clone();
    next.claim_steering_message(session, message, 0, &active)
        .unwrap();
    store.persist(next).unwrap();
}

struct RunningTurn {
    cancel: mpsc::Sender<()>,
    joined: std::thread::JoinHandle<Result<AgentTurnOutput, AgentTurnFailure>>,
}

struct TurnSpec {
    prompt: String,
    model: Option<String>,
    ready_marker: String,
}

fn start_turn(
    fixture: &Fixture,
    config: AcpLaunchConfig,
    spec: TurnSpec,
    ready: mpsc::Sender<()>,
) -> RunningTurn {
    let host = Arc::new(
        AcpHost::start_owned(config, Arc::clone(&fixture.controller.runtime.owners)).unwrap(),
    );
    fixture
        .controller
        .runtime
        .acp
        .lock()
        .unwrap()
        .insert("opencode".into(), Arc::clone(&host));
    let (cancel, cancel_rx) = mpsc::channel();
    let session_id = fixture.session.as_str().to_owned();
    let cwd = fixture._directory.path().to_path_buf();
    let controller = Arc::clone(&fixture.controller);
    let turn_session = session_id.clone();
    let host_for_turn = Arc::clone(&host);
    let joined = std::thread::spawn(move || {
        let mut notified = false;
        let result = host_for_turn.run_turn(
            &turn_session,
            agents::AgentTurnRequest {
                elicitation_handler: None,
                cwd: &cwd,
                prompt: &spec.prompt,
                provider_title: None,
                provider_session_id: None,
                fork_before_turn_id: None,
                permission_mode: agents::AgentPermissionMode::RequestApproval,
                permission_handler: None,
                writable_roots: &[],
                model: spec.model.as_deref(),
                reasoning_effort: None,
                service_tier: None,
                images: &[],
                image_offsets: &[],
                cancel: cancel_rx,
                dynamic_tools: &[],
            },
            &mut || Ok(()),
            &mut |snapshot| {
                let _ = controller.update_snapshot(&turn_session, snapshot);
                if !notified && snapshot.assistant_text().contains(&spec.ready_marker) {
                    notified = true;
                    let _ = ready.send(());
                }
            },
        );
        result
    });
    drop(host);
    RunningTurn { cancel, joined }
}

fn connection(controller: &SessionController, session: &SessionId) -> SteeringConnection {
    controller.steering_candidate(session).unwrap().unwrap().1
}

fn inject_on_thread(
    connection: SteeringConnection,
    text: &'static str,
    images: Vec<String>,
) -> std::thread::JoinHandle<Result<SteeringDelivery, ErrorInput>> {
    std::thread::spawn(move || connection.inject(text, &images, &[]))
}

fn fixture_spec() -> TurnSpec {
    TurnSpec {
        prompt: "Write the fixture output".into(),
        model: Some("test/model".into()),
        ready_marker: "前段正文".into(),
    }
}

#[test]
fn opencode_confirms_consumption_at_the_first_new_assistant_message() {
    let fixture = fixture();
    fixture.guard.mark_running().unwrap();
    let peer = peer("switch");
    let (ready, ready_rx) = mpsc::channel();
    let running = start_turn(&fixture, peer.config.clone(), fixture_spec(), ready);
    ready_rx
        .recv_timeout(Duration::from_secs(10))
        .expect("the fixture produced its first assistant output");

    let message = TurnId::from("turn:steered".to_owned());
    claim_steering(&fixture.controller, &fixture.session, &message);
    let delivery = inject_on_thread(
        connection(&fixture.controller, &fixture.session),
        "调整方向",
        vec!["data:image/png;base64,aGVsbG8=".to_owned()],
    )
    .join()
    .unwrap()
    .expect("OpenCode accepted and then switched assistant messages");
    assert_eq!(delivery.result, SteeringResult::Injected);

    assert_eq!(
        fixture
            .controller
            .settle_steering_delivery(
                &fixture.session,
                &message,
                fixture.guard.turn_id(),
                SteeringSettlement::Injected,
                None,
            )
            .unwrap(),
        QueueMessageState::Dispatched
    );
    let page = fixture
        .controller
        .history_page(fixture.session.as_str(), None, 50)
        .unwrap();
    assert_eq!(page.messages.len(), 2);
    assert_eq!(page.steering_boundaries.len(), 1);
    let boundary = &page.steering_boundaries[0];
    assert_eq!(boundary.assistant_event_id, "assistant:input");
    assert!(
        boundary
            .parts
            .iter()
            .all(|part| !part.part_id.contains("message-b")),
        "the recorded cut is before the switched message: {boundary:?}"
    );
    assert!(
        !page.messages[0].content.contains("后段正文"),
        "the switched message stays after the cut"
    );

    delivery.release(true).unwrap();
    let output = running.joined.join().unwrap().unwrap();
    assert!(output.assistant_message.contains("后段正文"));
    let page = fixture
        .controller
        .history_page(fixture.session.as_str(), None, 50)
        .unwrap();
    assert_eq!(page.steering_boundaries.len(), 1);
    assert_eq!(page.steering_boundaries[0], *boundary);
    assert!(
        page.messages[0].content.contains("后段正文"),
        "the switched message is visible after the recorded cut"
    );
    let steering = fs::read_to_string(&peer.log)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).unwrap())
        .filter(|request| request["method"] == "_session/steering")
        .collect::<Vec<_>>();
    assert_eq!(
        steering.len(),
        1,
        "one claim produces one native delivery and one anchor"
    );
    let prompt = steering[0]["params"]["prompt"].as_array().unwrap();
    assert!(
        prompt
            .iter()
            .any(|block| { block["type"] == "text" && block["text"] == "调整方向" })
    );
    assert!(
        prompt
            .iter()
            .any(|block| { block["type"] == "image" && block["mimeType"] == "image/png" })
    );
}

#[test]
fn opencode_does_not_miss_a_switch_that_arrives_before_the_receipt() {
    let fixture = fixture();
    fixture.guard.mark_running().unwrap();
    let peer = peer("output-first");
    let (ready, ready_rx) = mpsc::channel();
    let running = start_turn(&fixture, peer.config.clone(), fixture_spec(), ready);
    ready_rx.recv_timeout(Duration::from_secs(10)).unwrap();

    let message = TurnId::from("turn:steered".to_owned());
    claim_steering(&fixture.controller, &fixture.session, &message);
    let delivery = inject_on_thread(
        connection(&fixture.controller, &fixture.session),
        "调整方向",
        Vec::new(),
    )
    .join()
    .unwrap()
    .expect("the observed switch confirms consumption even before the receipt");
    assert_eq!(delivery.result, SteeringResult::Injected);
    assert_eq!(
        fixture
            .controller
            .settle_steering_delivery(
                &fixture.session,
                &message,
                fixture.guard.turn_id(),
                SteeringSettlement::Injected,
                None,
            )
            .unwrap(),
        QueueMessageState::Dispatched
    );
    let page = fixture
        .controller
        .history_page(fixture.session.as_str(), None, 50)
        .unwrap();
    assert_eq!(page.steering_boundaries.len(), 1);
    assert!(!page.messages[0].content.contains("后段正文"));
    delivery.release(true).unwrap();
    let output = running.joined.join().unwrap().unwrap();
    assert!(output.assistant_message.contains("后段正文"));
}

#[test]
fn opencode_keeps_the_input_unknown_when_the_turn_ends_without_a_switch() {
    let fixture = fixture();
    fixture.guard.mark_running().unwrap();
    let peer = peer("no-switch");
    let (ready, ready_rx) = mpsc::channel();
    let running = start_turn(&fixture, peer.config.clone(), fixture_spec(), ready);
    ready_rx.recv_timeout(Duration::from_secs(10)).unwrap();

    let message = TurnId::from("turn:steered".to_owned());
    claim_steering(&fixture.controller, &fixture.session, &message);
    let delivered = inject_on_thread(
        connection(&fixture.controller, &fixture.session),
        "调整方向",
        Vec::new(),
    )
    .join()
    .unwrap();
    let error = match delivered {
        Ok(_) => panic!("the same assistant message cannot confirm consumption"),
        Err(error) => error,
    };
    assert!(error.as_error().to_string().contains("Turn ended"));

    assert_eq!(
        fixture
            .controller
            .settle_steering_delivery(
                &fixture.session,
                &message,
                fixture.guard.turn_id(),
                SteeringSettlement::Uncertain,
                Some("The original Turn ended without a new assistant message.".into()),
            )
            .unwrap(),
        QueueMessageState::Uncertain
    );
    let page = fixture
        .controller
        .history_page(fixture.session.as_str(), None, 50)
        .unwrap();
    assert!(
        page.messages
            .iter()
            .all(|event| event.event_id != "user:turn:steered")
    );
    assert!(page.steering_boundaries.is_empty());
    running.joined.join().unwrap().unwrap();
}

#[test]
fn opencode_does_not_borrow_output_after_a_disconnect() {
    let fixture = fixture();
    fixture.guard.mark_running().unwrap();
    let peer = peer("disconnect");
    let (ready, ready_rx) = mpsc::channel();
    let running = start_turn(&fixture, peer.config.clone(), fixture_spec(), ready);
    ready_rx.recv_timeout(Duration::from_secs(10)).unwrap();

    let message = TurnId::from("turn:steered".to_owned());
    claim_steering(&fixture.controller, &fixture.session, &message);
    let delivered = inject_on_thread(
        connection(&fixture.controller, &fixture.session),
        "调整方向",
        Vec::new(),
    )
    .join()
    .unwrap();
    let error = match delivered {
        Ok(_) => panic!("a disconnected provider cannot confirm consumption"),
        Err(error) => error,
    };
    assert!(error.as_error().to_string().contains("Turn ended"));
    assert!(running.joined.join().unwrap().is_err());
}

#[test]
fn opencode_reports_a_cancelled_turn_as_unknown() {
    let fixture = fixture();
    fixture.guard.mark_running().unwrap();
    let peer = peer("cancel");
    let (ready, ready_rx) = mpsc::channel();
    let running = start_turn(&fixture, peer.config.clone(), fixture_spec(), ready);
    ready_rx.recv_timeout(Duration::from_secs(10)).unwrap();

    let message = TurnId::from("turn:steered".to_owned());
    claim_steering(&fixture.controller, &fixture.session, &message);
    let delivered = inject_on_thread(
        connection(&fixture.controller, &fixture.session),
        "调整方向",
        Vec::new(),
    );
    std::thread::sleep(Duration::from_millis(500));
    running.cancel.send(()).unwrap();
    let delivered = delivered.join().unwrap();
    let error = match delivered {
        Ok(_) => panic!("a cancelled Turn cannot confirm consumption"),
        Err(error) => error,
    };
    assert!(error.as_error().to_string().contains("Turn ended"));
    let _ = running.joined.join();
}

#[test]
fn a_later_turn_and_missing_reference_cannot_confirm_a_watch() {
    let peer = peer("switch");
    let host = AcpHost::start(peer.config.clone()).unwrap();
    let server = host
        .ensure_session_server(
            "route-probe",
            "test/model",
            agents::AgentPermissionMode::RequestApproval,
        )
        .unwrap();
    let session = "native-session";

    server.begin_steering_output_route(session).unwrap();
    server.observe_steering_output_message(session, "message-a");
    let watch = server.begin_steering_consumption_watch(session).unwrap();
    server.end_steering_output_route(session);
    assert!(
        matches!(
            watch.receiver.recv_timeout(Duration::from_secs(1)),
            Ok(Err(reason)) if reason.contains("Turn ended")
        ),
        "the original Turn ends without a switch"
    );
    server.begin_steering_output_route(session).unwrap();
    assert!(
        !server.steering_consumption_turn_current(session, watch.generation),
        "a later turn is not the watched turn"
    );
    assert!(
        server
            .observe_steering_output_message(session, "message-b")
            .is_none(),
        "another Turn's output cannot signal the original watch"
    );

    server.begin_steering_output_route(session).unwrap();
    let no_reference = server.begin_steering_consumption_watch(session).unwrap();
    assert!(
        server
            .observe_steering_output_message(session, "message-c")
            .is_none(),
        "without an accepted reference there is no A-to-B pair"
    );
    server.end_steering_output_route(session);
    assert!(matches!(
        no_reference.receiver.recv_timeout(Duration::from_secs(1)),
        Ok(Err(_))
    ));
}

#[test]
#[ignore = "requires installed OpenCode 2.5.1+, a usable model and network"]
fn real_opencode_settles_at_the_first_new_assistant_message() {
    use crate::agent_runtime::acp_profiles::direct_acp_launch_config;

    let executable =
        PathBuf::from(std::env::var_os("SDABLE_OPENCODE_EXECUTABLE").expect("installed OpenCode"));
    let node = PathBuf::from(std::env::var_os("SDABLE_NODE_EXECUTABLE").unwrap_or("node".into()));
    let fixture = fixture();
    fixture.guard.mark_running().unwrap();
    let cwd = fixture._directory.path().to_path_buf();
    fs::write(
        cwd.join("opencode.json"),
        serde_json::to_vec_pretty(&json!({
            "$schema": "https://opencode.ai/config.json",
            "permission": "ask"
        }))
        .unwrap(),
    )
    .unwrap();
    let mut config = direct_acp_launch_config(
        "opencode",
        "OpenCode",
        AcpProviderId::OpenCode,
        Some(&node),
        &executable,
        &cwd.join("unused-mcp.mjs"),
    );
    config.mcp_launcher = None;
    config.current_dir = cwd.clone();
    let (ready, ready_rx) = mpsc::channel();
    let running = start_turn(
        &fixture,
        config,
        TurnSpec {
            prompt: "Write sixteen numbered short arithmetic facts, one sentence per line, beginning with BEFORE_STEER. Use no tools. Follow later human instructions."
                .into(),
            model: std::env::var("SDABLE_OPENCODE_MODEL").ok(),
            ready_marker: "BEFORE_STEER".into(),
        },
        ready,
    );
    ready_rx
        .recv_timeout(Duration::from_secs(120))
        .expect("the real Provider produced its first assistant output");

    let message = TurnId::from("turn:steered".to_owned());
    claim_steering(&fixture.controller, &fixture.session, &message);
    let (result_sender, result_receiver) = mpsc::channel();
    let steering = connection(&fixture.controller, &fixture.session);
    let injected = std::thread::spawn(move || {
        let _ = result_sender.send(steering.inject(
            "New human instruction: reply exactly STEER_ACCEPTED and then finish. Use no tools.",
            &[],
            &[],
        ));
    });
    let delivered = match result_receiver.recv_timeout(Duration::from_secs(180)) {
        Ok(delivered) => delivered,
        Err(_) => {
            let _ = running.cancel.send(());
            let _ = injected.join();
            let _ = running.joined.join();
            panic!("real OpenCode did not confirm consumption within the bound");
        }
    };
    let _ = injected.join();
    let delivery = match delivered {
        Ok(delivery) => delivery,
        Err(error) => {
            let _ = running.cancel.send(());
            let _ = running.joined.join();
            panic!("real OpenCode did not confirm consumption: {error:?}");
        }
    };
    assert_eq!(delivery.result, SteeringResult::Injected);
    assert_eq!(
        fixture
            .controller
            .settle_steering_delivery(
                &fixture.session,
                &message,
                fixture.guard.turn_id(),
                SteeringSettlement::Injected,
                None,
            )
            .unwrap(),
        QueueMessageState::Dispatched
    );
    let page = fixture
        .controller
        .history_page(fixture.session.as_str(), None, 50)
        .unwrap();
    assert_eq!(page.steering_boundaries.len(), 1, "{page:?}");
    let boundary = page.steering_boundaries[0].clone();
    let before_release = page.messages[0].content.clone();
    assert!(
        !before_release.contains("STEER_ACCEPTED"),
        "the new assistant message must stay after the cut"
    );
    delivery.release(true).unwrap();
    let stop = running.cancel.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(120));
        let _ = stop.send(());
    });
    let output = running.joined.join().unwrap().unwrap();
    assert!(output.assistant_message.contains("STEER_ACCEPTED"));
    let page = fixture
        .controller
        .history_page(fixture.session.as_str(), None, 50)
        .unwrap();
    assert_eq!(page.steering_boundaries[0], boundary);
    assert!(page.messages[0].content.contains("STEER_ACCEPTED"));

    let host = fixture
        .controller
        .runtime
        .acp
        .lock()
        .unwrap()
        .get("opencode")
        .cloned()
        .expect("the turn's ACP Host");
    let provider_session_id = host
        .sessions
        .lock()
        .unwrap()
        .get(fixture.session.as_str())
        .expect("the turn's provider session")
        .provider_session_id
        .clone();
    let model = std::env::var("SDABLE_OPENCODE_MODEL").unwrap_or_default();
    let history = host
        .read_full_history(
            fixture.session.as_str(),
            &provider_session_id,
            &cwd,
            &model,
            agents::AgentPermissionMode::RequestApproval,
        )
        .unwrap();
    let crate::agent_runtime::AgentHistoryReadResult::Replay(messages) = history else {
        panic!("OpenCode did not return a full native replay");
    };
    let steered = |message: &crate::agent_runtime::ReplayedMessage| {
        message.event.kind == sdable_core::session::SessionEventKind::UserMessage
            && message.event.content.contains("STEER_ACCEPTED")
    };
    assert_eq!(
        messages.iter().filter(|message| steered(message)).count(),
        1
    );
    let steer_index = messages
        .iter()
        .position(steered)
        .expect("the steered input");
    assert!(
        messages[..steer_index]
            .iter()
            .rev()
            .find(|message| {
                message.event.kind == sdable_core::session::SessionEventKind::AssistantMessage
            })
            .is_some_and(|message| message.event.content.contains("BEFORE_STEER")),
        "native replay keeps the first assistant message before the input"
    );
    assert!(
        messages[steer_index + 1..]
            .iter()
            .find(|message| {
                message.event.kind == sdable_core::session::SessionEventKind::AssistantMessage
            })
            .is_some_and(|message| message.event.content.contains("STEER_ACCEPTED")),
        "native replay keeps the consuming assistant message after the input"
    );

    let evidence = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../.test-results/opencode-steering/real-consumption.json");
    fs::create_dir_all(evidence.parent().unwrap()).unwrap();
    fs::write(
        &evidence,
        serde_json::to_vec_pretty(&json!({
            "executable": executable,
            "model": std::env::var("SDABLE_OPENCODE_MODEL").ok(),
            "cut": boundary,
            "assistantBeforeRelease": before_release,
            "assistantAfterTurn": page.messages[0].content,
            "providerSessionId": provider_session_id,
            "nativeReplay": messages.iter().map(|message| json!({
                "kind": message.event.kind,
                "eventId": message.event.event_id,
                "content": message.event.content,
            })).collect::<Vec<_>>(),
            "limitations": ["synthetic Host history projection; no native GUI window"],
        }))
        .unwrap(),
    )
    .unwrap();
    eprintln!("OpenCode steering evidence: {}", evidence.display());
}
