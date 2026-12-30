#![cfg(test)]
use super::*;

#[cfg(unix)]
fn make_executable(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let mut permissions = std::fs::metadata(path).unwrap().permissions();
    permissions.set_mode(0o755);
    std::fs::set_permissions(path, permissions).unwrap();
}

#[cfg(unix)]
#[test]
fn custom_agent_connects_and_runs_a_turn_without_provider_dialects() {
    let directory = tempfile::tempdir().unwrap();
    let script = directory.path().join("custom-agent.mjs");
    let program = directory.path().join("run-agent");
    let log = directory.path().join("requests.log");
    std::fs::write(
        &script,
        r#"
import { appendFileSync } from 'node:fs';
import assert from 'node:assert/strict';
assert.deepEqual(process.argv.slice(2), ['--acp', '  a b  ', '', 'a\nb']);
assert.equal(process.env.FAKE_ACP_VALUE, '  a=b  ');
import { createInterface } from 'node:readline';
const send = value => process.stdout.write(JSON.stringify(value) + '\n');
createInterface({input:process.stdin}).on('line', line => {
  const request = JSON.parse(line);
  appendFileSync(process.env.FAKE_ACP_LOG, request.method + '\n');
  if (request.method === 'initialize') {
    send({jsonrpc:'2.0',id:request.id,result:{protocolVersion:1,agentInfo:{name:'CustomAgent',version:'1.0'},agentCapabilities:{}}});
  } else if (request.method === 'session/new') {
    send({jsonrpc:'2.0',id:request.id,result:{sessionId:'custom-one', configOptions:[
      {id:'model',category:'model',name:'Model',type:'select',currentValue:'fixture',options:[{value:'fixture',name:'Fixture'}]}
    ]}});
  } else if (request.method === 'session/prompt') {
    const text = request.params.prompt[0].text;
    const observing = text.includes('observe-only') && text.includes('"properties":{"points"');
    if (observing) {
      process.stdin.once('end', () => {
        appendFileSync(process.env.FAKE_ACP_LOG, 'observer-closing\n');
        setTimeout(() => {}, 150);
      });
    }
    send({jsonrpc:'2.0',method:'session/update',params:{sessionId:request.params.sessionId,update:{sessionUpdate:'agent_message_chunk',content:{type:'text',text:observing ? JSON.stringify({points:[]}) : 'hello from custom'}}}});
    send({jsonrpc:'2.0',id:request.id,result:{stopReason:'end_turn'}});
  } else if (request.id != null) {
    send({jsonrpc:'2.0',id:request.id,result:{}});
  }
});
"#,
    )
    .unwrap();
    std::fs::write(
        &program,
        format!("#!/bin/sh\nexec node {} \"$@\"\n", script.to_string_lossy()),
    )
    .unwrap();
    make_executable(&program);

    let custom = agents::CustomAgentDefinition {
        id: "my-agent".into(),
        name: "My Agent".into(),
        program: program.clone(),
        args: vec!["--acp".into(), "  a b  ".into(), "".into(), "a\nb".into()],
        env: [
            (
                "FAKE_ACP_LOG".to_string(),
                log.to_string_lossy().into_owned(),
            ),
            ("FAKE_ACP_VALUE".to_string(), "  a=b  ".to_string()),
        ]
        .into_iter()
        .collect(),
    };
    let controller = SessionController::default();
    let supervisor = &controller.runtime;
    supervisor
        .prepare(
            "my-agent",
            &program,
            None,
            Some(Path::new("node")),
            None,
            Some(&directory.path().join("mcp-host.mjs")),
            Some(&custom),
        )
        .expect("custom Agent connects through the shared Host");
    assert!(supervisor.is_connected("my-agent"));

    let (_sender, cancel) = mpsc::channel();
    let tools: Vec<agents::DynamicTool> = Vec::new();
    let output = supervisor
        .run_turn(
            "custom-session",
            "my-agent",
            AgentTurnRequest {
                image_offsets: &[],
                elicitation_handler: None,
                cwd: directory.path(),
                prompt: "hello",
                provider_title: None,
                provider_session_id: None,
                fork_before_turn_id: None,
                permission_mode: agents::AgentPermissionMode::RequestApproval,
                permission_handler: None,

                writable_roots: &[],
                model: Some(""),
                reasoning_effort: None,
                service_tier: None,
                images: &[],
                cancel,
                dynamic_tools: &tools,
            },
            || Ok(()),
            |_| {},
        )
        .expect("custom Agent completes a Turn");
    assert_eq!(output.assistant_message, "hello from custom");

    let requests = std::fs::read_to_string(&log).unwrap();
    let methods = requests.lines().collect::<Vec<_>>();
    assert_eq!(
        methods
            .iter()
            .filter(|method| **method == "session/new")
            .count(),
        1
    );
    assert_eq!(
        methods
            .iter()
            .filter(|method| **method == "session/prompt")
            .count(),
        1
    );
    assert!(
        methods
            .iter()
            .all(|method| matches!(*method, "initialize" | "session/new" | "session/prompt")),
        "the custom Agent used only the shared ACP path: {methods:?}"
    );
    assert!(!requests.contains("session/set_config_option"));

    // The same prepared adapter can serve an unrelated one-shot background turn.
    let selection = agents::intents::IntentSelection {
        agent: "my-agent".into(),
        model: "fixture".into(),
        reasoning_effort: None,
        service_tier: None,
        managed_execution_permission: None,
        runtime_fingerprint: agents::AgentRuntimeFingerprint {
            agent: "my-agent".into(),
            runtime: "custom".into(),
        },
    };
    let (_tx, rx) = mpsc::channel();
    let mut reply = None;
    #[derive(serde::Deserialize)]
    struct Reply {
        points: Vec<String>,
    }
    impl structured::StructuredReply for Reply {
        fn schema() -> serde_json::Value {
            serde_json::json!({"type":"object","properties":{"points":{"type":"array","items":{"type":"string"}}},"required":["points"],"additionalProperties":false})
        }
    }
    let prompt = structured::StructuredPrompt::new::<Reply>("observe-only", &()).unwrap();
    controller
        .observe_once(&selection, prompt, rx, |answer| {
            // The provider can be slow to exit. Its response must be delivered
            // before we even ask the transport to shut down.
            let log = std::fs::read_to_string(&log).unwrap();
            assert!(!log.contains("observer-closing"));
            reply = Some(answer);
        })
        .unwrap();
    assert!(
        structured::decode::<Reply>(&reply.unwrap().unwrap())
            .unwrap()
            .points
            .is_empty()
    );
    assert!(
        std::fs::read_to_string(&log)
            .unwrap()
            .contains("observer-closing")
    );
    let owned = supervisor.owned_session_ids().unwrap();
    assert!(owned.iter().any(|id| id == "custom-session"));
    assert!(!owned.iter().any(|id| id.starts_with("observe-")));
    let log = std::fs::read_to_string(&log).unwrap();
    assert_eq!(log.matches("session/new").count(), 2);
    assert_eq!(log.matches("session/prompt").count(), 2);
}
