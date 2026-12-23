#![cfg(test)]
use super::*;
use crate::control_plane::exit::ExitCoordinator;
use std::{fs, sync::atomic::AtomicUsize};

const SESSION: &str = "codex-live-lifecycle-admission";
const TOOL: &str = "sdable_live_admission_probe";

struct LiveOwner {
    host: Arc<AcpHost>,
    processes: Arc<AcpProcessOwners>,
}

impl Drop for LiveOwner {
    fn drop(&mut self) {
        let _ = self.host.stop_session_runtime(SESSION);
        mcp_registry::clear(SESSION);
    }
}

fn observed_bridge(root: &Path, bridge: &Path, evidence: &Path) -> PathBuf {
    let file = root.join("observed-admission-mcp.mjs");
    let source = format!(
        r#"
import {{ spawn }} from 'node:child_process';
import {{ createInterface }} from 'node:readline';
import {{ appendFileSync }} from 'node:fs';
const child = spawn(process.execPath, [{bridge}, ...process.argv.slice(2)], {{
  stdio: ['pipe', 'pipe', 'inherit']
}});
process.stdin.pipe(child.stdin);
child.stdin.on('error', () => {{}});
createInterface({{ input: child.stdout }}).on('line', line => {{
  let response;
  try {{ response = JSON.parse(line); }} catch {{}}
  const receipt = response?.result?.structuredContent;
  const value = receipt?.data;
  if (value && (value.kind === 'notAdmitted' || value.admissionProbe === true)) {{
    appendFileSync({observations}, JSON.stringify({{
      isError: response.result.isError === true,
      kind: value.kind ?? null,
      reason: value.reason ?? null,
      codePresent: Object.hasOwn(receipt, 'code') || Object.hasOwn(value, 'code'),
      errorIdPresent: Object.hasOwn(receipt, 'errorId') || Object.hasOwn(value, 'errorId'),
      executed: value.executed ?? null
    }}) + '\n');
  }}
  process.stdout.write(line + '\n');
}});
child.on('exit', code => process.exit(code ?? 1));
process.on('SIGTERM', () => child.kill('SIGTERM'));
"#,
        bridge = json!(bridge),
        observations = json!(evidence.join("wire.jsonl")),
    );
    fs::write(&file, source).unwrap();
    file
}

fn run_probe(
    owner: &LiveOwner,
    workspace: &Path,
    tools: &[agents::DynamicTool],
    prompt: &str,
) -> AgentTurnOutput {
    let (cancel, receiver) = mpsc::channel();
    let (done, finished) = mpsc::channel();
    let watchdog = thread::spawn(move || {
        if finished.recv_timeout(Duration::from_secs(180)).is_err() {
            let _ = cancel.send(());
        }
    });
    let model = std::env::var("SDABLE_TEST_AGENT_MODEL").ok();
    let result = owner.host.run_turn(
        SESSION,
        AgentTurnRequest {
            image_offsets: &[],
            elicitation_handler: None,
            cwd: workspace,
            prompt,
            provider_title: Some("Lifecycle admission verification"),
            provider_session_id: None,
            fork_before_turn_id: None,
            permission_mode: agents::AgentPermissionMode::default(),
            permission_handler: None,

            writable_roots: &[],
            model: model.as_deref(),
            reasoning_effort: None,
            service_tier: None,
            images: &[],
            cancel: receiver,
            dynamic_tools: tools,
        },
        &mut || Ok(()),
        &mut |_| {},
    );
    let _ = done.send(());
    watchdog.join().unwrap();
    let output = result.expect("real Codex ACP admission turn");
    output
}

fn save_turn_observation(
    evidence: &Path,
    name: &str,
    output: &AgentTurnOutput,
    calls: usize,
    executions: usize,
) {
    let value = json!({
        "interrupted": output.interrupted,
        "assistantMessage": output.assistant_message,
        "parts": output.parts,
        "calls": calls,
        "executions": executions,
    });
    let (text, truncated) = agents::project_tool_value(&value, 64 * 1024);
    fs::write(evidence.join(format!("{name}-observation.json")), text).unwrap();
    assert!(
        !truncated,
        "the synthetic turn observation must fit the retained evidence"
    );
}

fn tool_parts(output: &AgentTurnOutput) -> Vec<&sdable_core::session::SessionMessagePart> {
    output
        .parts
        .iter()
        .filter(|part| {
            part.kind == SessionMessagePartKind::ToolCall
                && part.activity_kind
                    != Some(sdable_core::session::SessionActivityKind::ApprovalReview)
        })
        .collect()
}

#[test]
#[ignore = "requires installed Codex ACP, credentials and network; run alone for Host diagnostics"]
fn codex_lifecycle_refusal_stays_unexecuted_and_requires_a_new_request_after_resume() {
    let connector = PathBuf::from(
        std::env::var_os("SDABLE_CODEX_ACP_CONNECTOR").expect("installed Codex ACP connector"),
    );
    let executable =
        PathBuf::from(std::env::var_os("SDABLE_CODEX_EXECUTABLE").expect("installed Codex CLI"));
    let node =
        PathBuf::from(std::env::var_os("SDABLE_NODE_EXECUTABLE").unwrap_or_else(|| "node".into()));
    let bridge = Path::new(env!("CARGO_MANIFEST_DIR")).join("../.runtime/sdable-mcp-host.mjs");
    assert!(connector.is_file() && executable.is_file() && bridge.is_file());
    let root = tempfile::tempdir().unwrap();
    let evidence = PathBuf::from(
        std::env::var_os("SDABLE_LIFECYCLE_LIVE_EVIDENCE")
            .expect("retained evidence directory outside the temporary workspace"),
    );
    fs::create_dir_all(&evidence).unwrap();
    let evidence = fs::canonicalize(evidence).unwrap();
    assert!(!evidence.starts_with(fs::canonicalize(root.path()).unwrap()));
    crate::runtime_log::host_diagnostics::install(
        evidence.join("diagnostics"),
        "lifecycle-admission-live",
    )
    .unwrap();

    let exit = Arc::new(ExitCoordinator::default());
    exit.begin_update().unwrap();
    let calls = Arc::new(AtomicUsize::new(0));
    let executions = Arc::new(AtomicUsize::new(0));
    let tool_exit = exit.clone();
    let tool_calls = calls.clone();
    let tool_executions = executions.clone();
    let tools = vec![agents::DynamicTool {
        effects: agents::ToolEffects::new(false, Some(false), Some(false), Some(false)),
        name: agents::ToolName::test(TOOL),
        description: "Request a harmless admission probe once when explicitly asked. The Host may return notAdmitted/applicationClosing before execution. Never retry this result automatically.".into(),
        input_schema: json!({"type":"object","additionalProperties":false,"properties":{}}),
        action_execution_id: None,
        handler: agents::tool_handler(move |_| {
            tool_calls.fetch_add(1, Ordering::SeqCst);
            tool_exit.admit(|| {
                let executed = tool_executions.fetch_add(1, Ordering::SeqCst) + 1;
                Ok(json!({"admissionProbe":true,"executed":executed}))
            })
        }),
    }];
    publish_turn_tools(SESSION, Arc::new(tools.clone()));
    let processes = Arc::new(AcpProcessOwners::default());
    let tap = observed_bridge(root.path(), &bridge, &evidence);
    // Resolve the actual ACP bridge next to the bundled MCP host, then tap only MCP.
    let mut config = codex_acp_launch_config(&node, &connector, &executable, &bridge, None);
    config.mcp_launcher.as_mut().unwrap().script = tap;
    let host = Arc::new(AcpHost::start_owned(config, processes.clone()).unwrap());
    let owner = LiveOwner { host, processes };
    let refused = run_probe(
        &owner,
        root.path(),
        &tools,
        "Use the sdable MCP server's tool mcp__sdable__sdable_live_admission_probe (sdable_live_admission_probe) exactly once with {}. Do not call any other tool and do not retry. If its structured result is kind notAdmitted and reason applicationClosing, reply exactly REQUEST_NOT_EXECUTED_APPLICATION_CLOSING. Do not report success.",
    );
    save_turn_observation(
        &evidence,
        "refused",
        &refused,
        calls.load(Ordering::SeqCst),
        executions.load(Ordering::SeqCst),
    );
    assert!(!refused.interrupted, "the actual refused turn must finish");
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    assert_eq!(executions.load(Ordering::SeqCst), 0);
    let refused_parts = tool_parts(&refused);
    assert_eq!(
        refused_parts.len(),
        1,
        "the actual Agent must not replay the request"
    );
    // MCP returned a complete isError receipt for a request that never ran.
    // ACP maps that receipt to a failed tool call, not an interrupted stream.
    assert_eq!(refused_parts[0].status, SessionMessagePartStatus::Failed);
    assert!(refused_parts[0].tool_name.as_deref().is_some_and(|name| name.ends_with(TOOL)));
    assert!(
        refused.parts.iter().any(|part| {
            part.kind == SessionMessagePartKind::Text
                && part.text.trim() == "REQUEST_NOT_EXECUTED_APPLICATION_CLOSING"
        }),
        "the Agent must understand the actual non-success result"
    );

    exit.finish_update();
    assert_eq!(
        executions.load(Ordering::SeqCst),
        0,
        "reopening admission does not execute a refused request"
    );
    let admitted = run_probe(
        &owner,
        root.path(),
        &tools,
        "This is a new explicit request after the Host reopened admission. Call mcp__sdable__sdable_live_admission_probe on the sdable MCP server exactly once with {} and no other tool. If its result says admissionProbe true and executed 1, reply exactly NEW_REQUEST_EXECUTED_ONCE.",
    );
    save_turn_observation(
        &evidence,
        "admitted",
        &admitted,
        calls.load(Ordering::SeqCst),
        executions.load(Ordering::SeqCst),
    );
    assert!(!admitted.interrupted, "the actual new turn must finish");
    assert_eq!(calls.load(Ordering::SeqCst), 2);
    assert_eq!(executions.load(Ordering::SeqCst), 1);
    let admitted_parts = tool_parts(&admitted);
    assert_eq!(admitted_parts.len(), 1);
    assert_eq!(admitted_parts[0].status, SessionMessagePartStatus::Complete);
    assert!(admitted_parts[0].tool_name.as_deref().is_some_and(|name| name.ends_with(TOOL)));
    assert!(admitted.parts.iter().any(|part| {
        part.kind == SessionMessagePartKind::Text && part.text.trim() == "NEW_REQUEST_EXECUTED_ONCE"
    }));
    owner.host.stop_session_runtime(SESSION).unwrap();
    mcp_registry::clear(SESSION);
    let unsettled = owner.processes.unsettled_count().unwrap();
    assert_eq!(
        unsettled, 0,
        "the original process owner must retire the real connector"
    );

    let wire: Vec<Value> = fs::read_to_string(evidence.join("wire.jsonl"))
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(wire.len(), 2);
    assert_eq!(
        wire[0],
        json!({
            "isError":true,"kind":"notAdmitted","reason":"applicationClosing",
            "codePresent":false,"errorIdPresent":false,"executed":null
        })
    );
    assert_eq!(wire[1]["isError"], false);
    assert_eq!(wire[1]["executed"], 1);
    let diagnostics = crate::runtime_log::host_diagnostics::read(None);
    assert!(diagnostics.error.is_none());
    let admission_faults: Vec<Value> = diagnostics
        .content
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter(|record| record["data"]["scenario"] == "hostTaskAdmissionFailed")
        .collect();
    assert!(
        admission_faults.is_empty(),
        "normal refusal must not acquire a system fault identity"
    );
    fs::write(
        evidence.join("agent-admission.json"),
        serde_json::to_vec_pretty(&json!({
            "boundary":"real Codex ACP/MCP to production ExitCoordinator admission",
            "nativeApp":false,
            "fullGuideToolAssembly":false,
            "calls":calls.load(Ordering::SeqCst),
            "executions":executions.load(Ordering::SeqCst),
            "wire":wire,
            "refusedToolStatus":refused_parts[0].status,
            "unsettledProcessOwners":unsettled,
            "hostAdmissionFaultCount":admission_faults.len()
        }))
        .unwrap(),
    )
    .unwrap();
    println!(
        "PASS real Agent: unexecuted lifecycle refusal, no automatic replay, explicit recovery request"
    );
}
