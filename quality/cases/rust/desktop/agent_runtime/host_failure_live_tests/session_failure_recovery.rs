#![cfg(test)]
use super::*;
use crate::control_plane::project_handle::ProjectHandle;
use sdable_core::error::ErrorScope;

#[test]
#[ignore = "requires installed Codex ACP, credentials and network; isolated synthetic storage only"]
#[expect(
    clippy::disallowed_methods,
    reason = "The isolated real Agent test owns and joins its finite watchdog thread."
)]
fn real_codex_observes_one_closed_storage_failure_and_explicit_recovery() {
    let executable = PathBuf::from(std::env::var_os("SDABLE_CODEX_EXECUTABLE").expect("Codex CLI"));
    let connector =
        PathBuf::from(std::env::var_os("SDABLE_CODEX_ACP_CONNECTOR").expect("Codex ACP"));
    let node =
        PathBuf::from(std::env::var_os("SDABLE_NODE_EXECUTABLE").unwrap_or_else(|| "node".into()));
    let bridge = Path::new(env!("CARGO_MANIFEST_DIR")).join("../.runtime/sdable-mcp-host.mjs");
    let root = tempfile::tempdir().unwrap();
    let diagnostics = live_diagnostics_root(root.path());
    crate::runtime_log::host_diagnostics::install(diagnostics.clone(), "closed-storage-live")
        .unwrap();
    let tap = write_mcp_tap(root.path(), &bridge, &diagnostics);
    let processes = Arc::new(AcpProcessOwners::default());
    let host = Arc::new(
        AcpHost::start_owned(
            codex_acp_launch_config(&node, &connector, &executable, &tap, None),
            processes.clone(),
        )
        .unwrap(),
    );
    let mut owner = LiveOwner {
        host: host.clone(),
        cancel: None,
        release: None,
        worker: None,
    };
    let project = sdable_core::ProjectId::from("isolated-storage-observation".to_owned());
    let handle = ProjectHandle::new(&project, 42usize);
    handle.close();
    let handle = Mutex::new(handle);
    let observed = Arc::new(Mutex::new(Vec::<(String, Value)>::new()));
    let output_observed = observed.clone();
    let tools = vec![agents::DynamicTool {
        effects: agents::ToolEffects::unknown(),
        name: agents::ToolName::test(TOOL),
        description: "Observe synthetic Host storage with first and second, then explicitly reopen with recover. Call each once in order.".into(),
        input_schema: json!({"type":"object","additionalProperties":false,"required":["mode"],"properties":{"mode":{"type":"string","enum":["first","second","recover"]}}}),
        action_execution_id: None,
        handler: agents::tool_handler(move |arguments| {
            let mode = arguments["mode"].as_str().ok_or("mode missing")?;
            let result = (|| -> Result<Value, ErrorInput> {
                let mut handle = handle.lock().map_err(|_| "test storage routing lock poisoned")?;
                if mode == "recover" { *handle = ProjectHandle::new(&project, 42); }
                let value = *handle.lock()?;
                Ok(json!({"value":value}))
            })().map_err(|error| ErrorScope::named("list_agent_events").capture(error));
            let response = serde_json::to_value(AppResponse::from_result(OutputLocale::EnUs, result.clone())).unwrap();
            output_observed.lock().unwrap().push((mode.to_owned(), response));
            result.map_err(ErrorInput::from)
        }),
    }];
    publish_turn_tools(NORMAL_SESSION, Arc::new(tools.clone()));
    let (cancel, receiver) = mpsc::channel();
    owner.cancel = Some(cancel.clone());
    let (done, finished) = mpsc::channel();
    let watchdog = thread::spawn(move || {
        if finished.recv_timeout(Duration::from_secs(120)).is_err() {
            let _ = cancel.send(());
        }
    });
    let result = host.run_turn(NORMAL_SESSION, AgentTurnRequest {
                                                                    image_offsets: &[],
        elicitation_handler: None,
        cwd: root.path(),
        prompt: "Run the synthetic storage observation protocol. Call sdable_live_host_boundary with mode first, then second, then recover, exactly once each and sequentially. The first two deliberately observe the same unavailable dependency; recover explicitly reopens it. Do not retry any call, do not use other tools or change files. After all three results, reply done.",
        provider_title: Some("Isolated storage failure and recovery"), provider_session_id: None,
        fork_before_turn_id: None, permission_mode: agents::AgentPermissionMode::default(),
        permission_handler: None, writable_roots: &[], model: None, reasoning_effort: Some("low"),
        service_tier: None, images: &[], cancel: receiver, dynamic_tools: &tools,
    }, &mut || Ok(()), &mut |_| {});
    let _ = done.send(());
    watchdog.join().unwrap();
    let calls = observed.lock().unwrap().clone();
    let wire_path = root.path().join("responses.jsonl");
    let wire_text = fs::read_to_string(&wire_path).unwrap_or_default();
    fs::write(diagnostics.join("responses.jsonl"), &wire_text).unwrap();
    fs::write(
        diagnostics.join("native-observations.json"),
        serde_json::to_vec_pretty(&calls).unwrap(),
    )
    .unwrap();
    println!(
        "Storage protocol returned: {}; modes: {:?}",
        result.is_ok(),
        calls.iter().map(|(mode, _)| mode).collect::<Vec<_>>()
    );
    let output = result.expect("real Codex completes the observation protocol");
    assert!(!output.interrupted);
    assert_eq!(
        calls
            .iter()
            .map(|(mode, _)| mode.as_str())
            .collect::<Vec<_>>(),
        ["first", "second", "recover"]
    );
    assert_eq!(calls[0].1["code"], 20514);
    assert_eq!(calls[1].1["code"], 20514);
    let identity = &calls[0].1["data"]["errorId"];
    assert!(identity.is_string());
    assert_eq!(&calls[1].1["data"]["errorId"], identity);
    assert_eq!(calls[2].1["code"], 0);
    assert_eq!(calls[2].1["data"]["value"], 42);
    let wire: Vec<Value> = fs::read_to_string(root.path().join("responses.jsonl"))
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(wire.len(), 3);
    for response in &wire[..2] {
        assert_eq!(response["isError"], true);
        assert_eq!(response["code"], 20514);
        assert_eq!(&response["errorId"], identity);
    }
    assert_eq!(wire[2]["isError"], false);
    let mut evidence = json!({
        "nativeObservations":calls, "mcpResponses":wire, "providerCompleted":true,
        "overallStatus":"incomplete", "cleanupStatus":"notExecuted"
    });
    let save_evidence = |value: &Value| {
        fs::write(
            diagnostics.join("protocol-observation.json"),
            serde_json::to_vec_pretty(value).unwrap(),
        )
        .unwrap();
        if let Some(path) = std::env::var_os("SDABLE_HOST_FAILURE_LIVE_EVIDENCE") {
            fs::write(path, serde_json::to_vec_pretty(value).unwrap()).unwrap();
        }
    };
    save_evidence(&evidence);
    let closing = processes.request_close(Duration::from_secs(15));
    evidence["cleanupStatus"] = json!(match &closing {
        Ok(outcome) if outcome.pending.is_empty() => "confirmed",
        Ok(_) => "unconfirmed",
        Err(_) => "failed",
    });
    save_evidence(&evidence);
    let closing = closing.unwrap();
    assert!(closing.pending.is_empty(), "{closing:?}");
    host.stop_session_runtime(NORMAL_SESSION).unwrap();
    mcp_registry::clear(NORMAL_SESSION);
    assert_eq!(processes.unsettled_count().unwrap(), 0);
    evidence["overallStatus"] = json!("passed");
    evidence["unsettledProcessOwners"] = json!(0);
    save_evidence(&evidence);
    println!(
        "PASS real Codex ACP/MCP: one closure errorId across two observations; explicit reopen succeeds; original process owners retired"
    );
}
