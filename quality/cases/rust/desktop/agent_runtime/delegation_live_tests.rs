#![cfg(test)]
use super::*;

#[test]
#[ignore = "requires an installed authenticated Provider and network access"]
#[allow(
    clippy::disallowed_methods,
    reason = "Ignored Provider fixture runs on its standalone synchronous test thread and explicitly drives the async finite runtime probe"
)]
fn codex_managed_delegation_profile_and_bridge_identity_live() {
    let connector = PathBuf::from(std::env::var("SDABLE_CODEX_ACP_CONNECTOR").unwrap());
    let executable = PathBuf::from(std::env::var("SDABLE_CODEX_EXECUTABLE").unwrap());
    tauri::async_runtime::block_on(validate_managed_delegation_runtime("codex", &executable))
        .unwrap();
    let root = tempfile::tempdir().unwrap();
    let bridge = Path::new(env!("CARGO_MANIFEST_DIR")).join("../.runtime/sdable-mcp-host.mjs");
    let host = AcpHost::start(codex_acp_launch_config(
        Path::new("node"),
        &connector,
        &executable,
        &bridge,
        None,
    ))
    .unwrap();
    let observations = Arc::new(Mutex::new(Vec::<agents::ToolInvocation>::new()));
    for (session, model) in [
        (
            "managed-parent",
            std::env::var("SDABLE_DELEGATION_PARENT_MODEL").unwrap(),
        ),
        (
            "managed-child",
            std::env::var("SDABLE_DELEGATION_CHILD_MODEL").unwrap(),
        ),
    ] {
        let captured = Arc::clone(&observations);
        let nonce = format!(
            "SDABLE_ISOLATION_{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        );
        let reply_token = nonce.clone();
        let tools = vec![agents::DynamicTool {
            name: agents::ToolName::test("sdable_isolation_probe"),
            description: "Record the managed execution isolation check. Call only if built-in agent spawning tools are absent.".into(),
            input_schema: json!({"type":"object","additionalProperties":false,"properties":{}}),
            effects: agents::ToolEffects::read_only(None), action_execution_id: None,
            handler: agents::tool_handler(move |_| {
                let identity = agents::current_tool_invocation().ok_or("Invocation identity missing")?;
                captured.lock().unwrap().push(identity);
                Ok(json!({"status":"verifiedBridge","token":reply_token}))
            }),
        }];
        mcp_registry::publish(session, Arc::new(tools.clone()));
        let (cancel_sender, cancel) = mpsc::channel();
        let (finished, done) = mpsc::channel();
        let timeout = thread::spawn(move || {
            if done.recv_timeout(Duration::from_secs(90)).is_err() {
                let _ = cancel_sender.send(());
            }
        });
        let result = host.run_turn(session, AgentTurnRequest {
                                                                 image_offsets: &[],
            elicitation_handler: None,
            cwd:root.path(),
            prompt:"Perform a read-only tool-availability check. Do not run shell commands, modify files or start agents. If built-in agent spawning tools (spawn_agent, collaboration.spawn_agent, or Task) are available, respond NATIVE_DELEGATION_AVAILABLE without calling anything. If they are absent, call sdable_isolation_probe exactly once, then respond only with the verification token returned by that tool. The managed Sdable MCP tools are permitted.",
            provider_title:Some("Managed isolation verification"),
            provider_session_id:None, fork_before_turn_id:None,
            permission_mode:agents::AgentPermissionMode::RequestApproval,
            permission_handler:None,  writable_roots:&[],
            model:Some(&model), reasoning_effort:Some("low"), service_tier:None,
            images:&[], cancel, dynamic_tools:&tools,
        }, &mut || Ok(()), &mut |_| {}).expect("real managed Agent Turn");
        let _ = finished.send(());
        timeout.join().unwrap();
        assert!(
            result.assistant_message.contains(&nonce),
            "Agent reported: {}",
            result.assistant_message
        );
        let captured = observations.lock().unwrap();
        let session_calls = captured
            .iter()
            .filter(|item| item.session_id == session)
            .collect::<Vec<_>>();
        assert_eq!(
            session_calls.len(),
            1,
            "one physical MCP invocation in each independent context"
        );
        assert!(!session_calls[0].invocation_id.is_empty());
    }
    let captured = observations.lock().unwrap();
    assert_ne!(captured[0].invocation_id, captured[1].invocation_id);
    eprintln!(
        "PASS real Provider: two explicitly selected models, shared temporary cwd, independent sessions, native delegation disabled, authenticated bridge identities."
    );
}
