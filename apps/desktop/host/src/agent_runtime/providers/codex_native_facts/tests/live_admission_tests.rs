#![cfg(test)]
use super::*;
use connection_capabilities::{
    CapabilityFact, CapabilityStatus, ConnectionCapabilities, ConnectionCapability as C,
};

fn matrix() -> ConnectionCapabilities {
    ConnectionCapabilities::negotiate(
        &json!({"agentInfo":{"version":"fixture"},"agentCapabilities":{"loadSession":true,"_meta":{(KEY):{"version":1}}}}),
        provider_definition(AcpProviderId::Codex),
    )
}

fn receipt() -> Value {
    let mut value = notification(update("completed"));
    value["params"]["update"]["sessionUpdate"] = json!("tool_call_update");
    value["params"]["update"]["_meta"][KEY]["requestId"] = json!("prompt-request");
    value["params"]["update"]["_meta"][KEY]["invocationId"] = json!("invocation");
    value["params"]["update"]["_meta"][KEY]["mcpServer"] = json!("sdable");
    value["params"]["update"]["_meta"][KEY]["mcpTool"] = json!("sdable_read_context");
    value
}

fn bind(
    live: &mut LiveNativeFacts,
    snapshot: &mut AgentTurnSnapshot,
    matrix: &mut ConnectionCapabilities,
) {
    let value = notification(json!({"sessionUpdate":"session_info_update","_meta":{
        (KEY):{"version":1,"sessionId":"native-session","requestId":"prompt-request",
        "binding":true,"turn":{"id":"native-turn"}}}}));
    live.apply(snapshot, &value, matrix).unwrap();
}

#[test]
fn live_receipt_admits_mcp_before_snapshot_and_preserves_other_connection_facts() {
    let mut matrix = matrix();
    let other = matrix.clone();
    let mut live = LiveNativeFacts::new("native-session", "prompt-request");
    let mut snapshot = AgentTurnSnapshot::default();
    bind(&mut live, &mut snapshot, &mut matrix);
    let before = matrix.clone();
    assert_eq!(
        matrix.facts[&C::McpIdentity].status,
        CapabilityStatus::Unknown
    );
    live.apply(&mut snapshot, &receipt(), &mut matrix).unwrap();
    assert_eq!(
        matrix.facts[&C::McpIdentity].status,
        CapabilityStatus::Supported
    );
    assert!(
        matrix.facts[&C::McpIdentity]
            .source
            .contains("live native observation")
    );
    assert_eq!(snapshot.native_tool_bindings.len(), 1);
    assert_eq!(snapshot.native_tool_bindings[0].invocation_id, "invocation");
    for (key, fact) in &before.facts {
        if *key != C::McpIdentity {
            assert_eq!(&matrix.facts[key], fact);
        }
    }
    assert_eq!(matrix.actual_declaration, before.actual_declaration);
    assert_eq!(
        other.facts[&C::McpIdentity].status,
        CapabilityStatus::Unknown
    );
}

#[test]
fn missing_invalid_or_unrelated_receipts_never_grant_mcp_support() {
    for case in [
        "missing",
        "invalid",
        "request",
        "session",
        "outer-session",
        "part",
    ] {
        let mut matrix = matrix();
        let mut live = LiveNativeFacts::new("native-session", "prompt-request");
        let mut snapshot = AgentTurnSnapshot::default();
        bind(&mut live, &mut snapshot, &mut matrix);
        let before = matrix.facts.clone();
        let mut value = receipt();
        match case {
            "missing" => {
                value["params"]["update"]["_meta"]
                    .as_object_mut()
                    .unwrap()
                    .remove(KEY);
            }
            "invalid" => value["params"]["update"]["_meta"][KEY]["mcpTool"] = Value::Null,
            "request" => value["params"]["update"]["_meta"][KEY]["requestId"] = json!("other"),
            "session" => value["params"]["update"]["_meta"][KEY]["sessionId"] = json!("other"),
            "outer-session" => value["params"]["sessionId"] = json!("other"),
            "part" => {
                apply_acp_session_update(&mut snapshot, &value, AcpProviderId::Codex).unwrap();
                snapshot.parts[0].provider_item_id = Some("other".into());
            }
            _ => unreachable!(),
        }
        let result = live.apply(&mut snapshot, &value, &mut matrix);
        assert_eq!(
            result.is_err(),
            matches!(case, "invalid" | "outer-session" | "part"),
            "{case}"
        );
        assert_eq!(matrix.facts, before, "{case}");
        assert!(snapshot.native_tool_bindings.is_empty(), "{case}");
    }
}

#[test]
fn unsupported_failed_and_closed_connections_do_not_consume_live_receipt_identity() {
    for case in ["unsupported", "failed", "closed"] {
        let mut matrix = matrix();
        let mut live = LiveNativeFacts::new("native-session", "prompt-request");
        let mut snapshot = AgentTurnSnapshot::default();
        bind(&mut live, &mut snapshot, &mut matrix);
        match case {
            "unsupported" => {
                matrix.facts.insert(
                    C::McpIdentity,
                    CapabilityFact::unsupported("unavailable", "test"),
                );
            }
            "failed" => {
                matrix.facts.insert(
                    C::McpIdentity,
                    CapabilityFact::failed("unavailable", "test"),
                );
            }
            "closed" => matrix.transport_failed("closed"),
            _ => unreachable!(),
        }
        let before = matrix.facts.clone();
        live.apply(&mut snapshot, &receipt(), &mut matrix).unwrap();
        assert_eq!(matrix.facts, before);
        assert!(snapshot.native_tool_bindings.is_empty());
    }
}

#[cfg(unix)]
#[test]
fn native_only_stdio_prompt_admits_completion_receipt_before_delta_and_output() {
    let root = tempfile::tempdir().unwrap();
    let script = root.path().join("native.mjs");
    std::fs::write(&script, r#"
import {createInterface} from 'node:readline';
const send = value => process.stdout.write(JSON.stringify(value)+'\n');
createInterface({input:process.stdin}).on('line', line => {
 const r=JSON.parse(line), reply=result=>send({jsonrpc:'2.0',id:r.id,result});
 if(r.method==='initialize') reply({protocolVersion:1,agentInfo:{name:'@agentclientprotocol/codex-acp',version:'fixture'},agentCapabilities:{loadSession:true,_meta:{'sdable.com/native-facts':{version:1}}}});
 else if(r.method==='session/new') reply({sessionId:'native-session',configOptions:[{id:'mode',category:'mode',type:'select',currentValue:'read-only',options:[{value:'agent',name:'Agent'}]}]});
 else if(r.method==='session/set_config_option') reply({configOptions:[{id:r.params.configId,category:'mode',type:'select',currentValue:r.params.value,options:[{value:r.params.value,name:'Selected'}]}]});
 else if(r.method==='session/prompt') {
  const base={version:1,sessionId:r.params.sessionId,requestId:r.params._meta['sdable.com/native-facts'].requestId,turn:{id:'native-turn'}};
  const update=u=>send({jsonrpc:'2.0',method:'session/update',params:{sessionId:r.params.sessionId,update:u}});
  update({sessionUpdate:'session_info_update',_meta:{'sdable.com/native-facts':{...base,binding:true}}});
  update({sessionUpdate:'tool_call_update',toolCallId:'receipt',status:'completed',_meta:{'sdable.com/native-facts':{...base,itemId:'item',invocationId:'actual-invocation',mcpServer:'sdable',mcpTool:'sdable_read_context'}}});
  reply({stopReason:'end_turn'});
 } else if(r.id!=null) reply({});
});
"#).unwrap();
    crate::agent_runtime::acp_profiles::install_fixture_managed_entry(root.path());
    let controller = SessionController::default();
    let runtime = &controller.runtime;
    runtime
        .prepare(
            "codex",
            Path::new("/bin/true"),
            None,
            Some(Path::new("node")),
            Some(&script),
            Some(&root.path().join("mcp.mjs")),
            None,
        )
        .unwrap();
    let host = runtime.acp.lock().unwrap()["codex"].clone();
    host.ensure_session_server("local", "", agents::AgentPermissionMode::default())
        .unwrap();
    let query = || {
        controller
            .connection_capabilities("codex")
            .unwrap()
            .into_iter()
            .find(|c| c.session_id == "local")
            .unwrap()
    };
    let before = query();
    assert_eq!(
        before.capabilities.facts[&C::McpIdentity].status,
        CapabilityStatus::Unknown
    );
    let (_sender, cancel) = mpsc::channel();
    let mut receipt_deltas = 0;
    let output = runtime
        .run_turn(
            "local",
            "codex",
            AgentTurnRequest {
                image_offsets: &[],
                elicitation_handler: None,
                cwd: root.path(),
                prompt: "receipt",
                provider_title: None,
                provider_session_id: None,
                fork_before_turn_id: None,
                permission_mode: agents::AgentPermissionMode::default(),
                permission_handler: None,
                writable_roots: &[],
                model: None,
                reasoning_effort: None,
                service_tier: None,
                images: &[],
                cancel,
                dynamic_tools: &[],
            },
            || Ok(()),
            |snapshot| {
                if !snapshot.native_tool_bindings.is_empty() {
                    assert_eq!(
                        query().capabilities.facts[&C::McpIdentity].status,
                        CapabilityStatus::Supported
                    );
                    assert_eq!(
                        snapshot.native_tool_bindings[0].invocation_id,
                        "actual-invocation"
                    );
                    receipt_deltas += 1;
                }
            },
        )
        .unwrap();
    assert!(receipt_deltas > 0);
    assert_eq!(output.native_tool_bindings.len(), 1);
    assert_eq!(output.native_tool_bindings[0].provider_item_id, "item");
    let after = query();
    assert_eq!(after.instance_id, before.instance_id);
    assert_eq!(
        after.capabilities.actual_declaration,
        before.capabilities.actual_declaration
    );
    for (key, fact) in before.capabilities.facts {
        if key != C::McpIdentity {
            assert_eq!(after.capabilities.facts[&key], fact);
        }
    }
    runtime.invalidate("codex", || {});
}
