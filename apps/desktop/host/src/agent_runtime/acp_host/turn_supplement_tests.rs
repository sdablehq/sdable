#![cfg(test)]
use super::*;
use crate::agent_runtime::{
    AcpPrompt, AgentInputBinding, AgentInputDisplay, AgentTurnRequest, PreparedAgentInput, agents,
    codex_acp_launch_config, custom_acp_launch_config,
};
use sdable_core::session::{SessionEventKind, SessionMessageSource};
use sdable_core::session_context::AgentInput;
use std::{collections::BTreeMap, fs, path::Path, sync::mpsc};

fn peer_script(directory: &Path) -> std::path::PathBuf {
    let script = directory.join("turn-supplement-peer.mjs");
    fs::write(
        &script,
        r#"#!/usr/bin/env node
import { appendFileSync } from 'node:fs';
import { createInterface } from 'node:readline';
const send = value => process.stdout.write(JSON.stringify(value) + '\n');
let selectedMode = 'read-only';
let active;
const options = () => [{ id: 'mode', category: 'mode', type: 'select', currentValue: selectedMode,
  options: ['read-only','agent','agent-full-access'].map(value => ({ value, name: value })) }];
createInterface({ input: process.stdin }).on('line', line => {
  const request = JSON.parse(line);
  if (request.method === 'initialize') {
    send({ jsonrpc: '2.0', id: request.id, result: {
      protocolVersion: 1,
      agentInfo: { name: '@agentclientprotocol/codex-acp', version: 'test' },
      agentCapabilities: { loadSession: true },
    } });
  } else if (request.method === 'session/new') {
    send({ jsonrpc: '2.0', id: request.id, result: { sessionId: 'provider-supplement', configOptions: options() } });
  } else if (request.method === 'session/set_config_option') {
    if (request.params.configId === 'mode') selectedMode = request.params.value;
    send({ jsonrpc: '2.0', id: request.id, result: { configOptions: options() } });
  } else if (request.method === 'session/cancel' && active !== undefined) {
    send({ jsonrpc: '2.0', id: active, result: { stopReason: 'cancelled' } });
    active = undefined;
  } else if (request.id === 'post-tool' && active !== undefined) {
    appendFileSync(process.env.FAKE_PROMPTS, JSON.stringify({ notice: request.result }) + '\n');
    send({ jsonrpc: '2.0', id: active, result: { stopReason: 'end_turn' } });
    active = undefined;
  } else if (request.method === 'session/prompt') {
    const channel = request.params._meta?.['sdable.com/notifications'];
    if (channel) {
      active = request.id;
      send({jsonrpc:'2.0',id:'post-tool',method:'_sdable/notifications',params:{sessionId:request.params.sessionId,token:channel.token}});
      return;
    }
    appendFileSync(process.env.FAKE_PROMPTS, JSON.stringify({
      prompt: request.params.prompt,
      supplement: request.params._meta?.['sdable.com/turn-supplement'] ?? null,
    }) + '\n');
    send({ jsonrpc: '2.0', id: request.id, result: { stopReason: 'end_turn' } });
  } else if (request.id !== undefined) {
    send({ jsonrpc: '2.0', id: request.id, result: {} });
  }
});
"#,
    )
    .unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut permissions = fs::metadata(&script).unwrap().permissions();
        permissions.set_mode(0o755);
        fs::set_permissions(&script, permissions).unwrap();
    }
    script
}

fn host(directory: &Path, script: &Path, prompts: &Path) -> AcpHost {
    let mut config = codex_acp_launch_config(
        Path::new("node"),
        script,
        Path::new("codex"),
        &directory.join("mcp-host.mjs"),
        None,
    );
    config.args = vec![script.as_os_str().to_owned()];
    config.current_dir = directory.to_path_buf();
    config.mcp_launcher = None;
    config
        .environment
        .insert("FAKE_PROMPTS".into(), prompts.as_os_str().to_owned());
    AcpHost::start(config).unwrap()
}

fn custom_host(directory: &Path, script: &Path, prompts: &Path) -> AcpHost {
    let mut config = custom_acp_launch_config(
        "custom",
        "Custom",
        Path::new("node"),
        &[],
        &BTreeMap::new(),
        None,
        &directory.join("mcp-host.mjs"),
    );
    config.args = vec![script.as_os_str().to_owned()];
    config.current_dir = directory.to_path_buf();
    config.mcp_launcher = None;
    config
        .environment
        .insert("FAKE_PROMPTS".into(), prompts.as_os_str().to_owned());
    AcpHost::start(config).unwrap()
}

fn input(body: &str, context: serde_json::Value) -> PreparedAgentInput {
    PreparedAgentInput::new(
        AgentInput {
            instructions: "Harness instruction".into(),
            context,
            user_message: body.into(),
        },
        AgentInputBinding {
            session_id: "supplement-session".into(),
            turn_id: format!("turn:{body}"),
            user_event_id: format!("user:{body}"),
        },
        AgentInputDisplay {
            image_offsets: Vec::new(),
            kind: SessionEventKind::UserMessage,
            source: SessionMessageSource::Composer,
            display_text: None,
            human_input: None,
            image_count: 0,
        },
    )
    .unwrap()
}

fn run_turn(
    host: &AcpHost,
    prompt: &PreparedAgentInput,
) -> Result<AgentTurnOutput, agents::AgentTurnFailure> {
    let (_cancel, cancel) = mpsc::channel();
    run_turn_with_cancel(host, prompt, cancel)
}

fn run_turn_with_cancel(
    host: &AcpHost,
    prompt: &PreparedAgentInput,
    cancel: mpsc::Receiver<()>,
) -> Result<AgentTurnOutput, agents::AgentTurnFailure> {
    host.run_turn(
        "supplement-session",
        AgentTurnRequest {
            image_offsets: &[],
            elicitation_handler: None,
            cwd: Path::new("."),
            prompt,
            provider_title: None,
            provider_session_id: None,
            fork_before_turn_id: None,
            permission_mode: agents::AgentPermissionMode::RequestApproval,
            permission_handler: None,
            writable_roots: &[],
            model: None,
            reasoning_effort: None,
            service_tier: None,
            images: &[],
            cancel,
            dynamic_tools: &[],
        },
        &mut || Ok(()),
        &mut |_| {},
    )
}

fn recorded(path: &Path) -> Vec<serde_json::Value> {
    fs::read_to_string(path)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

#[test]
fn a_connection_without_a_native_channel_is_refused_before_the_provider_prompt() {
    let directory = tempfile::tempdir().unwrap();
    let script = peer_script(directory.path());
    let prompts = directory.path().join("unsupported.jsonl");
    let host = custom_host(directory.path(), &script, &prompts);
    let prepared = input("first", json!({"first":"A"}));
    let failure = run_turn(&host, &prepared).unwrap_err();
    assert!(
        failure
            .error
            .as_error()
            .to_string()
            .contains("no verified native context channel")
    );
    assert!(
        !prompts.exists(),
        "no session/prompt may reach a connection without the native channel"
    );
    assert_eq!(
        prepared.text_blocks().unwrap()[0]["text"],
        "first",
        "the accepted body stays available to the caller"
    );
}

#[test]
fn a_refused_input_does_not_supply_the_next_submission() {
    let directory = tempfile::tempdir().unwrap();
    let script = peer_script(directory.path());

    let rejected = directory.path().join("rejected.jsonl");
    let unsupported = custom_host(directory.path(), &script, &rejected);
    assert!(run_turn(&unsupported, &input("first", json!({"first":"A"}))).is_err());
    assert!(!rejected.exists());

    let accepted = directory.path().join("accepted.jsonl");
    let supported = host(directory.path(), &script, &accepted);
    run_turn(&supported, &input("second", json!({"second":"B"}))).unwrap();
    let recorded = recorded(&accepted);
    assert_eq!(recorded.len(), 1);
    assert_eq!(recorded[0]["supplement"]["context"], json!({"second":"B"}));
    let raw = serde_json::to_string(&recorded).unwrap();
    assert!(!raw.contains("\"first\""));
    assert!(raw.contains("Harness instruction"));
}

#[test]
fn codex_receives_the_user_body_separately_and_the_supplement_in_meta() {
    let directory = tempfile::tempdir().unwrap();
    let script = peer_script(directory.path());
    let prompts = directory.path().join("prompts.jsonl");
    let host = host(directory.path(), &script, &prompts);
    let prepared = input("first", json!({"first":"A"}));
    run_turn(&host, &prepared).unwrap();
    let recorded = recorded(&prompts);
    assert_eq!(recorded.len(), 1);
    assert_eq!(
        recorded[0]["prompt"],
        json!([{ "type":"text", "text":"first" }]),
        "the user body is the only user text block"
    );
    assert_eq!(recorded[0]["supplement"]["context"], json!({"first":"A"}));
    assert!(
        recorded[0]["supplement"]["instructions"]
            .as_str()
            .unwrap()
            .contains("Harness instruction")
    );
}

#[test]
fn notifications_are_scoped_to_the_original_running_prompt() {
    use crate::agent_runtime::notifications::{Notification, Timing};
    let directory = tempfile::tempdir().unwrap();
    let script = peer_script(directory.path());
    let prompts = directory.path().join("notices.jsonl");
    let host = host(directory.path(), &script, &prompts);
    let mut prepared = input("first", json!({}));
    prepared.notifications = Some(Arc::new(|_| {
        Some(Notification {
            field: "facts",
            data: json!({"target":"b"}),
            guidance: "check",
            revision: "b".into(),
            timing: Timing::Earliest,
        })
    }));
    run_turn(&host, &prepared).unwrap();
    run_turn(&host, &input("second", json!({}))).unwrap();
    let log = recorded(&prompts);
    assert_eq!(log.len(), 2);
    assert_eq!(log[0]["notice"]["context"]["facts"]["target"], "b");
    assert_eq!(log[1]["prompt"][0]["text"], "second");
}

#[test]
fn cancelling_a_prompt_does_not_wait_for_a_slow_notification() {
    let directory = tempfile::tempdir().unwrap();
    let script = peer_script(directory.path());
    let prompts = directory.path().join("cancel.jsonl");
    let host = host(directory.path(), &script, &prompts);
    let mut prepared = input("first", json!({}));
    let (stop, cancel) = mpsc::channel();
    let (release, waiting) = mpsc::channel::<()>();
    let waiting = std::sync::Mutex::new(waiting);
    let (done, result) = mpsc::channel();
    prepared.notifications = Some(Arc::new(move |probe| {
        stop.send(()).unwrap();
        let released = waiting
            .lock()
            .unwrap()
            .recv_timeout(Duration::from_secs(5))
            .is_ok();
        done.send(released && !probe.active()).unwrap();
        None
    }));
    let output = run_turn_with_cancel(&host, &prepared, cancel).unwrap();
    release.send(()).unwrap();
    assert!(output.interrupted);
    assert!(result.recv_timeout(Duration::from_secs(2)).unwrap());
    assert!(!prompts.exists());
}

#[test]
fn each_turn_keeps_only_its_own_supplement_snapshot() {
    let directory = tempfile::tempdir().unwrap();
    let script = peer_script(directory.path());
    let prompts = directory.path().join("prompts.jsonl");
    let host = host(directory.path(), &script, &prompts);
    run_turn(&host, &input("one", json!({"turn":"one"}))).unwrap();
    run_turn(&host, &input("two", json!({"turn":"two"}))).unwrap();
    let recorded = recorded(&prompts);
    assert_eq!(recorded.len(), 2);
    assert_eq!(recorded[0]["supplement"]["context"], json!({"turn":"one"}));
    assert_eq!(recorded[1]["supplement"]["context"], json!({"turn":"two"}));
    assert!(
        !serde_json::to_string(&recorded[1])
            .unwrap()
            .contains("\"one\"")
    );
}
