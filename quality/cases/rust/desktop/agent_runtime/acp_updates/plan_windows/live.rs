#![cfg(test)]
use super::*;
#[test]
#[ignore = "requires installed Codex credentials and network access"]
fn codex_reports_plan_window_for_real_mcp_call() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let cli = PathBuf::from(
        std::env::var_os("SDABLE_CODEX_ACP_CONNECTOR")
            .expect("SDABLE_CODEX_ACP_CONNECTOR must point to the downloaded connector entry"),
    );
    let executable = PathBuf::from(
        std::env::var_os("SDABLE_CODEX_EXECUTABLE")
            .expect("SDABLE_CODEX_EXECUTABLE must point to the connected Codex CLI"),
    );
    assert!(
        cli.is_file() && executable.is_file(),
        "Codex ACP runtime is unavailable"
    );
    let temporary_root = tempfile::Builder::new()
        .prefix("sdable-codex-acp-live-")
        .tempdir()
        .unwrap();
    let root = temporary_root.path().to_path_buf();

    let config = codex_acp_launch_config(
        Path::new("node"),
        &cli,
        &executable,
        &manifest.join("../.runtime/sdable-mcp-host.mjs"),
        None,
    );
    let host = AcpHost::start(config).expect("Codex ACP host");
    let dynamic_tools = vec![agents::DynamicTool {
        effects: agents::ToolEffects::read_only(None),
        name: agents::ToolName::test("sdable_live_echo"),
        description: "Echo the supplied validation token through the Sdable ToolGateway."
            .to_string(),
        input_schema: serde_json::json!({
            "type": "object",
            "additionalProperties": false,
            "required": ["value"],
            "properties": { "value": { "type": "string" } }
        }),
        action_execution_id: None,
        handler: agents::tool_handler(|arguments| {
            Ok(serde_json::json!({ "echo": arguments["value"] }))
        }),
    }];
    let (_cancel_sender, cancel_receiver) = mpsc::channel();
    crate::agent_runtime::publish_turn_tools("codex-live", Arc::new(dynamic_tools.clone()));
    let output = host
    .run_turn(
        "codex-live",
        AgentTurnRequest {
                             image_offsets: &[],
            elicitation_handler: None,
            cwd: &root,
            prompt: "First publish a plan using your native update_plan tool with two steps: read the validation token and report it. Mark the first in progress. Then call sdable_live_echo once with value SDABLE_CODEX_ACP_OK. Update the plan so both steps are completed. Finally reply with exactly SDABLE_CODEX_ACP_OK. Do not read or write any files.",
            provider_title: Some("Sdable ACP live test"),
            provider_session_id: None,
            fork_before_turn_id: None,
            permission_mode: agents::AgentPermissionMode::default(),
            permission_handler: None,

            writable_roots: &[],
            model: Some("gpt-5.5"),
            reasoning_effort: None,
            service_tier: None,
            images: &[],
            cancel: cancel_receiver,
            dynamic_tools: &dynamic_tools,
        },
        &mut || Ok(()),
        &mut |_| {},
    );
    mcp_registry::clear("codex-live");
    let output = output.expect("real Codex ACP turn");
    assert!(
        output
            .assistant_message
            .trim()
            .ends_with("SDABLE_CODEX_ACP_OK")
    );
    let plan = output
        .parts
        .iter()
        .find_map(window)
        .expect("real ACP plan metadata");
    assert!(plan.closed, "Agent should report plan completed");
    let call = output
        .parts
        .iter()
        .find(|part| {
            part.kind == SessionMessagePartKind::ToolCall
                && part
                    .tool_name
                    .as_deref()
                    .is_some_and(|name| name.contains("sdable_live_echo"))
        })
        .expect("real MCP call");
    assert!(
        plan.tool_call_ids.contains(&call.id),
        "MCP belongs to observed plan window"
    );
    eprintln!(
        "PASS real ACP plan: session={:?}, entries={}, member calls={}",
        output.provider_session_id,
        plan.entries.len(),
        plan.tool_call_ids.len()
    );
    if let Ok(path) = std::env::var("SDABLE_PLAN_TEST_OUTPUT") {
        std::fs::write(path, serde_json::to_vec_pretty(&output.parts).unwrap()).unwrap();
    }
    drop(host);
    temporary_root.close().expect("Codex live cleanup");
}
