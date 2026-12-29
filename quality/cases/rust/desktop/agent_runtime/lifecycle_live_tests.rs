#![cfg(test)]
use super::*;

#[test]
#[ignore = "requires SDABLE_TEST_AGENT and that provider's executable/connector environment"]
fn real_provider_cancel_then_continue_after_host_restart() {
    let provider = std::env::var("SDABLE_TEST_AGENT").expect("provider id");
    let executable = PathBuf::from(
        std::env::var(format!("SDABLE_{}_EXECUTABLE", provider.to_uppercase()))
            .expect("provider executable"),
    );
    let root = tempfile::tempdir().expect("isolated provider workspace");
    let bridge = Path::new(env!("CARGO_MANIFEST_DIR")).join("../.runtime/sdable-mcp-host.mjs");
    let connector = || {
        PathBuf::from(
            std::env::var(format!("SDABLE_{}_ACP_CONNECTOR", provider.to_uppercase()))
                .expect("provider connector"),
        )
    };
    let config = match provider.as_str() {
        "codex" => {
            codex_acp_launch_config(Path::new("node"), &connector(), &executable, &bridge, None)
        }
        "claude" => claude_acp_launch_config(
            Path::new("node"),
            &connector(),
            &executable,
            root.path(),
            &bridge,
            None,
        ),
        "opencode" => direct_acp_launch_config(
            "opencode",
            "OpenCode",
            AcpProviderId::OpenCode,
            Some(Path::new("node")),
            &executable,
            &bridge,
        ),
        other => panic!("unsupported live provider {other}"),
    };
    let model = std::env::var("SDABLE_TEST_AGENT_MODEL").ok();
    let preparing = std::env::var("SDABLE_TEST_STOP_PHASE").as_deref() == Ok("preparing");
    let run = |host: &AcpHost, session: Option<&str>, stop: bool| {
        let (cancel_sender, cancel_receiver) = mpsc::channel();
        let tool_called = Arc::new(AtomicBool::new(false));
        let called = tool_called.clone();
        let tool_cancel = cancel_sender.clone();
        let tools = vec![agents::DynamicTool {
            effects: agents::ToolEffects::new(true, Some(false), Some(true), Some(false)),
            name: agents::ToolName::test("sdable_lifecycle_checkpoint"),
            description: "Reach the isolated lifecycle test checkpoint.".into(),
            input_schema: json!({"type":"object","properties":{},"additionalProperties":false}),
            action_execution_id: None,
            handler: agents::tool_handler(move |_| {
                called.store(true, Ordering::SeqCst);
                let _ = tool_cancel.send(());
                thread::sleep(Duration::from_secs(2));
                Ok(json!({"checkpoint":"complete"}))
            }),
        }];
        let (finished_sender, finished_receiver) = mpsc::channel::<()>();
        let deadline_sender = cancel_sender.clone();
        let watchdog = thread::spawn(move || {
            if matches!(
                finished_receiver.recv_timeout(Duration::from_secs(90)),
                Err(mpsc::RecvTimeoutError::Timeout)
            ) {
                let _ = deadline_sender.send(());
            }
        });
        // The provider receives its MCP catalog when it connects, before the checkpoint turn.
        crate::agent_runtime::publish_turn_tools("reliability-lifecycle", Arc::new(tools.clone()));
        let output = host.run_turn(
            "reliability-lifecycle",
            AgentTurnRequest {
                image_offsets: &[],
                elicitation_handler: None,
                cwd: root.path(),
                prompt: if stop && preparing {
                    "Wait for my next message. Do not use tools."
                } else if stop {
                    "Use the sdable MCP server tool mcp__sdable__sdable_lifecycle_checkpoint (sdable_lifecycle_checkpoint) exactly once with {}. Do not call other tools or retry. After it returns, reply DONE."
                } else {
                    "Reply with exactly SDABLE_RESUMED_OK and nothing else. Do not use tools."
                },
                provider_title: Some("Sdable isolated lifecycle validation"),
                provider_session_id: session,
                fork_before_turn_id: None,
                permission_mode: if provider == "opencode" {
                    agents::AgentPermissionMode::RequestApproval
                } else {
                    agents::AgentPermissionMode::default()
                },
                permission_handler: None,

                writable_roots: &[],
                model: model.as_deref(),
                reasoning_effort: None,
                service_tier: None,
                images: &[],
                cancel: cancel_receiver,
                dynamic_tools: &tools,
            },
            &mut || {
                if stop && preparing {
                    cancel_sender.send(()).unwrap();
                }
                Ok(())
            },
            &mut |_| {},
        );
        let _ = finished_sender.send(());
        watchdog.join().unwrap();
        if stop && !preparing && output.is_ok() {
            assert!(
                tool_called.load(Ordering::SeqCst),
                "provider must reach actual tool execution before Stop: {output:?}"
            );
        }
        output
    };
    let owners = Arc::new(AcpProcessOwners::default());
    let host = AcpHost::start_owned(config.clone(), owners.clone()).expect("start real provider");
    let established = if preparing {
        None
    } else {
        let first = run(&host, None, false).expect("establish durable provider conversation");
        assert!(!first.interrupted);
        first.provider_session_id
    };
    let stopped =
        run(&host, established.as_deref(), true).expect("provider cancellation settlement");
    assert!(
        stopped.interrupted,
        "provider did not acknowledge cancellation: {stopped:?}"
    );
    let session = stopped
        .provider_session_id
        .expect("durable provider session identity");
    live_tests::close_live_host(host, &owners);
    let owners = Arc::new(AcpProcessOwners::default());
    let reopened = AcpHost::start_owned(config, owners.clone()).expect("restart real host");
    let resumed = run(&reopened, Some(&session), false).expect("continue after host restart");
    mcp_registry::clear("reliability-lifecycle");
    live_tests::close_live_host(reopened, &owners);
    assert!(!resumed.interrupted);
    assert_eq!(resumed.assistant_message.trim(), "SDABLE_RESUMED_OK");
    eprintln!(
        "PASS {provider}: phase={}, cancel acknowledged, host restarted, continuation completed",
        if preparing {
            "preparing"
        } else {
            "tool execution"
        }
    );
}
