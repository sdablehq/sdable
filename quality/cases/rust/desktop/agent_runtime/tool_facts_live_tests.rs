#![cfg(test)]
use super::*;
use std::{fs, io::Read, time::Duration};

#[test]
#[ignore = "requires installed Codex ACP connector, credentials, and network access"]
fn codex_native_read_retains_observed_tool_facts() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let connector = PathBuf::from(
        std::env::var_os("SDABLE_CODEX_ACP_CONNECTOR")
            .expect("SDABLE_CODEX_ACP_CONNECTOR must point to the installed connector"),
    );
    let executable = PathBuf::from(
        std::env::var_os("SDABLE_CODEX_EXECUTABLE")
            .expect("SDABLE_CODEX_EXECUTABLE must point to the connected Codex CLI"),
    );
    assert!(
        connector.is_file() && executable.is_file(),
        "Codex ACP runtime is unavailable"
    );
    let root = tempfile::tempdir().expect("isolated Codex workspace");
    let mut entropy = [0u8; 16];
    fs::File::open("/dev/urandom")
        .expect("system random source")
        .read_exact(&mut entropy)
        .expect("random token");
    let token = entropy
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    let file = root.path().join("native-read-token.txt");
    fs::write(&file, format!("{token}\n")).expect("isolated read fixture");
    let mut config = codex_acp_launch_config(
        Path::new("node"),
        &connector,
        &executable,
        &manifest.join("../.runtime/sdable-mcp-host.mjs"),
        None,
    );
    config.mcp_launcher = None;
    let host = AcpHost::start(config).expect("Codex ACP host");
    let (cancel_sender, cancel_receiver) = mpsc::channel();
    let (finished_sender, finished_receiver) = mpsc::channel::<()>();
    let watchdog = std::thread::spawn(move || {
        if finished_receiver
            .recv_timeout(Duration::from_secs(120))
            .is_err()
        {
            let _ = cancel_sender.send(());
        }
    });
    let prompt = format!(
        "Read the existing file {} using your native read capability. Do not modify files or use MCP. Reply with only the file's token.",
        file.display()
    );
    let output = host.run_turn(
        "codex-native-read-tool-facts",
        AgentTurnRequest {
            image_offsets: &[],
            elicitation_handler: None,
            cwd: root.path(),
            prompt: &prompt,
            provider_title: Some("Sdable native read fact validation"),
            provider_session_id: None,
            fork_before_turn_id: None,
            permission_mode: agents::AgentPermissionMode::RequestApproval,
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
    let _ = finished_sender.send(());
    watchdog.join().expect("watchdog");
    let output = output.expect("real native read turn");
    assert!(
        output
            .parts
            .iter()
            .any(|part| part.kind == SessionMessagePartKind::Text && part.text.trim() == token),
        "Codex did not return the file token in a text Part"
    );
    let tools = output
        .parts
        .iter()
        .filter(|part| part.kind == SessionMessagePartKind::ToolCall)
        .collect::<Vec<_>>();
    assert!(
        !tools.is_empty(),
        "Codex returned the token without an observed ACP tool call"
    );
    assert!(
        tools.iter().any(|part| part
            .tool_data
            .as_ref()
            .is_some_and(|data| data.name.is_some()
                || data.kind.is_some()
                || data.content.is_some())),
        "ACP tool call did not retain any standard typed fact"
    );
    for part in &tools {
        let restored: sdable_core::session::SessionMessagePart =
            serde_json::from_str(&serde_json::to_string(part).unwrap()).unwrap();
        assert_eq!(&restored, *part);
        if part.tool_data.as_ref().and_then(|data| data.kind)
            == Some(sdable_core::session::SessionToolKind::Think)
        {
            assert_ne!(
                part.activity_kind,
                Some(sdable_core::session::SessionActivityKind::Thinking)
            );
        }
    }
    eprintln!(
        "Observed {} real ACP tool calls with typed data on {} calls",
        tools.len(),
        tools.iter().filter(|part| part.tool_data.is_some()).count()
    );
}
