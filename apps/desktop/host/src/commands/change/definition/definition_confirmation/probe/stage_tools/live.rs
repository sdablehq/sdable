use super::*;
use std::{collections::BTreeSet, path::PathBuf, thread, time::Duration};

pub(super) fn run(
    state: &RegistryState,
    node: &Path,
    workspace: &Path,
    parent: &AgentSession,
    parent_tools: &agent_turn_tools::TurnTools,
    child: &AgentSession,
    child_tools: &agent_turn_tools::TurnTools,
) {
    let model = std::env::var("SDABLE_SESSION_FEATURES_LIVE_MODEL")
        .expect("SDABLE_SESSION_FEATURES_LIVE_MODEL is required");
    assert!(!model.trim().is_empty());
    prepare_codex(state, node);
    for (role, session, assembled) in [
        ("parent", parent, parent_tools),
        ("delegated", child, child_tools),
    ] {
        let observed = Arc::new(Mutex::new(Vec::<Value>::new()));
        let mut tools = assembled.tools.clone();
        let catalog = tools
            .iter_mut()
            .find(|tool| tool.name.as_str() == agents::SdableTool::ListCapabilities.as_str())
            .unwrap();
        let original = Arc::clone(&catalog.handler);
        let calls = Arc::clone(&observed);
        catalog.handler = Arc::new(move |args| {
            let invocation = agents::current_tool_invocation();
            let result = original(args);
            calls.lock().unwrap().push(json!({"invocation":invocation.map(|item| json!({"sessionId":item.session_id,"invocationId":item.invocation_id})),"result":result.as_ref().ok()}));
            result
        });
        let expected: BTreeSet<_> = tools
            .iter()
            .filter(|tool| tool.name.as_str() != agents::SdableTool::ListCapabilities.as_str())
            .map(|tool| tool.name.to_string())
            .collect();
        agent_runtime::publish_turn_tools(session.id.as_str(), Arc::new(tools.clone()));
        let (cancel_sender, cancel) = mpsc::channel();
        let (finished, done) = mpsc::channel();
        let watchdog = thread::spawn(move || {
            if done.recv_timeout(Duration::from_secs(180)).is_err() {
                let _ = cancel_sender.send(());
            }
        });
        let work = state.sessions.begin_turn_work(session.id.as_str()).unwrap();
        let result = work.run_turn_with_rework("codex", agents::AgentTurnRequest {
                                                                                     image_offsets: &[],
            elicitation_handler: None,
            cwd: workspace,
            prompt: "Call sdable_list_capabilities exactly once with empty arguments. Do not call other tools, run commands, write files, or start agents. Then stop.",
            provider_title: Some("Session feature observation"), provider_session_id: None,
            fork_before_turn_id: None, permission_mode: agents::AgentPermissionMode::RequestApproval,
            permission_handler: None, writable_roots: &[], model: Some(&model), reasoning_effort: Some("low"),
            service_tier: None, images: &[], cancel, dynamic_tools: &tools,
        }, None, |_| {});
        let _ = finished.send(());
        watchdog.join().unwrap();
        agent_runtime::publish_turn_tools(session.id.as_str(), Arc::new(Vec::new()));
        assert!(result.is_ok(), "real Codex ACP turn failed");
        let calls = observed.lock().unwrap();
        assert_eq!(
            calls.len(),
            1,
            "catalog must be called once through authenticated MCP"
        );
        assert_eq!(calls[0]["invocation"]["sessionId"], session.id.as_str());
        assert!(
            calls[0]["invocation"]["invocationId"]
                .as_str()
                .is_some_and(|id| !id.is_empty())
        );
        assert_eq!(calls[0]["result"]["isError"], false);
        let entries = calls[0]["result"]["data"]["capabilities"]
            .as_array()
            .unwrap();
        let actual: BTreeSet<_> = entries
            .iter()
            .map(|entry| entry["id"].as_str().unwrap().to_owned())
            .collect();
        assert_eq!(entries.len(), actual.len());
        assert_eq!(actual, expected);
        print_record(
            "session_features_live_catalog",
            json!({"role":role,"sessionId":session.id,"invocationAndResult":calls[0],"registeredTools":tools.iter().map(|tool| tool.name.to_string()).collect::<Vec<_>>(),"limits":"Real Codex ACP and MCP; no native window; reviewer not exercised"}),
        );
    }
}

pub(super) fn prepare_codex(state: &RegistryState, node: &Path) {
    let executable = PathBuf::from(
        std::env::var_os("SDABLE_CODEX_EXECUTABLE").expect("SDABLE_CODEX_EXECUTABLE is required"),
    );
    let connector = PathBuf::from(
        std::env::var_os("SDABLE_CODEX_ACP_CONNECTOR")
            .expect("SDABLE_CODEX_ACP_CONNECTOR is required"),
    );
    assert!(executable.is_file() && connector.is_file());
    let bridge = PathBuf::from(
        std::env::var_os("SDABLE_TEST_RESOURCES").expect("SDABLE_TEST_RESOURCES is required"),
    )
    .join("sdable-mcp-host.mjs");
    assert!(bridge.is_file());
    let generation = state.sessions.preparation_generation("codex").unwrap();
    state
        .sessions
        .prepare_at_generation(
            "codex",
            generation,
            &executable,
            None,
            Some(node),
            Some(&connector),
            Some(&bridge),
            None,
        )
        .unwrap();
}

pub(super) fn request_ready(
    state: &RegistryState,
    node: &Path,
    workspace: &Path,
    worker: &AgentSession,
    worker_turn: &sdable_core::session::TurnId,
    ready: &agents::DynamicTool,
    arguments: Value,
) -> Value {
    prepare_codex(state, node);
    let observed = Arc::new(Mutex::new(Vec::<Value>::new()));
    let calls = Arc::clone(&observed);
    let mut tool = ready.clone();
    let original = Arc::clone(&tool.handler);
    tool.handler = Arc::new(move |args| {
        let invocation = agents::current_tool_invocation();
        let result = original(args);
        calls.lock().unwrap().push(json!({
            "invocation": invocation.map(|value| json!({"sessionId":value.session_id,"invocationId":value.invocation_id})),
            "result": result.as_ref().ok(),
        }));
        result
    });
    let tools = vec![tool];
    let surface = agent_runtime::capabilities::TurnSurface::assemble(
        &agent_runtime::capabilities::for_session(worker),
        worker_turn,
        tools.iter().map(|tool| tool.name.to_string()),
        agent_runtime::capabilities::execution_boundary(workspace, &[]),
        agents::AgentPermissionMode::RequestApproval,
    );
    agent_runtime::publish_turn_surface_with_delivery(
        worker.id.as_str(),
        Some(Arc::new(surface)),
        Arc::new(tools.clone()),
        None,
        None,
    );
    let prompt = format!(
        "This is an isolated Ready transport test. The fixture setup has prepared its material; the supplied work report describes test input only. Call sdable_submit_ready_request exactly once with these arguments, then stop. Do not call other tools, run commands, write files, or start agents. Arguments: {}",
        arguments,
    );
    let (cancel_sender, cancel) = mpsc::channel();
    let (finished, done) = mpsc::channel();
    let watchdog = thread::spawn(move || {
        if done.recv_timeout(Duration::from_secs(180)).is_err() {
            let _ = cancel_sender.send(());
        }
    });
    let work = state.sessions.begin_turn_work(worker.id.as_str()).unwrap();
    let model = std::env::var("SDABLE_TEST_AGENT_MODEL").ok();
    let output = work.run_turn_with_rework(
        "codex",
        agents::AgentTurnRequest {
            image_offsets: &[],
            elicitation_handler: None,
            cwd: workspace,
            prompt: &prompt,
            provider_title: Some("Ready handoff transport observation"),
            provider_session_id: None,
            fork_before_turn_id: None,
            permission_mode: agents::AgentPermissionMode::RequestApproval,
            permission_handler: Some(Arc::new(|_, respond| {
                respond(agents::AgentPermissionResponse::Cancelled)?;
                Ok(Box::new(|| {}))
            })),
            writable_roots: &[],
            model: model.as_deref(),
            reasoning_effort: None,
            service_tier: None,
            images: &[],
            cancel,
            dynamic_tools: &tools,
        },
        None,
        |_| {},
    );
    let _ = finished.send(());
    watchdog.join().unwrap();
    agent_runtime::publish_turn_tools(worker.id.as_str(), Arc::new(Vec::new()));
    let output = output.expect("real Ready MCP Turn");
    assert!(!output.interrupted);
    let calls = observed.lock().unwrap();
    assert_eq!(
        calls.len(),
        1,
        "the Agent must submit once through authenticated MCP: {}",
        output.assistant_message
    );
    assert_eq!(calls[0]["invocation"]["sessionId"], worker.id.as_str());
    assert!(
        calls[0]["invocation"]["invocationId"]
            .as_str()
            .is_some_and(|value| !value.is_empty())
    );
    assert_eq!(calls[0]["result"]["isError"], false, "{}", calls[0]);
    print_record(
        "ready_live_mcp",
        json!({
            "authenticatedSubmissionCount": calls.len(), "status": calls[0]["result"]["data"]["status"],
            "limits": "Real Codex ACP and Ready MCP; Host fixture owns terminal persistence, Reviewer is controlled, no native window or vendor review verdict",
        }),
    );
    calls[0]["result"]["data"].clone()
}
