#![cfg(test)]
#[cfg(unix)]
use super::*;
#[cfg(unix)]
use std::time::SystemTime;

#[test]
#[ignore = "requires installed Codex credentials and network access"]
fn codex_official_acp_completes_a_real_turn() {
    let output = codex_live_turn();
    let final_answers: Vec<_> = output
        .parts
        .iter()
        .filter(|part| {
            part.kind == SessionMessagePartKind::Text
                && part.message_phase
                    == Some(sdable_core::session::SessionMessagePhase::FinalAnswer)
        })
        .map(|part| part.text.trim())
        .collect();
    assert_eq!(final_answers, vec!["SDABLE_CODEX_ACP_OK"]);
}

#[test]
#[ignore = "requires the exact installed upstream Codex connector and authenticated backend"]
fn codex_upstream_acp_completes_a_real_turn() {
    let output = codex_live_turn();
    assert!(output.assistant_message.contains("SDABLE_CODEX_ACP_OK"));
}

fn codex_live_turn() -> agents::AgentTurnOutput {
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
    let model = std::env::var("SDABLE_TEST_AGENT_MODEL").ok();
    let observed_calls = Arc::new(Mutex::new(Vec::new()));
    let handler_calls = Arc::clone(&observed_calls);
    let dynamic_tools = vec![agents::DynamicTool {
        effects: agents::ToolEffects::new(true, Some(false), Some(true), Some(false)),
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
        handler: agents::tool_handler(move |arguments| {
            handler_calls.lock().unwrap().push(arguments.clone());
            Ok(serde_json::json!({ "echo": arguments["value"] }))
        }),
    }];
    crate::agent_runtime::publish_turn_tools("codex-live", Arc::new(dynamic_tools.clone()));
    let (_cancel_sender, cancel_receiver) = mpsc::channel();
    let output = host
        .run_turn(
            "codex-live",
            AgentTurnRequest {
                                 image_offsets: &[],
                elicitation_handler: None,
                cwd: &root,
                prompt: "Call sdable_live_echo once with value SDABLE_CODEX_ACP_OK, then reply with exactly SDABLE_CODEX_ACP_OK and nothing else.",
                provider_title: Some("Sdable ACP live test"),
                provider_session_id: None,
                fork_before_turn_id: None,
                permission_mode: agents::AgentPermissionMode::default(),
                permission_handler: None,

                writable_roots: &[],
                model: model.as_deref(),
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
    assert_eq!(
        *observed_calls.lock().unwrap(),
        vec![serde_json::json!({ "value": "SDABLE_CODEX_ACP_OK" })],
        "the advertised tool must run exactly once through the Session registry"
    );
    assert!(
        !output.interrupted,
        "the real Codex Turn must finish normally"
    );
    let observed_tools: Vec<_> = output
        .parts
        .iter()
        .filter(|part| part.kind == SessionMessagePartKind::ToolCall)
        .collect();
    assert!(
        observed_tools
            .iter()
            .any(|part| part
                .tool_data
                .as_ref()
                .is_some_and(|data| data.name.is_some()
                    || data.kind.is_some()
                    || data.content.is_some())),
        "real Codex ACP tool facts were not retained"
    );
    assert!(
        observed_tools
            .iter()
            .all(|part| part.tool_data.as_ref().and_then(|data| data.kind)
                != Some(sdable_core::session::SessionToolKind::Think)
                || part.activity_kind != Some(sdable_core::session::SessionActivityKind::Thinking))
    );
    let reviews: Vec<_> = output
        .parts
        .iter()
        .filter(|p| p.tool_name.as_deref() == Some("Guardian Review"))
        .collect();
    for review in &reviews {
        assert_eq!(
            review.activity_kind,
            Some(sdable_core::session::SessionActivityKind::ApprovalReview)
        );
    }
    eprintln!(
        "Live activity mapping: {} automatic reviews, {} reasoning parts",
        reviews.len(),
        output
            .parts
            .iter()
            .filter(|p| p.kind == SessionMessagePartKind::Reasoning)
            .count()
    );
    drop(host);
    temporary_root.close().expect("Codex live cleanup");
    output
}

#[cfg(unix)]
fn close_claude_live_connections(controller: &SessionController, scene: &str) {
    let started = Instant::now();
    let closed = controller.request_close_agent_connections(Duration::from_secs(30));
    let remaining = controller.connection_work_count().expect("owner readback");
    eprintln!(
        "{}",
        json!({
            "scene": scene,
            "normalCloseSucceeded": closed.is_ok(),
            "pendingCount": closed.as_ref().ok().map(|outcome| outcome.pending.len()),
            "remainingConnections": remaining,
            "elapsedMs": started.elapsed().as_millis(),
            "basis": "sameControllerOwners",
        })
    );
    let closed = closed.expect("original Claude owners must close normally without force or retry");
    assert!(closed.pending.is_empty(), "Claude close remains pending");
    assert!(
        closed.recovery.is_empty(),
        "normal close must not mask recovery"
    );
    assert_eq!(remaining, 0, "original Claude owners must fully settle");
}

#[cfg(unix)]
#[test]
#[ignore = "requires installed Claude Code credentials and network access"]
fn claude_official_acp_discovers_models_without_a_prompt() {
    let cli = PathBuf::from(
        std::env::var_os("SDABLE_CLAUDE_ACP_CONNECTOR")
            .expect("SDABLE_CLAUDE_ACP_CONNECTOR must point to the downloaded connector entry"),
    );
    assert!(cli.is_file(), "Claude ACP runtime is unavailable");
    let executable = PathBuf::from(
        std::env::var_os("SDABLE_CLAUDE_EXECUTABLE")
            .expect("SDABLE_CLAUDE_EXECUTABLE must point to the connected Claude Code CLI"),
    );
    assert!(executable.is_file(), "Claude Code CLI is unavailable");
    let temporary_root = tempfile::Builder::new()
        .prefix("sdable-claude-catalog-live-")
        .tempdir()
        .unwrap();
    let root = temporary_root.path().to_path_buf();

    let controller = SessionController::default();
    for run in 1..=3 {
        assert_eq!(controller.connection_work_count().unwrap(), 0);
        let models = controller.discover_claude_models_with_budget(
            Path::new("node"),
            &cli,
            &executable,
            &root,
            None,
            agents::ModelDiscoveryBudget::default(),
        );
        close_claude_live_connections(&controller, "claudeDiscovery");
        let models = models.expect("real Claude ACP catalog discovery");
        assert!(!models.is_empty(), "Claude catalog must contain a model");
        assert!(controller.runtime.acp.lock().unwrap().is_empty());
        assert!(controller.active_turn_sessions().unwrap().is_empty());
        eprintln!(
            "{}",
            json!({
                "scene": "claudeDiscovery", "run": run, "modelCount": models.len(),
                "boundary": "catalogOnlyNoConversationBindingOrPromptCall",
                "limitations": "未采集完整协议流量或逐进程身份；未证明原生 App 退出",
            })
        );
        controller.resume_connection_admission();
    }
    let config = claude_acp_launch_config(
        Path::new("node"),
        &cli,
        &executable,
        &root,
        &root.join("unused-sdable-mcp-host.mjs"),
        None,
    );
    let server = AcpServer::start_discovery(
        &config,
        &config.default_model,
        agents::AgentPermissionMode::default(),
        agents::ModelDiscoveryBudget::default(),
        &controller.runtime.owners,
    )
    .expect("real Claude initialize-only control");
    assert!(server.sdable_session_id.is_empty());
    let process = Arc::clone(&server.process);
    drop(server);
    close_claude_live_connections(&controller, "claudeInitializeOnly");
    assert!(
        process.is_settled(),
        "initialize-only original owner must settle"
    );
    assert!(controller.runtime.acp.lock().unwrap().is_empty());
    assert!(controller.active_turn_sessions().unwrap().is_empty());
    eprintln!(
        "{}",
        json!({
            "scene": "claudeInitializeOnly", "ownerSettled": process.is_settled(),
            "boundary": "initializeOnlyNoCatalogOrPromptCall",
            "limitations": "关闭依据为原 owner 完成态；未读取私有 Child、资源和 reader 分项事实",
        })
    );
    temporary_root.close().expect("Claude catalog live cleanup");
}

#[cfg(unix)]
#[test]
#[ignore = "requires installed Claude Code credentials and network access"]
fn claude_official_acp_completes_a_real_turn() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let cli = PathBuf::from(
        std::env::var_os("SDABLE_CLAUDE_ACP_CONNECTOR")
            .expect("SDABLE_CLAUDE_ACP_CONNECTOR must point to the downloaded connector entry"),
    );
    assert!(cli.is_file(), "Claude ACP runtime is unavailable");
    let executable = PathBuf::from(
        std::env::var_os("SDABLE_CLAUDE_EXECUTABLE")
            .expect("SDABLE_CLAUDE_EXECUTABLE must point to the connected Claude Code CLI"),
    );
    assert!(executable.is_file(), "Claude Code CLI is unavailable");
    let temporary_root = tempfile::Builder::new()
        .prefix("sdable-claude-acp-live-")
        .tempdir()
        .unwrap();
    let root = temporary_root.path().to_path_buf();
    let config = claude_acp_launch_config(
        Path::new("node"),
        &cli,
        &executable,
        &root,
        &manifest.join("../.runtime/sdable-mcp-host.mjs"),
        None,
    );
    let controller = SessionController::default();
    let host = AcpHost::start_owned(config, Arc::clone(&controller.runtime.owners))
        .expect("Claude ACP host");
    let (_cancel_sender, cancel_receiver) = mpsc::channel();
    let output = host.run_turn(
        "claude-live",
        AgentTurnRequest {
            image_offsets: &[],
            elicitation_handler: None,
            cwd: &root,
            prompt: "Reply with exactly SDABLE_CLAUDE_ACP_OK and nothing else.",
            provider_title: Some("Sdable ACP live test"),
            provider_session_id: None,
            fork_before_turn_id: None,
            permission_mode: agents::AgentPermissionMode::default(),
            permission_handler: None,

            writable_roots: &[],
            model: None,
            reasoning_effort: None,
            service_tier: None,
            images: &[],
            cancel: cancel_receiver,
            dynamic_tools: &[],
        },
        &mut || Ok(()),
        &mut |_| {},
    );
    let process = host
        .servers
        .lock()
        .unwrap()
        .get("claude-live")
        .map(|server| Arc::clone(&server.process));
    close_claude_live_connections(&controller, "claudeRealTurn");
    host.release_closed_sessions(&["claude-live".to_owned()])
        .expect("release the settled real Turn indexes");
    assert!(host.servers.lock().unwrap().is_empty());
    assert!(host.sessions.lock().unwrap().is_empty());
    let output = output.expect("real Claude ACP turn");
    assert_eq!(output.assistant_message.trim(), "SDABLE_CLAUDE_ACP_OK");
    let process = process.expect("real Turn must have an original process owner");
    assert!(process.is_settled(), "real Turn original owner must settle");
    eprintln!(
        "{}",
        json!({
            "scene": "claudeRealTurn", "replyMatched": true, "ownerSettled": process.is_settled(),
            "limitations": "真实 ACP 对话及同 owner 关闭；未证明原生 App 退出或逐资源身份",
        })
    );
    drop(host);
    temporary_root.close().expect("Claude live cleanup");
}

#[cfg(unix)]
#[test]
#[ignore = "requires installed Cursor credentials and network access"]
fn cursor_official_acp_completes_a_real_turn() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let executable = PathBuf::from(
        std::env::var_os("SDABLE_CURSOR_EXECUTABLE")
            .expect("SDABLE_CURSOR_EXECUTABLE must point to the official Cursor Agent executable"),
    );
    assert!(executable.is_file(), "Cursor ACP runtime is unavailable");
    let temporary_root = tempfile::Builder::new()
        .prefix("sdable-cursor-acp-live-")
        .tempdir()
        .unwrap();
    let root = temporary_root.path().to_path_buf();

    let config = direct_acp_launch_config(
        "cursor",
        "Cursor",
        AcpProviderId::Cursor,
        Some(Path::new("node")),
        &executable,
        &manifest.join("../.runtime/sdable-mcp-host.mjs"),
    );
    let host = AcpHost::start(config).expect("Cursor ACP host");
    let (_cancel_sender, cancel_receiver) = mpsc::channel();
    let output = host
        .run_turn(
            "cursor-live",
            AgentTurnRequest {
                image_offsets: &[],
                elicitation_handler: None,
                cwd: &root,
                prompt: "Reply with exactly SDABLE_CURSOR_ACP_OK and nothing else.",
                provider_title: Some("Sdable ACP live test"),
                provider_session_id: None,
                fork_before_turn_id: None,
                permission_mode: agents::AgentPermissionMode::RequestApproval,
                permission_handler: None,

                writable_roots: &[],
                model: Some("auto"),
                reasoning_effort: None,
                service_tier: None,
                images: &[],
                cancel: cancel_receiver,
                dynamic_tools: &[],
            },
            &mut || Ok(()),
            &mut |_| {},
        )
        .expect("real Cursor ACP turn");
    assert_eq!(output.assistant_message.trim(), "SDABLE_CURSOR_ACP_OK");
    drop(host);
    temporary_root.close().expect("Cursor live cleanup");
}

#[cfg(unix)]
#[test]
#[ignore = "requires installed OpenCode credentials and network access"]
fn opencode_official_acp_completes_a_real_turn() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let executable = PathBuf::from(
        std::env::var_os("SDABLE_OPENCODE_EXECUTABLE")
            .expect("SDABLE_OPENCODE_EXECUTABLE must point to the connected OpenCode CLI"),
    );
    let model = std::env::var("SDABLE_OPENCODE_MODEL")
        .expect("SDABLE_OPENCODE_MODEL must name a model returned by `opencode models`");
    assert!(executable.is_file(), "OpenCode ACP runtime is unavailable");
    let temporary_root = tempfile::Builder::new()
        .prefix("sdable-opencode-acp-live-")
        .tempdir()
        .unwrap();
    let root = temporary_root.path().to_path_buf();

    let config = direct_acp_launch_config(
        "opencode",
        "OpenCode",
        AcpProviderId::OpenCode,
        Some(Path::new("node")),
        &executable,
        &manifest.join("../.runtime/sdable-mcp-host.mjs"),
    );
    let host = AcpHost::start(config).expect("OpenCode ACP host");
    let (_cancel_sender, cancel_receiver) = mpsc::channel();
    let output = host
        .run_turn(
            "opencode-live",
            AgentTurnRequest {
                image_offsets: &[],
                elicitation_handler: None,
                cwd: &root,
                prompt: "Reply with exactly SDABLE_OPENCODE_ACP_OK and nothing else.",
                provider_title: Some("Sdable ACP live test"),
                provider_session_id: None,
                fork_before_turn_id: None,
                permission_mode: agents::AgentPermissionMode::RequestApproval,
                permission_handler: None,

                writable_roots: &[],
                model: Some(&model),
                reasoning_effort: None,
                service_tier: None,
                images: &[],
                cancel: cancel_receiver,
                dynamic_tools: &[],
            },
            &mut || Ok(()),
            &mut |_| {},
        )
        .expect("real OpenCode ACP turn");
    assert_eq!(output.assistant_message.trim(), "SDABLE_OPENCODE_ACP_OK");
    drop(host);
    temporary_root.close().expect("OpenCode live cleanup");
}

#[cfg(unix)]
#[test]
#[ignore = "requires installed Codex credentials and network access"]
fn codex_official_acp_reads_bound_context_material() {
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
    let token = format!(
        "SDABLE_CONTEXT_{}",
        SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    );
    let expected = format!("{token}_ALPHA {token}_BETA");
    let mut documents: Vec<_> = (0..118).map(|i| json!({"kind":"spec","key":format!("noise-{i:03}"),"path":"","content":format!("irrelevant {i}")})).collect();
    documents
        .push(json!({"kind":"spec","key":"alpha","path":"","content":format!("{token}_ALPHA")}));
    documents.push(json!({"kind":"spec","key":"beta","path":"","content":format!("{token}_BETA")}));
    let facts: sdable_core::session_context::SessionContextEnvelope = serde_json::from_value(json!({
        "schemaVersion": sdable_core::session_context::SESSION_CONTEXT_SCHEMA_VERSION, "lifecycle": [], "currentStage": null, "currentTask": "Read the material", "sessionSpace": "specs",
        "projectId": "project:live-context", "workspace": root,
        "change": null, "attempt": null, "semanticDocuments": documents,
        "evidence": [], "evidenceBindings": [], "candidates": []
    })).unwrap();
    let assembly = sdable_core::agent_context::AgentContextAssembly::new(&facts).unwrap();
    let prompt = "Use sdable_read_context_batch to discover the current catalog, then read both materials whose source keys are alpha and beta together. Reply with exactly their original contents in alpha beta order separated by one space. Do not read files or irrelevant material bodies.";
    let calls = Arc::new(AtomicU64::new(0));
    let observed = calls.clone();
    let index_calls = Arc::new(AtomicU64::new(0));
    let observed_index = index_calls.clone();
    let dynamic_tools = vec![crate::commands::agent_context::batch_context_tool(
        move |request| {
            let result = assembly
                .read_batch(&request)
                .map_err(sdable_core::error::ErrorInput::message)?;
            if matches!(
                &request,
                sdable_core::agent_context::BatchContextRequest::Index { .. }
            ) {
                observed_index.fetch_add(1, Ordering::SeqCst);
            }
            if let sdable_core::agent_context::BatchContextRequest::Materials { requests, .. } =
                &request
            {
                assert_eq!(
                    requests.len(),
                    2,
                    "Agent must batch both selected materials"
                );
                observed.fetch_add(1, Ordering::SeqCst);
            }
            Ok(result)
        },
    )];
    crate::agent_runtime::publish_turn_tools("codex-context-live", Arc::new(dynamic_tools.clone()));
    let (_cancel_sender, cancel_receiver) = mpsc::channel();
    let output = host.run_turn(
        "codex-context-live",
        AgentTurnRequest {
            image_offsets: &[],
            elicitation_handler: None,
            cwd: &root,
            prompt,
            provider_title: Some("Sdable ACP live test"),
            provider_session_id: None,
            fork_before_turn_id: None,
            permission_mode: agents::AgentPermissionMode::default(),
            permission_handler: None,

            writable_roots: &[],
            model: None,
            reasoning_effort: None,
            service_tier: None,
            images: &[],
            cancel: cancel_receiver,
            dynamic_tools: &dynamic_tools,
        },
        &mut || Ok(()),
        &mut |_| {},
    );
    mcp_registry::clear("codex-context-live");
    let output = output.expect("real Codex ACP turn");
    assert!(
        output.assistant_message.trim().ends_with(&expected),
        "Expected {expected:?}; actual {:?}; index calls={}, material calls={}",
        output.assistant_message,
        index_calls.load(Ordering::SeqCst),
        calls.load(Ordering::SeqCst)
    );
    assert!(
        calls.load(Ordering::SeqCst) >= 1,
        "Agent must read through the actual batch MCP tool"
    );
    assert!(index_calls.load(Ordering::SeqCst) >= 1);
    eprintln!(
        "Live batch retrieval: index calls={}, material calls={}, requested materials=2",
        index_calls.load(Ordering::SeqCst),
        calls.load(Ordering::SeqCst)
    );
    drop(host);
    temporary_root.close().expect("Codex live cleanup");
}

#[test]
#[ignore = "requires installed Codex credentials and network access"]
fn codex_official_acp_observes_and_operates_preview() {
    real_agent_operates_preview("codex");
}

#[test]
#[ignore = "requires installed Claude Code credentials, network access and staged Preview browser"]
fn claude_official_acp_observes_and_operates_preview() {
    real_agent_operates_preview("claude");
}

fn real_agent_operates_preview(provider: &str) {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let cli = PathBuf::from(
        std::env::var_os(if provider == "claude" {
            "SDABLE_CLAUDE_ACP_CONNECTOR"
        } else {
            "SDABLE_CODEX_ACP_CONNECTOR"
        })
        .expect("SDABLE_CODEX_ACP_CONNECTOR must point to the downloaded connector entry"),
    );
    let executable = PathBuf::from(
        std::env::var_os(if provider == "claude" {
            "SDABLE_CLAUDE_EXECUTABLE"
        } else {
            "SDABLE_CODEX_EXECUTABLE"
        })
        .expect("SDABLE_CODEX_EXECUTABLE must point to the connected Codex CLI"),
    );
    assert!(
        cli.is_file() && executable.is_file(),
        "Preview ACP runtime is unavailable"
    );
    let temporary_root = tempfile::tempdir().expect("Preview Agent fixture");
    let root = temporary_root.path().to_path_buf();
    let config = if provider == "claude" {
        claude_acp_launch_config(
            Path::new("node"),
            &cli,
            &executable,
            &root,
            &manifest.join("../.runtime/sdable-mcp-host.mjs"),
            None,
        )
    } else {
        codex_acp_launch_config(
            Path::new("node"),
            &cli,
            &executable,
            &manifest.join("../.runtime/sdable-mcp-host.mjs"),
            None,
        )
    };
    let host = AcpHost::start(config).expect("Preview ACP host");
    let workers = crate::preview_browser::BrowserWorkers::default();
    let binding = crate::preview_provider::tests::binding(&root, "agent-browser");
    let run_directory = root.join("preview-runtime/attempts").join(format!(
        "{}::{}",
        binding.attempt_id.as_str(),
        binding.service_id.as_str()
    ));
    let resource_scope = crate::resource_owner::ResourceScope {
        record_path: run_directory.join("resource-owner.json"),
        run_directory,
        workspace: binding.worktree_path.clone(),
        project_id: binding.project_id.as_str().into(),
        attempt_id: binding.attempt_id.as_str().into(),
        service_id: binding.service_id.as_str().into(),
        runtime_revision: binding.runtime_revision,
        orchestration_directory: None,
        run_generation: Some("agent-browser-live".into()),
    };
    crate::resource_owner::prepare(resource_scope.clone()).unwrap();
    let capture = manifest.join("../.runtime/preview-capture");
    let image_path = root.join("initial.png");
    let endpoint = r#"data:text/html,<html><body><h1>Preview%20validation</h1><button%20onclick="document.querySelector('output').textContent='SDABLE_CLICK_VERIFIED'">Verify</button><output>Not%20clicked</output></body></html>"#;
    workers
        .call(
            &capture,
            Path::new("node"),
            &binding,
            &resource_scope,
            &root,
            endpoint,
            json!({"kind":"observe","outputPath":image_path}),
        )
        .unwrap();
    let observed = Arc::new(AtomicBool::new(false));
    let clicked = Arc::new(AtomicBool::new(false));
    let dynamic_tools: Vec<_> = crate::preview_browser::tools()
        .into_iter()
        .map(|tool| {
            let workers = workers.clone();
            let binding = binding.clone();
            let resource_scope = resource_scope.clone();
            let capture = capture.clone();
            let root = root.clone();
            let name = tool.name.clone();
            let observed = observed.clone();
            let clicked = clicked.clone();
            agents::DynamicTool {
                effects: agents::ToolEffects::unknown(),
                name: agents::ToolName::preview_browser(&tool.name).unwrap(),
                description: tool.description,
                input_schema: tool.input_schema,
                action_execution_id: None,
                handler: agents::tool_handler(move |arguments| {
                    let result = workers.call(
                        &capture,
                        Path::new("node"),
                        &binding,
                        &resource_scope,
                        &root,
                        endpoint,
                        json!({"kind":"tool","name":name,"arguments":arguments}),
                    )?;
                    if name == "browser_take_screenshot" {
                        if !result["content"].as_array().is_some_and(|items| {
                            items.iter().any(|item| {
                                item["type"] == "image"
                                    && item["data"].as_str().is_some_and(|s| s.len() > 100)
                            })
                        }) {
                            return Err("missing actual screenshot content".into());
                        }
                        observed.store(true, Ordering::SeqCst);
                    }
                    if name == "browser_click" {
                        clicked.store(true, Ordering::SeqCst);
                    }
                    agents::ToolOutcome::from_mcp(result)
                }),
            }
        })
        .collect();
    crate::agent_runtime::publish_turn_tools(provider, Arc::new(dynamic_tools.clone()));
    let (cancel_sender, cancel_receiver) = mpsc::channel();
    let (finished_sender, finished_receiver) = mpsc::channel::<()>();
    thread::spawn(move || {
        if matches!(
            finished_receiver.recv_timeout(Duration::from_secs(180)),
            Err(mpsc::RecvTimeoutError::Timeout)
        ) {
            let _ = cancel_sender.send(());
        }
    });
    let output = host
        .run_turn(
            provider,
            AgentTurnRequest {
                                 image_offsets: &[],
                elicitation_handler: None,
                cwd: &root,
                prompt: "Use browser_take_screenshot to observe this Preview. Click its Verify button with browser_click. Take another screenshot and read the resulting output. Reply only with the exact output text. Use only the supplied browser tools; do not navigate away or execute code.",
                provider_title: Some("Sdable ACP live test"),
                provider_session_id: None,
                fork_before_turn_id: None,
                permission_mode: agents::AgentPermissionMode::default(),
                permission_handler: None,

                writable_roots: &[],
                model: None,
                reasoning_effort: None,
                service_tier: None,
                images: &[],
                cancel: cancel_receiver,
                dynamic_tools: &dynamic_tools,
            },
            &mut || Ok(()),
            &mut |_| {},
        );
    mcp_registry::clear(provider);
    let _ = finished_sender.send(());
    let output = output.expect("real Preview ACP turn");
    assert_eq!(
        output.assistant_message.trim().lines().last().unwrap(),
        "SDABLE_CLICK_VERIFIED"
    );
    assert!(observed.load(Ordering::SeqCst));
    assert!(clicked.load(Ordering::SeqCst));
    let state = workers.call(&capture, Path::new("node"), &binding, &resource_scope, &root, endpoint,
        json!({"kind":"tool","name":"browser_evaluate","arguments":{"function":"() => document.querySelector('output').textContent"}})).unwrap();
    assert!(state.to_string().contains("SDABLE_CLICK_VERIFIED"));
    let instance = sdable_core::runtime_instance::ServiceRuntimeRef::new(
        binding.attempt_id.clone(),
        binding.service_id.clone(),
    );
    assert!(workers.close_instance(&instance, true).unwrap());
    assert!(
        crate::resource_owner::close_helpers(
            &resource_scope,
            crate::resource_owner::CloseMode::Explicit,
        )
        .unwrap()
    );
    assert!(
        crate::resource_owner::stop(
            &resource_scope.ticket(),
            crate::resource_owner::CloseMode::Explicit,
        )
        .unwrap()
    );
    drop(host);
    temporary_root
        .close()
        .expect("Preview Agent fixture cleanup");
}

#[cfg(unix)]
#[test]
#[ignore = "requires installed Codex credentials and network access"]
fn codex_official_acp_empty_reply_and_continuation() {
    let cli = PathBuf::from(std::env::var_os("SDABLE_CODEX_ACP_CONNECTOR").unwrap());
    let executable = PathBuf::from(std::env::var_os("SDABLE_CODEX_EXECUTABLE").unwrap());
    let root = tempfile::tempdir().unwrap();
    let bridge = Path::new(env!("CARGO_MANIFEST_DIR")).join("../.runtime/sdable-mcp-host.mjs");
    let host = AcpHost::start(codex_acp_launch_config(
        Path::new("node"),
        &cli,
        &executable,
        &bridge,
        None,
    ))
    .unwrap();
    for (prompt, expected) in [
        (
            "我测试一下userMessage的内容渲染，你不用输出什么信息。请直接结束，不要回复任何文字，也不要使用工具。",
            "",
        ),
        (
            "Reply exactly SDABLE_EMPTY_RECOVERED. Do not use tools.",
            "SDABLE_EMPTY_RECOVERED",
        ),
    ] {
        let (_sender, cancel) = mpsc::channel();
        let output = host
            .run_turn(
                "empty-live",
                AgentTurnRequest {
                    image_offsets: &[],
                    elicitation_handler: None,
                    cwd: root.path(),
                    prompt,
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
                &mut || Ok(()),
                &mut |_| {},
            )
            .unwrap();
        assert!(!output.interrupted);
        assert!(output.provider_session_id.is_some());
        assert_eq!(output.assistant_message.trim(), expected);
    }
}
