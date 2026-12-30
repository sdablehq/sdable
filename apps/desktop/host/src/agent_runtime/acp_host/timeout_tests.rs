#![cfg(test)]
use super::*;

const TEST_CANCEL_TIMEOUT: Duration = Duration::from_millis(80);

struct Fixture {
    host: AcpHost,
    forwarded: AtomicUsize,
    directory: tempfile::TempDir,
}

impl Fixture {
    fn new() -> Self {
        let directory = tempfile::tempdir().unwrap();
        let script = directory.path().join("provider.mjs");
        std::fs::write(
            &script,
            r#"
import { createInterface } from 'node:readline';
import { appendFileSync, closeSync, existsSync } from 'node:fs';
const prompts = new Map();
let sequence = 0;
const modes=value=>[{id:'mode',category:'mode',type:'select',currentValue:value,options:[{value:'plan',name:'Plan'},{value:'build',name:'Build'}]}];
const send = value => process.stdout.write(JSON.stringify({ jsonrpc: '2.0', ...value }) + '\n');
const update = (sessionId, value) => send({ method: 'session/update', params: { sessionId, update: value } });
const text = (sessionId, value) => update(sessionId, {
  sessionUpdate: 'agent_message_chunk', content: { type: 'text', text: value }
});
function finish(sessionId, stopReason) {
  const prompt = prompts.get(sessionId);
  if (!prompt) return;
  clearInterval(prompt.timer);
  prompts.delete(sessionId);
  send({ id: prompt.id, result: { stopReason } });
}
createInterface({ input: process.stdin }).on('line', line => {
  const request = JSON.parse(line);
  const sessionId = request.params?.sessionId;
  if (request.method === 'initialize') {
    send({ id: request.id, result: {
      protocolVersion: 1, agentInfo: { name: 'OpenCode', version: 'test' },
      agentCapabilities: { sessionCapabilities: { resume: {}, close: {} } }, authMethods: []
    } });
  } else if (request.method === 'session/new') {
    while (existsSync('hold-open')) {
      appendFileSync('opening', '1');
      Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, 10);
    }
    send({ id: request.id, result: { sessionId: `provider-${++sequence}`, configOptions: modes('plan') } });
  } else if (request.method === 'session/resume') {
    send({ id: request.id, result: { configOptions: modes('plan') } });
  } else if (request.method === 'session/set_config_option') {
    send({id:request.id,result:{configOptions:modes(request.params.value)}});
  } else if (request.method === 'session/prompt') {
    const mode = request.params.prompt[0].text;
    appendFileSync('requests.log', JSON.stringify({ sessionId, mode }) + '\n');
    const prompt = { id: request.id, mode };
    prompts.set(sessionId, prompt);
    if (mode.startsWith('terminal:')) {
      const reason = mode.slice('terminal:'.length);
      if (reason !== 'end_turn' && reason !== 'cancelled') text(sessionId, 'partial');
      finish(sessionId, reason === 'missing' ? undefined : reason === 'invalid' ? 42 : reason);
    } else if (mode === 'silent') {
      setTimeout(() => { text(sessionId, 'silent tool finished'); finish(sessionId, 'end_turn'); }, 350);
    } else if (mode === 'disconnect') {
      text(sessionId, 'partial before disconnect');
      setTimeout(() => process.exit(0), 30);
    } else if (mode === 'malformed' || mode === 'conflict') {
      prompts.delete(sessionId);
      send(mode === 'malformed' ? { id: request.id, error: null } :
        { id: request.id, result: {stopReason:'end_turn'}, error: {code:-32800, message:'cancelled'} });
    } else if (mode === 'reject') {
      prompts.delete(sessionId);
      send({ id: request.id, error: { code: -32000, message: 'provider rejected turn' } });
    } else if (mode === 'closed-input') {
      closeSync(0);
      text(sessionId, 'input closed');
      setTimeout(() => process.exit(0), 3000);
    } else {
      text(sessionId, 'working');
      prompt.timer = setInterval(() => {
        update(sessionId, { sessionUpdate: 'tool_call_update', toolCallId: 'tool-1', status: 'in_progress' });
        update(sessionId, { sessionUpdate: 'current_mode_update', currentModeId: 'default' });
      }, 5);
      if (mode === 'stream') {
        setTimeout(() => { text(sessionId, ' done'); finish(sessionId, 'end_turn'); }, 350);
      }
    }
  } else if (request.method === '$/cancel_request') {
    appendFileSync('request-cancels.log', JSON.stringify(request.params) + '\n');
    for (const [id, prompt] of prompts) {
      if (prompt.id === request.params.requestId && prompt.mode === 'preparing') {
        clearInterval(prompt.timer);
        prompts.delete(id);
        send({ id: prompt.id, error: { code: -32800, message: 'Request cancelled' } });
      }
    }
  } else if (request.method === 'session/cancel') {
    appendFileSync('cancels.log', sessionId + '\n');
    if (prompts.get(sessionId)?.mode === 'permission-after-cancel') {
      update(sessionId, { sessionUpdate: 'tool_call', toolCallId: 'late-call',
        title: 'mcp.sdable.read_context', rawInput: { server: 'sdable' }, _meta: { is_mcp_tool_call: true } });
      send({ id: `late-permission:${sessionId}`, method: 'session/request_permission', params: {
        sessionId, toolCall: { toolCallId: 'late-call' }, _meta: { is_mcp_tool_approval: true },
        options: [{ optionId: 'original-allow', name: 'Allow once', kind: 'allow_once' }]
      } });
    } else if (!['ignore-stop', 'preparing'].includes(prompts.get(sessionId)?.mode)) finish(sessionId, 'cancelled');
  } else if (!request.method && String(request.id).startsWith('late-permission:')) {
    appendFileSync('permissions.log', JSON.stringify(request) + '\n');
    finish(request.id.slice('late-permission:'.length), 'cancelled');
  } else if (request.method === 'session/close') {
    const prompt = prompts.get(sessionId);
    if (prompt) clearInterval(prompt.timer);
    prompts.delete(sessionId);
    if (request.id !== undefined) send({ id: request.id, result: {} });
  }
});
// Fail boundedly if the Host regression ever waits forever.
setTimeout(() => process.exit(1), 8000).unref();
"#,
        )
        .unwrap();
        let mut config = direct_acp_launch_config(
            "opencode",
            "Test ACP",
            AcpProviderId::OpenCode,
            Some(Path::new("node")),
            &script,
            &directory.path().join("unused-mcp.mjs"),
        );
        config.program = PathBuf::from("node");
        config.args = vec![script.into_os_string()];
        Self {
            host: AcpHost::start(config).unwrap(),
            forwarded: AtomicUsize::new(0),
            directory,
        }
    }

    fn run(
        &self,
        session: &str,
        prompt: &str,
        cancel: mpsc::Receiver<()>,
        on_delta: &mut impl FnMut(&AgentTurnSnapshot),
    ) -> Result<AgentTurnOutput, agents::AgentTurnFailure> {
        self.run_with_permission(session, prompt, cancel, on_delta, None)
    }

    fn run_with_permission(
        &self,
        session: &str,
        prompt: &str,
        cancel: mpsc::Receiver<()>,
        on_delta: &mut impl FnMut(&AgentTurnSnapshot),
        permission_handler: Option<agents::AgentPermissionHandler>,
    ) -> Result<AgentTurnOutput, agents::AgentTurnFailure> {
        self.host.run_turn_with_cancel_timeout(
            session,
            AgentTurnRequest {
                image_offsets: &[],
                elicitation_handler: None,
                cwd: self.directory.path(),
                prompt,
                provider_title: None,
                provider_session_id: None,
                fork_before_turn_id: None,
                permission_mode: agents::AgentPermissionMode::RequestApproval,
                permission_handler,
                writable_roots: &[],
                model: None,
                reasoning_effort: None,
                service_tier: None,
                images: &[],
                cancel,
                dynamic_tools: &[],
            },
            &mut || {
                self.forwarded.fetch_add(1, Ordering::SeqCst);
                Ok(())
            },
            on_delta,
            TEST_CANCEL_TIMEOUT,
        )
    }

    fn log(&self, name: &str) -> String {
        std::fs::read_to_string(self.directory.path().join(name)).unwrap_or_default()
    }

    fn assert_dispatch(&self, prompt: &str, expected: usize, outcome: &str) {
        let wire = self.log("requests.log");
        let forwarded = self.forwarded.load(Ordering::SeqCst);
        eprintln!("P06 ACP prompt={prompt} wire={wire:?} forwarded={forwarded} outcome={outcome}");
        assert_eq!(wire.lines().count(), expected);
        assert_eq!(forwarded, expected);
        if expected > 0 {
            let request: Value = serde_json::from_str(wire.trim()).unwrap();
            assert_eq!(request["mode"], prompt);
            assert_eq!(request["sessionId"], "provider-1");
        }
    }

    fn assert_routing_released(&self) {
        for server in self.host.servers.lock().unwrap().values() {
            assert!(server.pending.lock().unwrap().is_empty());
            assert!(server.by_session.lock().unwrap().is_empty());
            assert!(server.permission_handlers.lock().unwrap().is_empty());
        }
    }
}

#[test]
fn normal_stream_and_silent_tool_do_not_start_cancellation_deadline() {
    let fixture = Fixture::new();
    for mode in ["stream", "silent"] {
        let (_sender, cancel) = mpsc::channel();
        let started = Instant::now();
        let output = fixture.run("normal", mode, cancel, &mut |_| {}).unwrap();
        assert!(!output.interrupted);
        assert!(!output.assistant_message.is_empty());
        assert!(started.elapsed() > TEST_CANCEL_TIMEOUT * 3);
    }
    assert!(fixture.log("cancels.log").is_empty());
    fixture.assert_routing_released();
}

#[test]
fn stop_confirmation_preserves_partial_output_and_allows_next_turn() {
    let fixture = Fixture::new();
    let (sender, cancel) = mpsc::channel();
    let output = fixture
        .run("cancelled", "stop", cancel, &mut |_| {
            let _ = sender.send(());
        })
        .unwrap();
    assert!(output.interrupted);
    assert_eq!(output.assistant_message, "working");
    let (_sender, cancel) = mpsc::channel();
    let next = fixture
        .run("cancelled", "silent", cancel, &mut |_| {})
        .unwrap();
    assert_eq!(next.assistant_message, "silent tool finished");
    assert_eq!(fixture.log("cancels.log").lines().count(), 1);
    fixture.assert_routing_released();
}

#[test]
fn cancelling_one_session_preserves_a_concurrent_peer_turn() {
    let fixture = Fixture::new();
    thread::scope(|scope| {
        let peer = scope.spawn(|| {
            let (_sender, cancel) = mpsc::channel();
            fixture.run("concurrent-peer", "silent", cancel, &mut |_| {})
        });
        let deadline = Instant::now() + Duration::from_secs(3);
        while fixture.log("requests.log").is_empty() && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(5));
        }
        assert!(
            !fixture.log("requests.log").is_empty(),
            "peer must be running"
        );
        let (sender, cancel) = mpsc::channel();
        let stopped = fixture
            .run("cancel-owner", "stop", cancel, &mut |_| {
                let _ = sender.send(());
            })
            .unwrap();
        assert!(stopped.interrupted);
        let completed = peer.join().unwrap().unwrap();
        assert!(!completed.interrupted);
        assert_eq!(completed.assistant_message, "silent tool finished");
    });
    fixture.assert_routing_released();
}

#[test]
fn stop_before_write_leaves_no_prompt_or_cancel_on_the_wire() {
    let fixture = Fixture::new();
    let (sender, cancel) = mpsc::channel();
    let hold = fixture.directory.path().join("hold-open");
    std::fs::write(&hold, "").unwrap();
    let stopped = thread::scope(|scope| {
        let worker = scope.spawn(|| fixture.run("preparing", "preparing", cancel, &mut |_| {}));
        let started = Instant::now();
        while fixture.log("opening").is_empty() && started.elapsed() < Duration::from_secs(5) {
            thread::sleep(Duration::from_millis(5));
        }
        let blocked = !fixture.log("opening").is_empty();
        sender.send(()).unwrap();
        std::fs::remove_file(hold).unwrap();
        assert!(blocked);
        worker.join().unwrap().unwrap()
    });
    assert!(stopped.interrupted);
    fixture.assert_dispatch("preparing", 0, "stopped before dispatch");
    assert!(stopped.provider_turn_id.is_none());
    assert!(stopped.assistant_message.is_empty());
    fixture.assert_routing_released();
    let (_sender, cancel) = mpsc::channel();
    let next = fixture
        .run("preparing", "silent", cancel, &mut |_| {})
        .unwrap();
    assert_eq!(next.provider_session_id, stopped.provider_session_id);
    assert_eq!(fixture.log("requests.log").lines().count(), 1);
    assert!(fixture.log("request-cancels.log").is_empty());
    assert!(fixture.log("cancels.log").is_empty());
}

#[test]
fn request_cancel_covers_prompt_preparation_and_standard_acknowledgement() {
    let fixture = Fixture::new();
    let (sender, cancel) = mpsc::channel();
    let output = fixture
        .run("preparing", "preparing", cancel, &mut |_| {
            let _ = sender.send(());
        })
        .unwrap();
    assert!(output.interrupted);
    assert_eq!(output.assistant_message, "working");
    assert!(
        output
            .parts
            .iter()
            .all(|part| part.status != SessionMessagePartStatus::Running)
    );
    let requests = fixture.log("request-cancels.log");
    assert_eq!(requests.lines().count(), 1);
    assert!(serde_json::from_str::<Value>(requests.trim()).unwrap()["requestId"].is_u64());
    fixture.assert_routing_released();
    let (_sender, cancel) = mpsc::channel();
    let next = fixture
        .run("preparing", "silent", cancel, &mut |_| {})
        .unwrap();
    assert!(!next.interrupted);
    assert_eq!(next.assistant_message, "silent tool finished");
    assert_eq!(fixture.log("requests.log").lines().count(), 2);
}

#[test]
fn cancellation_revokes_permission_before_provider_acknowledges_stop() {
    let fixture = Fixture::new();
    let (sender, cancel) = mpsc::channel();
    let output = fixture
        .run_with_permission(
            "cancel-permission",
            "permission-after-cancel",
            cancel,
            &mut |_| {
                let _ = sender.send(());
            },
            Some(Arc::new(|_, _| {
                panic!("Cancelled Turn must not admit native permission")
            })),
        )
        .unwrap();
    assert!(output.interrupted);
    let response: Value = serde_json::from_str(fixture.log("permissions.log").trim()).unwrap();
    assert_eq!(
        response["result"]["outcome"],
        json!({"outcome":"cancelled"})
    );
    fixture.assert_routing_released();
    let (_sender, cancel) = mpsc::channel();
    let next = fixture
        .run("cancel-permission", "silent", cancel, &mut |_| {})
        .unwrap();
    assert_eq!(next.provider_session_id, output.provider_session_id);
    assert_eq!(next.assistant_message, "silent tool finished");
}

#[test]
fn repeated_stop_and_continuous_updates_cannot_extend_cancel_deadline() {
    let fixture = Fixture::new();
    let (sender, cancel) = mpsc::channel();
    let started = Instant::now();
    let mut visible = String::new();
    let failure = fixture
        .run("stuck", "ignore-stop", cancel, &mut |snapshot| {
            visible = snapshot.assistant_text();
            let _ = sender.send(());
        })
        .unwrap_err();
    assert!(failure.outcome_unknown);
    assert!(failure.message.contains("cancellation timed out"));
    assert_eq!(visible, "working");
    assert!(started.elapsed() < Duration::from_secs(3));
    assert_eq!(fixture.log("cancels.log").lines().count(), 1);
    fixture.assert_routing_released();

    let (_sender, cancel) = mpsc::channel();
    let peer = fixture.run("peer", "silent", cancel, &mut |_| {}).unwrap();
    assert_eq!(peer.assistant_message, "silent tool finished");
    assert_eq!(fixture.host.servers.lock().unwrap().len(), 2);
    assert_eq!(fixture.log("requests.log").lines().count(), 2);

    fixture.host.close_session("stuck").unwrap();
    let (_sender, cancel) = mpsc::channel();
    let recovered = fixture.run("stuck", "silent", cancel, &mut |_| {}).unwrap();
    assert_eq!(recovered.assistant_message, "silent tool finished");
    assert!(recovered.provider_session_id.is_some());
    assert_eq!(fixture.log("requests.log").lines().count(), 3);
    fixture.assert_routing_released();
}

#[test]
fn disconnect_preserves_unknown_and_explicit_retry_uses_new_transport() {
    let fixture = Fixture::new();
    let (_sender, cancel) = mpsc::channel();
    let mut visible = String::new();
    let failure = fixture
        .run("disconnected", "disconnect", cancel, &mut |snapshot| {
            visible = snapshot.assistant_text();
        })
        .unwrap_err();
    assert!(failure.outcome_unknown);
    let diagnostic = failure
        .error
        .find_source::<sdable_core::error::ScopedError>()
        .expect("transport loss must retain the original ACP request diagnostic");
    let acp = &diagnostic.context["acp"];
    assert_eq!(acp["method"], "session/prompt");
    assert_eq!(acp["phase"], "wait");
    assert_eq!(acp["sdableSessionId"], "disconnected");
    fixture.assert_dispatch("disconnect", 1, "unknown after transport loss");
    assert_eq!(visible, "partial before disconnect");
    assert_eq!(fixture.log("requests.log").lines().count(), 1);
    let (_sender, cancel) = mpsc::channel();
    let next = fixture
        .run("disconnected", "silent", cancel, &mut |_| {})
        .unwrap();
    assert_eq!(next.assistant_message, "silent tool finished");
    assert_eq!(fixture.log("requests.log").lines().count(), 2);
    fixture.assert_routing_released();
}

#[test]
fn malformed_response_cannot_prove_rejection_or_cancellation() {
    for mode in ["malformed", "conflict"] {
        let fixture = Fixture::new();
        let (_sender, cancel) = mpsc::channel();
        let failure = fixture
            .run("failure", mode, cancel, &mut |_| {})
            .unwrap_err();
        assert!(failure.outcome_unknown);
        fixture.assert_routing_released();
    }
}

#[test]
fn provider_error_remains_known_and_allows_next_turn() {
    let fixture = Fixture::new();
    let (_sender, cancel) = mpsc::channel();
    let failure = fixture
        .run("failure", "reject", cancel, &mut |_| {})
        .unwrap_err();
    assert!(!failure.outcome_unknown);
    assert!(failure.message.contains("provider rejected turn"));
    fixture.assert_dispatch("reject", 1, &failure.message);
    let (_sender, cancel) = mpsc::channel();
    let recovered = fixture
        .run("failure", "terminal:end_turn", cancel, &mut |_| {})
        .expect("known Provider failure permits another Turn");
    assert!(!recovered.interrupted);
    fixture.assert_routing_released();
}

#[test]
#[cfg(unix)]
fn cancellation_write_failure_is_unknown_without_waiting_for_deadline() {
    let fixture = Fixture::new();
    let (sender, cancel) = mpsc::channel();
    let failure = fixture
        .run("closed-input", "closed-input", cancel, &mut |_| {
            let _ = sender.send(());
        })
        .unwrap_err();
    assert!(failure.outcome_unknown);
    assert!(failure.message.contains("Broken pipe"), "{failure:?}");
    assert!(fixture.log("cancels.log").is_empty());
    fixture.assert_routing_released();
}

#[test]
fn explicit_terminal_result_controls_empty_completion_and_recovery() {
    let fixture = Fixture::new();
    for reason in [
        "end_turn",
        "cancelled",
        "missing",
        "invalid",
        "unknown",
        "max_tokens",
        "max_turn_requests",
        "refusal",
    ] {
        let (_sender, cancel) = mpsc::channel();
        let result = fixture.run(
            "terminal",
            &format!("terminal:{reason}"),
            cancel,
            &mut |_| {},
        );
        if matches!(reason, "end_turn" | "cancelled") {
            let output = result.unwrap();
            assert_eq!(output.interrupted, reason == "cancelled");
            assert!(output.assistant_message.is_empty());
            assert!(output.parts.is_empty());
            assert!(output.provider_session_id.is_some());
        } else {
            let error = result.unwrap_err();
            assert_eq!(
                error.outcome_unknown,
                matches!(reason, "missing" | "invalid" | "unknown")
            );
            assert!(error.message.contains("stopReason="));
        }
        fixture.assert_routing_released();
        let (_sender, cancel) = mpsc::channel();
        let next = fixture
            .run("terminal", "terminal:end_turn", cancel, &mut |_| {})
            .unwrap();
        assert!(!next.interrupted);
    }
}
