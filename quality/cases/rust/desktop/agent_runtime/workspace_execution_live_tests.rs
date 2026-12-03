#![cfg(test)]
use super::*;

#[test]
#[ignore = "requires connected Codex credentials and network access"]
fn codex_workspace_edit_pause_and_continue_without_write_grants() {
    let connector =
        PathBuf::from(std::env::var_os("SDABLE_CODEX_ACP_CONNECTOR").expect("connector"));
    let executable = PathBuf::from(std::env::var_os("SDABLE_CODEX_EXECUTABLE").expect("Codex"));
    let root = tempfile::tempdir().unwrap();
    let config = codex_acp_launch_config(
        Path::new("node"),
        &connector,
        &executable,
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../.runtime/sdable-mcp-host.mjs"),
        None,
    );
    let host = AcpHost::start(config).unwrap();
    let (cancel_tx, cancel) = mpsc::channel();
    let tick = root.path().join("tick.txt");
    let observed = tick.clone();
    let monitor = thread::spawn(move || {
        let deadline = Instant::now() + Duration::from_secs(90);
        while !observed.exists() && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(50));
        }
        let started = observed.exists();
        let _ = cancel_tx.send(());
        started
    });
    let request = |prompt, cancel| AgentTurnRequest {
        image_offsets: &[],
        elicitation_handler: None,
        cwd: root.path(),
        prompt,
        provider_title: Some("Workspace pause proof"),
        provider_session_id: None,
        fork_before_turn_id: None,
        permission_mode: agents::AgentPermissionMode::RequestApproval,
        permission_handler: Some(Arc::new(|_, respond| {
            respond(agents::AgentPermissionResponse::Cancelled)?;
            Ok(Box::new(|| {}))
        })),

        writable_roots: &[],
        model: None,
        reasoning_effort: None,
        service_tier: None,
        images: &[],
        cancel,
        dynamic_tools: &[],
    };
    let first = host.run_turn("workspace-proof", request(
        "In this temporary workspace, use your terminal tool to run this foreground command exactly: python3 -c 'import time,pathlib; p=pathlib.Path(\"tick.txt\"); [(p.write_text(str(i)),time.sleep(0.1)) for i in range(600)]'. Do not background it. The user will pause the command. Do not touch files outside this workspace.", cancel,
    ), &mut || Ok(()), &mut |_| {}).expect("cancelled real Turn");
    assert!(
        monitor.join().unwrap(),
        "Agent must actually write inside the workspace"
    );
    assert!(first.interrupted, "Pause must be confirmed by the Provider");
    let at_pause = std::fs::read_to_string(&tick).unwrap();
    thread::sleep(Duration::from_secs(1));
    assert_eq!(
        std::fs::read_to_string(&tick).unwrap(),
        at_pause,
        "writer continued after pause confirmation"
    );
    let (_sender, cancel) = mpsc::channel();
    let resumed = host.run_turn("workspace-proof", request(
        "Continue: write the exact text RESUMED to resumed.txt in this workspace using your file or terminal tool, then reply RESUMED. No permission restoration or Change execution request is needed.", cancel,
    ), &mut || Ok(()), &mut |_| {}).expect("Human continuation");
    assert!(!resumed.interrupted);
    assert_eq!(
        std::fs::read_to_string(root.path().join("resumed.txt"))
            .unwrap()
            .trim(),
        "RESUMED"
    );
    host.close_session("workspace-proof").unwrap();
}
