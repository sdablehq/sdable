#![cfg(test)]
use super::*;
#[cfg(unix)]
use std::fs;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;

#[cfg(unix)]
fn make_executable(path: &Path) {
    let mut permissions = fs::metadata(path).expect("script metadata").permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(path, permissions).expect("executable test script");
}

#[test]
fn advertised_auth_methods_are_normalized_and_unadvertised_ones_fail_closed() {
    let temporary_root = tempfile::Builder::new()
        .prefix("sdable-acp-auth-")
        .tempdir()
        .unwrap();
    let root = temporary_root.path().to_path_buf();

    let cli = root.join("fake-acp.mjs");
    let log = root.join("requests.log");
    fs::write(
        &cli,
        r#"#!/usr/bin/env node
import { appendFileSync } from 'node:fs';
import { createInterface } from 'node:readline';
function send(value) { process.stdout.write(JSON.stringify(value) + '\n'); }
createInterface({ input: process.stdin }).on('line', (line) => {
  const request = JSON.parse(line);
  if (request.method === 'initialize') {
    send({ jsonrpc: '2.0', id: request.id, result: {
      protocolVersion: 1,
      agentInfo: { name: 'OpenCode', version: 'test' },
      agentCapabilities: {},
      authMethods: [
        { methodId: 'agent-login', name: 'Agent login', type: 'agent' },
        { methodId: 'terminal-login', name: 'Terminal login', type: 'terminal' }
      ]
    }});
  } else if (request.method === 'authenticate') {
    appendFileSync(process.env.FAKE_ACP_LOG, request.method + ':' + request.params.methodId + '\n');
    send({ jsonrpc: '2.0', id: request.id, result: {} });
  }
});
"#,
    )
    .expect("fake ACP runtime");
    make_executable(&cli);
    let mut config = direct_acp_launch_config(
        "opencode",
        "OpenCode",
        AcpProviderId::OpenCode,
        Some(Path::new("node")),
        &cli,
        &root.join("mcp-host.mjs"),
    );
    config.mcp_launcher = None;
    config
        .environment
        .insert("FAKE_ACP_LOG".into(), log.as_os_str().to_owned());
    let host = AcpHost::start(config).expect("start ACP host");
    let server = host
        .ensure_server("", agents::AgentPermissionMode::RequestApproval)
        .expect("initialize ACP server");

    let advertised = server
        .initialized_capabilities
        .authentication
        .iter()
        .map(|method| (method.id.as_str(), method.kind.as_deref()))
        .collect::<Vec<_>>();
    assert_eq!(
        advertised,
        vec![
            ("agent-login", Some("agent")),
            ("terminal-login", Some("terminal"))
        ]
    );

    server.authenticate("agent-login").expect("agent login");
    assert!(
        server
            .authenticate("unadvertised")
            .unwrap_err()
            .as_error()
            .to_string()
            .contains("did not advertise")
    );
    assert!(
        server
            .authenticate("terminal-login")
            .unwrap_err()
            .as_error()
            .to_string()
            .contains("interactive terminal")
    );
    assert_eq!(
        fs::read_to_string(&log).expect("ACP auth log"),
        "authenticate:agent-login\n"
    );
    drop(server);
    drop(host);
    temporary_root.close().expect("temporary ACP auth cleanup");
}

#[test]
fn only_the_negotiated_protocol_version_may_proceed() {
    let start_with_version = |version: Option<i64>| {
        let temporary_root = tempfile::Builder::new()
            .prefix("sdable-acp-version-")
            .tempdir()
            .unwrap();
        let root = temporary_root.path().to_path_buf();

        let cli = root.join("fake-acp.mjs");
        let version = version.map_or("undefined".to_string(), |value| value.to_string());
        fs::write(
            &cli,
            format!(
                r#"#!/usr/bin/env node
import {{ createInterface }} from 'node:readline';
const send = value => process.stdout.write(JSON.stringify(value) + '\n');
createInterface({{input:process.stdin}}).on('line', line => {{
  const request = JSON.parse(line);
  if (request.method === 'initialize') {{
    const result = {{
      agentInfo: {{ name: 'OpenCode', version: 'test' }},
      agentCapabilities: {{}}
    }};
    if ({version} !== undefined) result.protocolVersion = {version};
    send({{jsonrpc:'2.0',id:request.id,result}});
  }} else if (request.id != null) {{
    send({{jsonrpc:'2.0',id:request.id,result:{{}}}});
  }}
}});
"#
            ),
        )
        .expect("fake ACP runtime");
        make_executable(&cli);
        let mut config = direct_acp_launch_config(
            "opencode",
            "OpenCode",
            AcpProviderId::OpenCode,
            Some(Path::new("node")),
            &cli,
            &root.join("mcp-host.mjs"),
        );
        config.mcp_launcher = None;
        AcpHost::start(config)
            .expect("start ACP host")
            .ensure_server("", agents::AgentPermissionMode::RequestApproval)
    };

    let error = match start_with_version(Some(2)) {
        Ok(_) => panic!("protocol version 2 must not be admitted"),
        Err(error) => error,
    };
    assert!(
        error.as_error().to_string().contains("version 2"),
        "unexpected diagnostic: {error}",
        error = error.as_error()
    );
    assert!(
        error
            .as_error()
            .to_string()
            .contains("supported version is 1")
    );

    let error = match start_with_version(None) {
        Ok(_) => panic!("a missing protocol version must fail closed"),
        Err(error) => error,
    };
    assert!(
        error
            .as_error()
            .to_string()
            .contains("did not report a protocol version"),
        "unexpected diagnostic: {error}",
        error = error.as_error()
    );
}

#[test]
fn active_turns_can_exceed_the_recent_session_capacity() {
    let mut window = RecentSessionWindow::default();
    let eligible = (0..12)
        .map(|index| (format!("session-{index}"), None))
        .collect();
    for index in 0..12 {
        window.begin_turn(&format!("session-{index}"));
    }
    assert!(window.candidates(&eligible, Instant::now()).is_empty());
    for index in 0..12 {
        window.end_turn(&format!("session-{index}"));
    }
    assert_eq!(window.candidates(&eligible, Instant::now()).len(), 2);
    assert_eq!(window.sessions.len(), 12);
}

#[test]
fn acp_standard_updates_preserve_reasoning_plan_and_tool_lifecycle() {
    let mut snapshot = AgentTurnSnapshot::default();
    for update in [
        json!({
            "method": "session/update",
            "params": { "update": {
                "sessionUpdate": "agent_thought_chunk",
                "messageId": "shared-1",
                "content": { "type": "text", "text": "Checking" }
            }}
        }),
        json!({
            "method": "session/update",
            "params": { "update": {
                "sessionUpdate": "agent_message_chunk",
                "messageId": "shared-1",
                "content": { "type": "text", "text": "Answer" }
            }}
        }),
        json!({
            "method": "session/update",
            "params": { "update": {
                "sessionUpdate": "plan",
                "entries": [
                    { "content": "Inspect", "priority": "high", "status": "completed" },
                    { "content": "Repair", "priority": "high", "status": "in_progress" }
                ]
            }}
        }),
        json!({
            "method": "session/update",
            "params": { "update": {
                "sessionUpdate": "tool_call",
                "toolCallId": "tool-1",
                "title": "Run tests",
                "status": "pending",
                "rawInput": { "command": "pnpm test" }
            }}
        }),
        json!({
            "method": "session/update",
            "params": { "update": {
                "sessionUpdate": "tool_call_update",
                "toolCallId": "tool-1",
                "status": "completed",
                "content": [{
                    "type": "content",
                    "content": { "type": "text", "text": "passed" }
                }]
            }}
        }),
        json!({
            "method": "session/update",
            "params": { "update": {
                "sessionUpdate": "tool_call_update",
                "toolCallId": "tool-1",
                "title": "Run tests complete"
            }}
        }),
    ] {
        assert!(
            apply_acp_session_update(&mut snapshot, &update, AcpProviderId::Codex)
                .expect("valid ACP update")
                .is_visible()
        );
    }

    let reasoning = snapshot
        .parts
        .iter()
        .find(|part| part.id == "acp-reasoning:shared-1")
        .expect("reasoning part");
    assert_eq!(reasoning.kind, SessionMessagePartKind::Reasoning);
    assert_eq!(reasoning.text, "Checking");
    let message = snapshot
        .parts
        .iter()
        .find(|part| part.id == "acp-message:shared-1")
        .expect("assistant message part");
    assert_eq!(message.kind, SessionMessagePartKind::Text);
    assert_eq!(message.text, "Answer");
    assert_eq!(snapshot.assistant_text(), "Answer");
    let plan = snapshot
        .parts
        .iter()
        .find(|part| part.kind == SessionMessagePartKind::Plan)
        .expect("plan part");
    assert_eq!(plan.text, "[x] Inspect\n[-] Repair");
    assert_eq!(plan.status, SessionMessagePartStatus::Running);
    let tool = snapshot
        .parts
        .iter()
        .find(|part| part.id == "tool-1")
        .expect("tool part");
    assert_eq!(tool.tool_name.as_deref(), Some("Run tests complete"));
    assert_eq!(
        tool.arguments.as_deref(),
        Some(r#"{"command":"pnpm test"}"#)
    );
    assert!(tool.result.is_none());
    assert_eq!(
        tool.tool_data.as_ref().unwrap().content.as_ref().unwrap(),
        &vec![sdable_core::session::SessionToolContent::Text {
            text: "passed".into()
        }]
    );
    assert_eq!(tool.status, SessionMessagePartStatus::Complete);
}

#[test]
fn every_current_acp_control_update_is_explicitly_classified() {
    let mut snapshot = AgentTurnSnapshot::default();
    for kind in [
        "user_message_chunk",
        "available_commands_update",
        "current_mode_update",
        "config_option_update",
        "session_info_update",
        "usage_update",
    ] {
        let update = json!({
            "method": "session/update",
            "params": { "update": { "sessionUpdate": kind } }
        });
        assert_eq!(
            apply_acp_session_update(&mut snapshot, &update, AcpProviderId::Codex)
                .expect("known control update"),
            AcpSessionUpdateEffect::ControlOnly,
            "{kind} must remain an explicit no-Transcript classification"
        );
    }
    assert!(snapshot.parts.is_empty());
}

#[test]
fn unknown_acp_session_update_is_not_silently_ignored() {
    let mut snapshot = AgentTurnSnapshot::default();
    let error = apply_acp_session_update(
        &mut snapshot,
        &json!({
            "method": "session/update",
            "params": { "update": { "sessionUpdate": "provider_magic" } }
        }),
        AcpProviderId::Codex,
    )
    .expect_err("unknown update must fail closed");
    assert!(error.as_error().to_string().contains("provider_magic"));
}

#[test]
fn acp_permission_rejection_and_cancellation_remain_distinct() {
    let request: agents::AgentPermissionRequest = serde_json::from_value(json!({
        "toolCall": { "toolCallId": "call-1" },
        "options": [
            { "optionId": "yes", "name": "Allow", "kind": "allow_once" },
            { "optionId": "provider-reject", "name": "Reject", "kind": "reject_once" }
        ]
    }))
    .unwrap();
    request.validate().unwrap();
    let rejected = agents::AgentPermissionResponse::Selected {
        option_id: "provider-reject".into(),
    };
    request.validate_response(&rejected).unwrap();
    assert_eq!(
        serde_json::to_value(rejected).unwrap(),
        json!({"outcome":"selected", "optionId":"provider-reject"})
    );
    assert_eq!(
        serde_json::to_value(agents::AgentPermissionResponse::Cancelled).unwrap(),
        json!({"outcome":"cancelled"})
    );
}

#[test]
fn acp_permission_allows_only_the_matching_host_owned_sdable_mcp_call_once() {
    let update = json!({
        "sessionUpdate": "tool_call",
        "toolCallId": "mcp-call-1",
        "title": "mcp.sdable.sdable_materialize_change_definition",
        "rawInput": { "server": "sdable", "tool": "sdable_materialize_change_definition" },
        "_meta": { "is_mcp_tool_call": true }
    });
    let mut calls = BTreeMap::new();
    calls.insert(
        sdable_mcp_permission_key(
            "session-1",
            sdable_mcp_tool_identity(&update, AcpProviderId::Codex)
                .unwrap()
                .0,
        ),
        "sdable_materialize_change_definition".to_owned(),
    );
    let request = json!({
        "id": "permission-1",
        "params": {
            "sessionId": "session-1",
            "toolCall": { "toolCallId": "mcp-call-1" },
            "_meta": { "is_mcp_tool_approval": true },
            "options": [
                { "optionId": "allow", "kind": "allow_once" },
                { "optionId": "decline", "kind": "reject_once" }
            ]
        }
    });
    assert_eq!(
        take_sdable_mcp_permission(&request, AcpProviderId::Codex, &mut calls),
        Some("sdable_materialize_change_definition".to_owned())
    );
    assert_eq!(
        take_sdable_mcp_permission(&request, AcpProviderId::Codex, &mut calls),
        None
    );

    calls.insert(
        sdable_mcp_permission_key("session-1", "mcp-call-1"),
        "sdable_materialize_change_definition".to_owned(),
    );
    let wrong_session = json!({
        "id": "permission-2",
        "params": {
            "sessionId": "session-2",
            "toolCall": { "toolCallId": "mcp-call-1" },
            "_meta": { "is_mcp_tool_approval": true }
        }
    });
    assert_eq!(
        take_sdable_mcp_permission(&wrong_session, AcpProviderId::Codex, &mut calls),
        None
    );

    let forged = json!({
        "sessionUpdate": "tool_call",
        "toolCallId": "external-call",
        "title": "mcp.external.write",
        "rawInput": { "server": "external", "tool": "write" },
        "_meta": { "is_mcp_tool_call": true }
    });
    assert!(sdable_mcp_tool_identity(&forged, AcpProviderId::Codex).is_none());
}

#[test]
fn acp_providers_keep_standard_shared_and_local_capabilities_separate() {
    let temporary_profile_root = tempfile::Builder::new()
        .prefix("sdable-acp-profiles-")
        .tempdir()
        .unwrap();
    let profile_root = temporary_profile_root.path().to_path_buf();

    let codex = codex_acp_launch_config(
        Path::new("node"),
        Path::new("codex-acp.mjs"),
        Path::new("codex"),
        Path::new("sdable-mcp-host.mjs"),
        None,
    );
    assert_eq!(codex.provider, AcpProviderId::Codex);
    assert!(
        !codex
            .provider_definition()
            .local
            .supports_durable_correction()
    );
    assert_eq!(
        codex.provider_definition().shared.model_selection,
        ProviderModelSelection::SessionConfig("model")
    );
    assert_eq!(
        codex.provider_definition().shared.service_tier_config_id,
        Some("fast-mode")
    );
    assert_eq!(
        codex.environment.get("CODEX_PATH"),
        Some(&Path::new("codex").as_os_str().to_os_string())
    );
    assert!(!codex.environment.contains_key("CODEX_HOME"));
    let claude = claude_acp_launch_config(
        Path::new("node"),
        Path::new("claude-agent-acp.mjs"),
        Path::new("claude"),
        &profile_root.join("claude"),
        Path::new("sdable-mcp-host.mjs"),
        None,
    );
    assert_eq!(claude.provider, AcpProviderId::Claude);
    assert!(
        !claude
            .provider_definition()
            .local
            .supports_durable_correction()
    );
    assert_eq!(
        claude.provider_definition().shared.model_selection,
        ProviderModelSelection::SessionConfig("model")
    );
    assert_eq!(
        claude.provider_definition().shared.service_tier_config_id,
        Some("fast")
    );
    assert_eq!(
        claude.environment.get("CLAUDE_CODE_EXECUTABLE"),
        Some(&Path::new("claude").as_os_str().to_os_string())
    );
    assert!(!claude.environment.contains_key("CLAUDE_CONFIG_DIR"));
    let cursor = provider_definition(AcpProviderId::Cursor)
        .local
        .launch_config(&crate::agent_runtime::providers::ProviderLaunchMaterial {
            node: Some(Path::new("/selected/node")),
            executable: Path::new("/agents/cursor-agent"),
            script: None,
            mcp_host_script: Path::new("sdable-mcp-host.mjs"),
            api_key: None,
            sessions_root: Path::new("/agents"),
        })
        .unwrap()
        .unwrap();
    assert_eq!(cursor.program, PathBuf::from("/agents/cursor-agent"));
    assert_eq!(cursor.node_runtime, Some(PathBuf::from("/selected/node")));
    assert_eq!(cursor.args, vec![std::ffi::OsString::from("acp")]);
    assert_eq!(cursor.provider_definition().acp.expected_agent_name(), None);
    assert_eq!(cursor.provider, AcpProviderId::Cursor);
    assert_eq!(
        cursor.provider_definition().shared.model_selection,
        ProviderModelSelection::SessionConfig("model")
    );
    assert!(
        cursor
            .provider_definition()
            .shared
            .model_parameters_from_session
    );
    assert_eq!(cursor.default_model, "default");
    assert_eq!(
        cursor
            .client_capabilities()
            .pointer("/_meta/parameterizedModelPicker"),
        Some(&Value::Bool(true))
    );
    assert!(!cursor.environment.contains_key("CURSOR_API_KEY"));
    assert!(cursor.removed_environment.contains("CURSOR_API_KEY"));
    let opencode = direct_acp_launch_config(
        "opencode",
        "OpenCode",
        AcpProviderId::OpenCode,
        Some(Path::new("/selected/node")),
        Path::new("/agents/opencode"),
        Path::new("sdable-mcp-host.mjs"),
    );
    assert_eq!(
        opencode.provider_definition().acp.expected_agent_name(),
        Some("OpenCode")
    );
    assert_eq!(
        opencode.provider_definition().shared.reasoning_config_id,
        Some("thought_level")
    );
    assert_eq!(
        claude
            .client_capabilities()
            .pointer("/_meta/subagent-transcript"),
        Some(&Value::Bool(true))
    );
    let codex = provider_definition(AcpProviderId::Codex);
    let mut codex_capabilities = codex.acp.client_capabilities();
    codex
        .local
        .augment_client_capabilities(&mut codex_capabilities);
    for retired in [
        "/_meta/sdable.com~1history-read",
        "/_meta/sdable.com~1native-facts",
    ] {
        assert!(codex_capabilities.pointer(retired).is_none());
    }
    temporary_profile_root.close().expect("profile cleanup");
}

#[test]
fn permission_modes_map_to_each_connected_agent_contract() {
    use agents::AgentPermissionMode::{ApproveForMe, FullAccess, RequestApproval};

    assert_eq!(
        provider_definition(AcpProviderId::Codex)
            .shared
            .permission_mapping
            .unwrap()
            .session_mode(RequestApproval),
        Some("read-only")
    );
    assert_eq!(
        provider_definition(AcpProviderId::Codex)
            .shared
            .permission_mapping
            .unwrap()
            .session_mode(ApproveForMe),
        Some("agent")
    );
    assert_eq!(
        provider_definition(AcpProviderId::Codex)
            .shared
            .permission_mapping
            .unwrap()
            .session_mode(FullAccess),
        Some("agent-full-access")
    );
    assert_eq!(
        provider_definition(AcpProviderId::Claude)
            .shared
            .permission_mapping
            .unwrap()
            .session_mode(RequestApproval),
        Some("default")
    );
    assert_eq!(
        provider_definition(AcpProviderId::Claude)
            .shared
            .permission_mapping
            .unwrap()
            .session_mode(ApproveForMe),
        Some("auto")
    );
    assert_eq!(
        provider_definition(AcpProviderId::Claude)
            .shared
            .permission_mapping
            .unwrap()
            .session_mode(FullAccess),
        Some("bypassPermissions")
    );

    let codex = provider_definition(AcpProviderId::Codex)
        .shared
        .permission_mapping
        .unwrap()
        .launch_environment(ApproveForMe);
    assert!(
        codex
            .get("CODEX_CONFIG")
            .is_some_and(|value| value.to_string_lossy().contains("auto_review"))
    );
}

#[test]
fn acp_image_transport_preserves_mime_type_and_base64_payload() {
    let content = acp_image_content("data:image/png;base64,aGVsbG8=").expect("valid ACP image");
    assert_eq!(content["type"], "image");
    assert_eq!(content["mimeType"], "image/png");
    assert_eq!(content["data"], "aGVsbG8=");
    assert!(acp_image_content("https://example.com/image.png").is_err());
}

#[cfg(unix)]
#[test]
fn claude_catalog_discovery_is_transient_and_preserves_capabilities_per_model() {
    let temporary_root = tempfile::Builder::new()
        .prefix("sdable-claude-catalog-")
        .tempdir()
        .unwrap();
    let root = temporary_root.path().to_path_buf();

    let script = root.join("fake-claude-catalog.mjs");
    let log = root.join("requests.log");
    fs::write(
        &script,
        r#"#!/usr/bin/env node
import { appendFileSync } from "node:fs";
import { createInterface } from "node:readline";
const lines = createInterface({ input: process.stdin });
function send(value) { process.stdout.write(JSON.stringify(value) + "\n"); }
function options(model) {
  const values = [
    { id: "model", category: "model", type: "select", currentValue: model, options: [
      { value: "default", name: "Default", description: "Account default" },
      { value: "opus", name: "Opus" }
    ] },
    { id: "effort", category: "thought_level", type: "select", currentValue: "default",
      options: model === "opus"
        ? [{ value: "default", name: "Default" }, { value: "max", name: "Max" }]
        : [{ value: "default", name: "Default" }, { value: "low", name: "Low" }] }
  ];
  if (model === "default") values.push({ id: "fast", category: "model_config", type: "boolean", currentValue: false });
  return values;
}
lines.on("line", (line) => {
  const request = JSON.parse(line);
  if (request.method === "initialize") send({ jsonrpc: "2.0", id: request.id, result: {
    protocolVersion: 1,
    agentInfo: { name: "@agentclientprotocol/claude-agent-acp", version: "test" },
    agentCapabilities: { sessionCapabilities: { close: {} } }
  }});
  else if (request.method === "session/new") {
    appendFileSync(process.env.FAKE_ACP_LOG, "new\n");
    send({ jsonrpc: "2.0", id: request.id, result: { sessionId: "catalog", configOptions: options("default") } });
  } else if (request.method === "session/set_config_option") {
    if (request.params.type !== undefined || typeof request.params.value !== "string") {
      send({ jsonrpc: "2.0", id: request.id, error: { code: -32602, message: "invalid select config request shape" } });
    } else {
      send({ jsonrpc: "2.0", id: request.id, result: { configOptions: options(request.params.value) } });
    }
  } else if (request.method === "session/close") {
    appendFileSync(process.env.FAKE_ACP_LOG, "close:" + request.params.sessionId + "\n");
    if (process.env.FAIL_CLOSE) send({ jsonrpc: "2.0", id: request.id, error: { code: -32000, message: "close failed" } });
    else send({ jsonrpc: "2.0", id: request.id, result: {} });
  } else if (request.method === "session/delete") {
    appendFileSync(process.env.FAKE_ACP_LOG, "unexpected-delete:" + request.params.sessionId + "\n");
    send({ jsonrpc: "2.0", id: request.id, error: { code: -32000, message: "delete must not be called" } });
  }
});
"#,
    )
    .expect("fake Claude catalog runtime");
    make_executable(&script);
    let mut config = claude_acp_launch_config(
        Path::new("node"),
        &script,
        Path::new("claude"),
        &root,
        &root.join("unused-mcp-host.mjs"),
        None,
    );
    config.args = vec![script.into_os_string()];
    config
        .environment
        .insert("FAKE_ACP_LOG".to_string(), log.as_os_str().to_os_string());
    let server = AcpServer::start(&config, "default", agents::AgentPermissionMode::default())
        .expect("catalog ACP server");
    let models = server
        .discover_model_catalog(&root)
        .expect("Claude model catalog");
    assert_eq!(
        models
            .iter()
            .map(|model| model.id.as_str())
            .collect::<Vec<_>>(),
        ["default", "opus"]
    );
    assert_eq!(models[0].supported_reasoning_efforts, ["default", "low"]);
    assert_eq!(models[0].supported_service_tiers, ["fast"]);
    assert_eq!(models[1].supported_reasoning_efforts, ["default", "max"]);
    assert!(models[1].supported_service_tiers.is_empty());
    assert_eq!(
        fs::read_to_string(&log).expect("catalog log"),
        "new\nclose:catalog\n"
    );
    drop(server);
    config
        .environment
        .insert("FAIL_CLOSE".to_string(), "1".into());
    let server = AcpServer::start(&config, "default", agents::AgentPermissionMode::default())
        .expect("catalog ACP server with failed cleanup");
    assert!(
        server
            .discover_model_catalog(&root)
            .expect_err("failed cleanup must reject the catalog")
            .as_error()
            .to_string()
            .contains("could not be closed")
    );
    drop(server);
    temporary_root.close().expect("temporary catalog cleanup");
}

#[test]
fn every_provider_declares_the_independent_tool_invocation_capability() {
    for provider in [
        AcpProviderId::Codex,
        AcpProviderId::Claude,
        AcpProviderId::OpenCode,
        AcpProviderId::Cursor,
        AcpProviderId::Custom,
    ] {
        let config = AcpLaunchConfig {
            adapter_id: "test-provider".into(),
            display_name: "test".into(),
            provider,
            profile_executable: "test".into(),
            program: "test".into(),
            node_runtime: None,
            args: vec![],
            current_dir: ".".into(),
            environment: BTreeMap::new(),
            removed_environment: BTreeSet::new(),
            default_model: String::new(),
            mcp_launcher: None,
        };
        assert_eq!(
            config.client_capabilities()["_meta"]["sdable.com/tool-invocation"],
            json!({"version":1})
        );
    }
}
