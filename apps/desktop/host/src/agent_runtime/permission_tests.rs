#![cfg(test)]
use super::permission::supported_permission_modes;
use super::*;
use agents::AgentPermissionMode::{ApproveForMe, FullAccess, RequestApproval};
use std::fs;

#[test]
fn capability_projection_and_admission_share_provider_authority() {
    for adapter in ["claude", "codex"] {
        assert_eq!(
            supported_permission_modes(adapter),
            agents::AgentPermissionMode::ALL
        );
    }
    for adapter in ["cursor"] {
        assert_eq!(
            supported_permission_modes(adapter),
            vec![RequestApproval, FullAccess]
        );
        assert!(validate_permission_mode_for(adapter, false, ApproveForMe).is_err());
    }
    assert_eq!(
        supported_permission_modes("opencode"),
        vec![RequestApproval]
    );
    assert!(supported_permission_modes("unknown").is_empty());
}

fn role_surface(
    adapter: &str,
    trigger: Option<sdable_core::session::AgentTrigger>,
) -> capabilities::TurnSurface {
    let mut sessions = sdable_core::session::SessionStore::default();
    let project = sdable_core::ProjectId::from("permission-profile".to_owned());
    let session = sessions
        .open_change_session(
            &project,
            "change".to_owned().into(),
            vec![],
            sdable_core::authority::Stage::Running,
            Some("attempt".to_owned().into()),
            adapter.into(),
            "session".into(),
        )
        .unwrap();
    let session = match trigger {
        Some(trigger) => sessions.bind_intent(&session.id, trigger).unwrap(),
        None => session,
    };
    let role = capabilities::for_session(&session);
    capabilities::TurnSurface::assemble(
        &role,
        &sdable_core::session::TurnId::from("turn".to_owned()),
        ["sdable_submit_evidence_review".to_owned()],
        capabilities::execution_boundary(std::path::Path::new("/workspace"), &[]),
        agents::AgentPermissionMode::RequestApproval,
    )
}

#[test]
fn published_tools_are_satisfied_and_residuals_follow_role_policy() {
    let request: agents::AgentPermissionRequest = serde_json::from_value(json!({
        "toolCall":{"toolCallId":"command", "title":"Command"},
        "options":[{"optionId":"native-option","name":"Allow for this Turn","kind":"allow_once"}]
    }))
    .unwrap();
    let root = role_surface("claude", None);
    let received = Arc::new(Mutex::new(None));
    let observed = received.clone();
    let responder: agents::AgentPermissionResponder = Box::new(move |response| {
        *observed.lock().unwrap() = Some(response);
        Ok(())
    });
    let expected = agents::AgentPermissionResponse::Selected {
        option_id: "native-option".into(),
    };
    let response = expected.clone();
    let _cancel = resolve_permission(&root, request.clone(), responder, |_, respond| {
        respond(response)?;
        Ok(Box::new(|| {}))
    })
    .unwrap();
    assert_eq!(
        received.lock().unwrap().as_ref(),
        Some(&expected),
        "a root residual request still asks Human"
    );

    let published: agents::AgentPermissionRequest = serde_json::from_value(json!({
        "toolCall":{"toolCallId":"review","name":"sdable_submit_evidence_review"},
        "options":[{"optionId":"allow-once","name":"Yes","kind":"allow_once"}]
    }))
    .unwrap();
    let reviewer = role_surface(
        "claude",
        Some(sdable_core::session::AgentTrigger::EvidenceReview),
    );
    let received = Arc::new(Mutex::new(None));
    let observed = received.clone();
    let responder: agents::AgentPermissionResponder = Box::new(move |response| {
        *observed.lock().unwrap() = Some(response);
        Ok(())
    });
    let _cancel = resolve_permission(&reviewer, published, responder, |_, _| {
        panic!("published review tool must not ask Human")
    })
    .unwrap();
    assert_eq!(
        *received.lock().unwrap(),
        Some(agents::AgentPermissionResponse::Selected {
            option_id: "allow-once".into()
        })
    );

    let residual: agents::AgentPermissionRequest = serde_json::from_value(json!({
        "toolCall":{"toolCallId":"bash", "name":"Bash"},
        "options":[{"optionId":"native-option","name":"Allow","kind":"allow_once"}]
    }))
    .unwrap();
    let received = Arc::new(Mutex::new(None));
    let observed = received.clone();
    let responder: agents::AgentPermissionResponder = Box::new(move |response| {
        *observed.lock().unwrap() = Some(response);
        Ok(())
    });
    let _cancel = resolve_permission(&reviewer, residual, responder, |_, _| {
        panic!("review residual must not ask Human")
    })
    .unwrap();
    assert_eq!(
        *received.lock().unwrap(),
        Some(agents::AgentPermissionResponse::Cancelled)
    );
}

#[test]
fn unrepresentable_published_permission_keeps_identity_through_both_producers_and_transport() {
    let surface = Arc::new(role_surface(
        "claude",
        Some(sdable_core::session::AgentTrigger::EvidenceReview),
    ));
    let params = json!({
        "sessionId":"permission-session",
        "toolCall":{"toolCallId":"review", "name":"sdable_submit_evidence_review"},
        "options":[{"optionId":"persistent", "name":"Always allow", "kind":"allow_always"}],
        "_meta":{"is_mcp_tool_approval":true}
    });
    for acp in [false, true] {
        let error = if acp {
            let registry = super::acp_permission::AcpPermissionRegistry::new(
                Arc::new(Mutex::new(None)),
                Arc::new(Mutex::new(BTreeMap::new())),
            );
            let (failures, observed) = mpsc::channel();
            let route = super::acp_permission::AcpPermissionRoute::new(
                Arc::new(|_, _| panic!("an unrepresentable published grant must not ask Human")),
                failures,
                Some(Arc::clone(&surface)),
            );
            route.record_mcp_call(
                "permission-session",
                "review",
                "sdable_submit_evidence_review",
            );
            registry.dispatch(
                &json!({"jsonrpc":"2.0","id":10,"method":"session/request_permission","params":params}),
                Some(route),
                AcpProviderId::Codex,
                false,
                &Mutex::new(super::connection_capabilities::ConnectionCapabilities::negotiate(
                    &json!({"agentInfo":{"version":"1.12.0-sdable.6"},"agentCapabilities":{}}),
                    provider_definition(AcpProviderId::Codex),
                )),
            );
            observed.recv().unwrap()
        } else {
            match resolve_permission(
                &surface,
                serde_json::from_value(params.clone()).unwrap(),
                Box::new(|_| panic!("no approval may be sent")),
                |_, _| panic!("an unrepresentable published grant must not ask Human"),
            ) {
                Ok(_) => panic!("missing allow-once must be refused"),
                Err(error) => error,
            }
        };
        let command = crate::response::diagnostic("agentTurnFailed", error.clone());
        let event = crate::response::diagnostic("list_agent_events", error);
        assert_eq!(command["code"], json!(30533));
        assert_eq!(event["code"], command["code"]);
        assert!(command["data"]["errorId"].as_str().is_some());
        assert_eq!(event["data"]["errorId"], command["data"]["errorId"]);
        assert!(command["data"].to_string().contains("no allow-once"));
    }
}

fn projection_surface() -> crate::agent_runtime::capabilities::TurnSurface {
    use crate::agent_runtime::capabilities::{
        ApprovalPolicy, ResidualApproval, RoleIdentity, TurnSurface,
    };
    TurnSurface {
        role_identity: RoleIdentity::Reviewer,
        role_contract_revision: 1,
        turn_id: sdable_core::session::TurnId::from("meta-test".to_owned()),
        published_tools: Arc::from(vec!["sdable_submit_evidence_review".to_owned()]),
        approval: ApprovalPolicy {
            residual: ResidualApproval::Deny,
        },
        permission_mode: agents::AgentPermissionMode::RequestApproval,
        instructions: "review",
        digest: "meta-test".to_owned(),
    }
}

fn projection_tools() -> Vec<agents::DynamicTool> {
    vec![agents::DynamicTool {
        effects: agents::ToolEffects::unknown(),
        name: agents::ToolName::test("sdable_submit_evidence_review"),
        description: "Review result".into(),
        input_schema: json!({"type":"object"}),
        action_execution_id: None,
        handler: agents::tool_handler(|_| Ok(json!({}))),
    }]
}

#[test]
fn claude_surface_projection_confirms_version_before_prompt() {
    mcp_registry::clear("");
    let (temporary_root, _, server) = fixture("claude", "", RequestApproval);
    let server = server.unwrap();
    mcp_registry::publish_surface_with_delivery(
        "",
        Some(Arc::new(projection_surface())),
        Arc::new(projection_tools()),
        None,
        None,
    );
    let metadata = server.new_session_meta(None).unwrap();
    assert_eq!(
        metadata.pointer("/claudeCode/options/allowedTools"),
        Some(&json!(["mcp__sdable__sdable_submit_evidence_review"]))
    );
    mcp_registry::clear("");
    drop(server);
    temporary_root.close().unwrap();
}

#[test]
fn claude_surface_projection_fails_before_prompt_for_an_old_adapter() {
    mcp_registry::clear("");
    let (temporary_root, _, server) = fixture("claude", "bad-version", RequestApproval);
    let server = server.unwrap();
    mcp_registry::publish_surface_with_delivery(
        "",
        Some(Arc::new(projection_surface())),
        Arc::new(projection_tools()),
        None,
        None,
    );
    assert!(server.new_session_meta(None).is_err());
    mcp_registry::clear("");
    drop(server);
    temporary_root.close().unwrap();
}

fn fixture(
    adapter: &str,
    fault: &str,
    mode: agents::AgentPermissionMode,
) -> (tempfile::TempDir, PathBuf, Result<AcpServer, sdable_core::error::ErrorInput>) {
    let temporary_root = tempfile::Builder::new().prefix("sdable-permission-").tempdir().unwrap();
    let root = temporary_root.path().to_path_buf();

    let script = root.join("agent.mjs");
    fs::write(&script, r#"
import {createInterface} from 'node:readline';
import {appendFileSync} from 'node:fs';
const adapter=process.env.PROVIDER, fault=process.env.FAULT;
let mode='plan';
const options=()=>[{id:'mode',category:'mode',type:'select',currentValue:mode,options:(fault==='missing'?[]:['plan','build','auto','default','bypassPermissions']).map(value=>({value,name:value}))}];
const modes=()=>({currentModeId:mode,availableModes:(fault==='missing'?[]:['agent','ask']).map(id=>({id,name:id}))});
const send=(id,result)=>process.stdout.write(JSON.stringify({jsonrpc:'2.0',id,result})+'\n');
createInterface({input:process.stdin}).on('line',line=>{
 const r=JSON.parse(line); appendFileSync(process.env.LOG,r.method+':'+(r.params?.value??r.params?.modeId??'')+'\n');
 if(r.method==='initialize') send(r.id,{protocolVersion:1,agentInfo:{name:adapter==='claude'?'@agentclientprotocol/claude-agent-acp':adapter==='opencode'?'OpenCode':'Cursor',version:adapter==='claude'?(fault==='bad-version'?'0.1.0':'0.79.0'):'test'},agentCapabilities:{loadSession:true},authMethods:[{id:'cursor_login',name:'Login'}]});
 else if(r.method==='authenticate') send(r.id,{});
 else if(r.method==='session/new'||r.method==='session/load') send(r.id,{sessionId:'session',...(adapter==='cursor'?{modes:modes()}:{configOptions:options()})});
 else if(r.method==='session/set_mode'||r.method==='session/set_config_option') {
  if(fault==='reject') process.stdout.write(JSON.stringify({jsonrpc:'2.0',id:r.id,error:{code:-32602,message:'mode rejected'}})+'\n');
  else {mode=fault==='downgrade'?'plan':(r.params.value??r.params.modeId);send(r.id,adapter==='cursor'?{}:{configOptions:options()});}
 }
});
"#).unwrap();
    let provider = match adapter {
        "claude" => AcpProviderId::Claude,
        "cursor" => AcpProviderId::Cursor,
        _ => AcpProviderId::OpenCode,
    };
    let config = AcpLaunchConfig {
        adapter_id: adapter.into(),
        display_name: adapter.into(),
        provider,
        profile_executable: PathBuf::from("node"),
        program: PathBuf::from("node"),
        node_runtime: Some(PathBuf::from("node")),
        args: vec![script.into_os_string()],
        current_dir: root.clone(),
        environment: BTreeMap::from([
            ("PROVIDER".into(), adapter.into()),
            ("FAULT".into(), fault.into()),
            ("LOG".into(), root.join("requests").into_os_string()),
        ]),
        removed_environment: BTreeSet::new(),
        default_model: String::new(),
        mcp_launcher: None,
    };
    let result = AcpServer::start(&config, "", mode);
    (temporary_root, root, result)
}

#[test]
fn unsupported_permission_intents_are_rejected_before_process_spawn() {
    for (adapter, mode) in [
        ("cursor", ApproveForMe),
        ("opencode", ApproveForMe),
        ("opencode", FullAccess),
    ] {
        let (temporary_root, root, server) = fixture(adapter, "", mode);
        assert!(
            server
                .err()
                .unwrap()
                .as_error()
                .to_string()
                .contains("does not support")
        );
        assert!(!root.join("requests").exists());
        temporary_root.close().unwrap();
    }
}

#[test]
fn supported_modes_are_negotiated_on_new_and_restored_sessions() {
    for (adapter, mode, native) in [
        ("claude", ApproveForMe, "auto"),
        ("claude", RequestApproval, "default"),
        ("claude", FullAccess, "bypassPermissions"),
        ("cursor", RequestApproval, "agent"),
        ("cursor", FullAccess, "agent"),
    ] {
        let (temporary_root, root, server) = fixture(adapter, "", mode);
        let server = server.unwrap();
        server
            .new_session(&root, "", None, None, None, &[], None, None, &mut |_, _| {
                Ok(())
            })
            .unwrap();
        server
            .open_session(
                Some("session"),
                &root,
                "",
                None,
                None,
                None,
                &[],
                None,
                None,
                &mut |_, _| Ok(()),
            )
            .unwrap();
        let log = fs::read_to_string(root.join("requests")).unwrap();
        let method = if adapter == "cursor" {
            "session/set_mode"
        } else {
            "session/set_config_option"
        };
        assert_eq!(
            log.matches(&format!("{method}:{native}\n")).count(),
            2,
            "{adapter}: {log}"
        );
        drop(server);
        temporary_root.close().unwrap();
    }
}

#[test]
fn missing_rejected_and_downgraded_modes_fail_then_explicit_retry_succeeds() {
    for adapter in ["claude", "cursor"] {
        for fault in ["missing", "reject", "downgrade"] {
            if adapter == "cursor" && fault == "downgrade" {
                continue;
            }
            let (temporary_root, root, server) = fixture(adapter, fault, RequestApproval);
            let server = server.unwrap();
            assert!(
                server
                    .new_session(
                        &root,
                        "",
                        None,
                        None,
                        None,
                        &[],
                        None,
                        None,
                        &mut |_, _| Ok(())
                    )
                    .is_err(),
                "{adapter}: {fault}"
            );
            assert!(
                !fs::read_to_string(root.join("requests"))
                    .unwrap()
                    .contains("session/prompt")
            );
            drop(server);
            temporary_root.close().unwrap();
        }
        let (temporary_root, root, server) = fixture(adapter, "", RequestApproval);
        let server = server.unwrap();
        server
            .new_session(&root, "", None, None, None, &[], None, None, &mut |_, _| {
                Ok(())
            })
            .unwrap();
        drop(server);
        temporary_root.close().unwrap();
    }
}
