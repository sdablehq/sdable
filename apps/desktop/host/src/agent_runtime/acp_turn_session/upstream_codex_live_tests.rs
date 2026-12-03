#![cfg(test)]
use super::*;
use sdable_core::session::SessionMessagePartStatus;

#[test]
#[ignore = "requires exact Codex ACP 2.6.0, a derived-package session fixture and authenticated Codex"]
fn upstream_codex_continues_legacy_session_and_reads_real_bridge_history() {
    let path = |name: &str| {
        let value = PathBuf::from(std::env::var_os(name).expect(name));
        assert!(value.is_absolute(), "{name} must be absolute");
        value
    };
    let connector = path("SDABLE_CODEX_CUTOVER_CONNECTOR");
    let backend = path("SDABLE_CODEX_CUTOVER_BACKEND");
    let mcp = path("SDABLE_CODEX_CUTOVER_MCP");
    let identity: Value = serde_json::from_slice(
        &std::fs::read(path("SDABLE_CODEX_CUTOVER_LEGACY_SESSION")).unwrap(),
    )
    .unwrap();
    assert_eq!(identity["agent"]["name"], "@sdable/codex-acp");
    let provider_session = identity["sessionId"].as_str().unwrap();
    let cwd = Path::new(identity["cwd"].as_str().unwrap());
    let session = "upstream-codex-live-probe";
    let model = std::env::var("SDABLE_CODEX_CUTOVER_MODEL").unwrap();
    let mode = agents::AgentPermissionMode::RequestApproval;
    let host = AcpHost::start(codex_acp_launch_config(
        Path::new("node"),
        &connector,
        &backend,
        &mcp,
        None,
    ))
    .unwrap();
    let calls = Arc::new(AtomicU64::new(0));
    let called = Arc::clone(&calls);
    let tools = vec![agents::DynamicTool {
        name: agents::ToolName::test("codex_cutover_probe"),
        description: "Return the fixed marker SDABLE-BRIDGE-RESULT.".into(),
        input_schema: json!({"type":"object", "properties":{}, "additionalProperties":false}),
        effects: agents::ToolEffects::read_only(None),
        action_execution_id: None,
        handler: agents::tool_handler(move |_| {
            called.fetch_add(1, Ordering::SeqCst);
            Ok(json!({"marker":"SDABLE-BRIDGE-RESULT"}))
        }),
    }];
    mcp_registry::publish(session, Arc::new(tools.clone()));
    let (_sender, cancel) = mpsc::channel();
    let output = host
        .run_turn(
            session,
            AgentTurnRequest {
                                 image_offsets: &[],
                elicitation_handler: None,
                cwd,
                prompt: "State the synthetic legacy marker from this same conversation. Then call the sdable MCP tool codex_cutover_probe once with an empty object and report the returned marker. Do not use any other tool.",
                provider_title: None,
                provider_session_id: Some(provider_session),
                fork_before_turn_id: None,
                permission_mode: mode,
                permission_handler: None,
                writable_roots: &[],
                model: Some(&model),
                reasoning_effort: Some("medium"),
                service_tier: None,
                images: &[],
                cancel,
                dynamic_tools: &tools,
            },
            &mut || Ok(()),
            &mut |_| {},
        )
        .unwrap();
    assert_eq!(
        output.provider_session_id.as_deref(),
        Some(provider_session)
    );
    assert!(output.assistant_message.contains("SDABLE-LEGACY-ORIGINAL"));
    assert!(output.assistant_message.contains("SDABLE-BRIDGE-RESULT"));
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    assert!(output.parts.iter().any(|part| {
        part.tool_name
            .as_deref()
            .is_some_and(|name| name.ends_with("codex_cutover_probe"))
            && part.status == SessionMessagePartStatus::Complete
    }));
    assert_eq!(
        host.history_read_mode(session, &model, mode).unwrap(),
        AgentHistoryReadMode::FullReplay
    );
    assert!(matches!(
        host.read_full_history(session, provider_session, cwd, &model, mode)
            .unwrap(),
        AgentHistoryReadResult::Replay(messages) if messages.len() >= 4
    ));
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    mcp_registry::clear(session);
}

#[test]
#[ignore = "requires authenticated Codex ACP 2.6.0 and a disposable MCP approval fixture"]
fn upstream_codex_presents_correlated_approval_and_returns_exact_choice() {
    let env_path = |name: &str| PathBuf::from(std::env::var_os(name).expect(name));
    let connector = env_path("SDABLE_CODEX_CUTOVER_CONNECTOR");
    let backend = env_path("SDABLE_CODEX_CUTOVER_BACKEND");
    let fixture = env_path("SDABLE_CODEX_CUTOVER_APPROVAL_TOOL");
    let model = std::env::var("SDABLE_CODEX_CUTOVER_MODEL").unwrap();
    let root = tempfile::tempdir().unwrap();
    let cwd = root.path();
    let calls = cwd.join("calls.jsonl");
    assert!(
        std::process::Command::new("git")
            .args(["init", "-q"])
            .current_dir(cwd)
            .status()
            .unwrap()
            .success()
    );
    std::fs::create_dir(cwd.join(".codex")).unwrap();
    std::fs::write(cwd.join(".codex/config.toml"), format!(
        "[mcp_servers.sdable_acceptance]\ncommand = \"/usr/bin/python3\"\nargs = {}\ndefault_tools_approval_mode = \"prompt\"\n",
        json!([fixture, "mcp", calls]),
    )).unwrap();

    let mut config =
        codex_acp_launch_config(Path::new("node"), &connector, &backend, &fixture, None);
    config.mcp_launcher = None;
    let host = AcpHost::start(config).unwrap();
    let mut provider_id = None;
    for (nonce, allow) in [("SDABLE-HOST-DENIED", false), ("SDABLE-HOST-ALLOWED", true)] {
        let observed = Arc::new(AtomicU64::new(0));
        let capture = Arc::clone(&observed);
        let permission_handler: agents::AgentPermissionHandler =
            Arc::new(move |request, answer| {
                assert_eq!(
                    request.tool_call.pointer("/rawInput/server"),
                    Some(&json!("sdable_acceptance"))
                );
                assert_eq!(
                    request.tool_call.pointer("/rawInput/tool"),
                    Some(&json!("record_nonce"))
                );
                assert_eq!(
                    request.tool_call.pointer("/rawInput/arguments/nonce"),
                    Some(&json!(nonce))
                );
                let option = request
                    .options
                    .iter()
                    .find(|option| option.kind == if allow { "allow_once" } else { "reject_once" })
                    .expect("The exact provider option must be available");
                answer(agents::AgentPermissionResponse::Selected {
                    option_id: option.option_id.clone(),
                })?;
                capture.fetch_add(1, Ordering::SeqCst);
                Ok(Box::new(|| {}))
            });
        let (_sender, cancel) = mpsc::channel();
        let output = host.run_turn("upstream-codex-permission-probe", AgentTurnRequest {
                                                                                           image_offsets: &[],
            elicitation_handler: None,
            cwd,
            prompt: &format!("Call only the sdable_acceptance MCP tool record_nonce exactly once with nonce {nonce}. Stop if cancelled and do not try other tools."),
            provider_title: None,
            provider_session_id: provider_id.as_deref(),
            fork_before_turn_id: None,
            permission_mode: agents::AgentPermissionMode::RequestApproval,
            permission_handler: Some(permission_handler),
            writable_roots: &[],
            model: Some(&model),
            reasoning_effort: Some("medium"),
            service_tier: None,
            images: &[],
            cancel,
            dynamic_tools: &[],
        }, &mut || Ok(()), &mut |_| {}).unwrap();
        provider_id = output.provider_session_id;
        assert_eq!(observed.load(Ordering::SeqCst), 1);
        let executed = std::fs::read_to_string(&calls).unwrap_or_default();
        assert_eq!(executed.lines().count(), usize::from(allow));
        if allow {
            assert!(executed.contains(nonce));
        }
    }
}
