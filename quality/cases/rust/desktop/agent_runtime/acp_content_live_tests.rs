#![cfg(test)]
use super::*;
use sdable_core::session::{SessionMessagePartKind, SessionToolContent};

#[test]
#[ignore = "requires installed Codex ACP connector, credentials, and network access"]
fn real_codex_generated_image_uses_standard_tool_content() {
    let executable = PathBuf::from(
        std::env::var_os("SDABLE_CODEX_EXECUTABLE").expect("SDABLE_CODEX_EXECUTABLE"),
    );
    let connector = PathBuf::from(
        std::env::var_os("SDABLE_CODEX_ACP_CONNECTOR").expect("SDABLE_CODEX_ACP_CONNECTOR"),
    );
    let root = tempfile::tempdir().expect("isolated content workspace");
    let bridge = Path::new(env!("CARGO_MANIFEST_DIR")).join("../.runtime/sdable-mcp-host.mjs");
    let mut config =
        codex_acp_launch_config(Path::new("node"), &connector, &executable, &bridge, None);
    config.mcp_launcher = None;
    let model =
        std::env::var("SDABLE_HISTORY_MODEL").unwrap_or_else(|_| config.default_model.clone());
    let host = AcpHost::start(config).expect("Codex ACP host");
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
    let body = "Use the image generation tool to generate a simple solid red square image and return the generated image. Do not use other tools.";
    let result = host.run_turn(
        "content-block-live",
        AgentTurnRequest {
            image_offsets: &[],
            elicitation_handler: None,
            cwd: root.path(),
            prompt: body,
            provider_title: Some("Synthetic standard content smoke"),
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
            images: &[],
            cancel,
            dynamic_tools: &[],
        },
        &mut || Ok(()),
        &mut |_| {},
    );
    let _ = finished_sender.send(());
    watchdog.join().unwrap();
    let result = result.expect("real Codex image generation Turn");
    assert!(!result.interrupted);
    let image = result
        .parts
        .iter()
        .filter(|part| part.kind == SessionMessagePartKind::ToolCall)
        .filter_map(|part| part.tool_data.as_ref()?.content.as_ref())
        .flatten()
        .find_map(|content| match content {
            SessionToolContent::Image { source } => Some(source.clone()),
            _ => None,
        })
        .expect("generated image must be projected as standard tool content");
    assert!(image.starts_with("data:image/"));
    eprintln!(
        "Content block smoke: reply {:?}; image bytes {}; parts {}",
        result.assistant_message,
        image.len(),
        result.parts.len()
    );
    if let Some(path) = std::env::var_os("SDABLE_CONTENT_BLOCK_EVIDENCE") {
        let evidence = json!({
            "providerSessionId": result.provider_session_id,
            "reply": result.assistant_message,
            "imagePrefix": image.chars().take(48).collect::<String>(),
            "imageBytes": image.len(),
            "parts": result.parts.iter().map(|part| json!({
                "id": part.id,
                "kind": part.kind,
                "toolName": part.tool_name,
                "contentTypes": part.tool_data.as_ref().and_then(|data| data.content.as_ref()).map(|content| content.iter().map(|item| match item {
                    SessionToolContent::Text { .. } => "text",
                    SessionToolContent::Diff { .. } => "diff",
                    SessionToolContent::Image { .. } => "image",
                    SessionToolContent::Audio => "audio",
                    SessionToolContent::ResourceLink { .. } => "resourceLink",
                    SessionToolContent::Resource { .. } => "resource",
                }).collect::<Vec<_>>())
            })).collect::<Vec<_>>()
        });
        std::fs::write(path, serde_json::to_vec_pretty(&evidence).unwrap())
            .expect("content block evidence");
    }
}
