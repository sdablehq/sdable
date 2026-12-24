#![cfg(test)]
use super::*;

fn notification(kind: &str, id: &str, meta: Value) -> Value {
    json!({"method":"session/update","params":{"sessionId":"provider-session","update":{
        "sessionUpdate":kind,"toolCallId":id,"status":"completed","_meta":{KEY:meta}
    }}})
}

#[test]
fn attribution_is_provider_neutral_and_does_not_create_native_turn_facts() {
    for provider in [
        AcpProviderId::Codex,
        AcpProviderId::Claude,
        AcpProviderId::Custom,
        AcpProviderId::OpenCode,
    ] {
        for kind in ["tool_call", "tool_call_update"] {
            let mut snapshot = AgentTurnSnapshot::default();
            let update = notification(kind, "tool", json!({"version":1,"invocationId":"call"}));
            apply_acp_session_update(&mut snapshot, &update, provider).unwrap();
            apply_acp_session_update(&mut snapshot, &update, provider).unwrap();
            assert_eq!(
                snapshot.tool_invocation_bindings,
                vec![agents::AgentToolInvocationBinding {
                    invocation_id: "call".into(),
                    part_id: "tool".into()
                }]
            );
            assert_eq!(snapshot.parts.len(), 1);
            assert!(snapshot.provider_turns.is_empty());
            assert!(snapshot.native_tool_bindings.is_empty());
        }
    }
}

#[test]
fn invalid_or_conflicting_attribution_does_not_mutate_the_snapshot() {
    let mut snapshot = AgentTurnSnapshot::default();
    apply_acp_session_update(
        &mut snapshot,
        &notification(
            "tool_call",
            "original",
            json!({"version":1,"invocationId":"call"}),
        ),
        AcpProviderId::Custom,
    )
    .unwrap();
    for meta in [
        json!({"version":2,"invocationId":"call"}),
        json!({"version":1}),
        json!({"version":1,"invocationId":""}),
        json!({"version":1,"invocationId":"x".repeat(201)}),
        json!({"version":1,"invocationId":"call"}),
    ] {
        let before_parts = snapshot.parts.clone();
        let before_bindings = snapshot.tool_invocation_bindings.clone();
        assert!(
            apply_acp_session_update(
                &mut snapshot,
                &notification("tool_call_update", "other", meta),
                AcpProviderId::Custom
            )
            .is_err()
        );
        assert_eq!(
            serde_json::to_value(&snapshot.parts).unwrap(),
            serde_json::to_value(&before_parts).unwrap()
        );
        assert_eq!(snapshot.tool_invocation_bindings, before_bindings);
    }
    let mut update = notification("tool_call", "missing", Value::Null);
    update["params"]["update"]
        .as_object_mut()
        .unwrap()
        .remove("_meta");
    apply_acp_session_update(&mut snapshot, &update, AcpProviderId::Custom).unwrap();
    assert_eq!(snapshot.tool_invocation_bindings.len(), 1);
}

#[test]
fn history_preserves_the_same_receipt_on_its_actual_message_without_native_facts() {
    let update = notification(
        "tool_call_update",
        "historical-tool",
        json!({"version":1,"invocationId":"call"}),
    );
    let mut live = AgentTurnSnapshot::default();
    apply_acp_session_update(&mut live, &update, AcpProviderId::Custom).unwrap();
    let mut replay = super::super::acp_history_replay::ReplayMessages::default();
    replay.update(&update, AcpProviderId::Custom).unwrap();
    let messages = replay.finish().unwrap();
    assert_eq!(messages.len(), 1);
    assert_eq!(
        messages[0].tool_invocation_bindings,
        live.tool_invocation_bindings
    );
    assert!(messages[0].event.provider_turns.is_empty());
    assert!(messages[0].provider_session_id.is_none());
}

#[cfg(unix)]
#[test]
fn non_codex_initialize_sends_the_thin_capability_over_the_actual_acp_transport() {
    use std::os::unix::fs::PermissionsExt;
    let directory = tempfile::tempdir().unwrap();
    let cli = directory.path().join("provider.mjs");
    let observed = directory.path().join("initialize.json");
    std::fs::write(&cli, format!(r#"#!/usr/bin/env node
import {{ createInterface }} from 'node:readline';
import {{ writeFileSync }} from 'node:fs';
createInterface({{input:process.stdin}}).on('line', line => {{
  const request = JSON.parse(line);
  if (request.method === 'initialize') {{
    writeFileSync({}, JSON.stringify(request.params));
    process.stdout.write(JSON.stringify({{jsonrpc:'2.0',id:request.id,result:{{protocolVersion:1,agentInfo:{{name:'OpenCode',version:'fixture'}},agentCapabilities:{{}}}}}})+'\n');
  }} else if (request.id != null) process.stdout.write(JSON.stringify({{jsonrpc:'2.0',id:request.id,result:{{}}}})+'\n');
}});
"#, json!(observed.to_str().unwrap()))).unwrap();
    let mut permissions = std::fs::metadata(&cli).unwrap().permissions();
    permissions.set_mode(0o755);
    std::fs::set_permissions(&cli, permissions).unwrap();
    let mut config = direct_acp_launch_config(
        "non-codex",
        "OpenCode",
        AcpProviderId::OpenCode,
        Some(Path::new("node")),
        &cli,
        &directory.path().join("mcp.mjs"),
    );
    config.mcp_launcher = None;
    let server =
        AcpServer::start(&config, "", agents::AgentPermissionMode::RequestApproval).unwrap();
    let initialize: Value = serde_json::from_slice(&std::fs::read(observed).unwrap()).unwrap();
    assert_eq!(
        initialize["clientCapabilities"]["_meta"][KEY],
        json!({"version":1})
    );
    drop(server);
}
