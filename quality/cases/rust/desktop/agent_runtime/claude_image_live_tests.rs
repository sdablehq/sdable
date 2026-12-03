#![cfg(test)]
use super::*;
use sdable_core::session_context::AgentInput;

#[test]
#[ignore = "requires installed Claude Code ACP connector, credentials, and network access"]
fn real_claude_image_input_submits_through_the_host_content_block_path() {
    let executable = PathBuf::from(
        std::env::var_os("SDABLE_CLAUDE_EXECUTABLE").expect("SDABLE_CLAUDE_EXECUTABLE"),
    );
    let connector = PathBuf::from(
        std::env::var_os("SDABLE_CLAUDE_ACP_CONNECTOR").expect("SDABLE_CLAUDE_ACP_CONNECTOR"),
    );
    let root = tempfile::tempdir().expect("isolated Claude image workspace");
    let bridge = Path::new(env!("CARGO_MANIFEST_DIR")).join("../.runtime/sdable-mcp-host.mjs");
    let api_key = std::env::var("ANTHROPIC_API_KEY").ok();
    let mut config = claude_acp_launch_config(
        Path::new("node"),
        &connector,
        &executable,
        root.path(),
        &bridge,
        api_key.as_deref(),
    );
    config.mcp_launcher = None;
    for name in [
        "CLAUDECODE",
        "CLAUDE_CODE_ENTRYPOINT",
        "CLAUDE_CODE_SESSION_ID",
        "CLAUDE_CODE_CHILD_SESSION",
    ] {
        config.removed_environment.insert(name.to_string());
    }
    let model = std::env::var("SDABLE_CLAUDE_MODEL").unwrap_or_else(|_| "opus".to_string());
    let images = vec!["data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAEAAAABACAIAAAAlC+aJAAAAb0lEQVR4nO3PAQkAAAyEwO9feoshgnABdLep8QUNyPEFDcjxBQ3I8QUNyPEFDcjxBQ3I8QUNyPEFDcjxBQ3I8QUNyPEFDcjxBQ3I8QUNyPEFDcjxBQ3I8QUNyPEFDcjxBQ3I8QUNyPEFDcjxBQ3IPanc8OLDQitxAAAAAElFTkSuQmCC".to_owned()];
    let body = "What is the dominant color of the attached image? Reply with only the lowercase English color name. Do not use tools.";
    let display = AgentInputDisplay {
        kind: SessionEventKind::UserMessage,
        source: sdable_core::session::SessionMessageSource::Composer,
        display_text: None,
        image_count: images.len(),
        image_offsets: Vec::new(),
        human_input: None,
    };
    let prompt = PreparedAgentInput::new(
        AgentInput {
            instructions: "Answer the Human's image question without tools.".into(),
            context: json!({"smoke":"synthetic-claude-image"}),
            user_message: body.into(),
        },
        AgentInputBinding {
            session_id: "claude-image-smoke".into(),
            turn_id: "claude-image-smoke-turn".into(),
            user_event_id: "user:claude-image-smoke".into(),
        },
        display,
    )
    .unwrap();
    let host = AcpHost::start(config).expect("Claude ACP host");
    let (cancel_sender, cancel) = mpsc::channel();
    let (finished_sender, finished_receiver) = mpsc::channel::<()>();
    let watchdog = thread::spawn(move || {
        if finished_receiver
            .recv_timeout(Duration::from_secs(180))
            .is_err()
        {
            let _ = cancel_sender.send(());
        }
    });
    let result = host.run_turn(
        "claude-image-smoke",
        AgentTurnRequest {
            elicitation_handler: None,
            cwd: root.path(),
            prompt: &prompt,
            provider_title: Some("Synthetic Claude image smoke"),
            provider_session_id: None,
            fork_before_turn_id: None,
            permission_mode: agents::AgentPermissionMode::RequestApproval,
            permission_handler: Some(Arc::new(|_, respond| {
                respond(agents::AgentPermissionResponse::Cancelled)?;
                Ok(Box::new(|| {}))
            })),
            writable_roots: &[],
            model: Some(&model),
            reasoning_effort: None,
            service_tier: None,
            images: &images,
            image_offsets: &[],
            cancel,
            dynamic_tools: &[],
        },
        &mut || Ok(()),
        &mut |_| {},
    );
    let _ = finished_sender.send(());
    watchdog.join().unwrap();
    let result = result.expect("real Claude image Turn");
    assert!(!result.interrupted);
    assert_eq!(
        result
            .assistant_message
            .trim()
            .trim_end_matches('.')
            .to_lowercase(),
        "red"
    );
}
