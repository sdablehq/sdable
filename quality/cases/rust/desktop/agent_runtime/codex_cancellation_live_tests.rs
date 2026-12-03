#![cfg(test)]
use super::*;
use sdable_core::session::SessionMessagePartStatus;

#[test]
#[ignore = "requires authenticated Codex, the official ACP connector, and SDABLE_AGENT_TIMING=1"]
fn upstream_codex_traces_cancellation_of_an_active_turn() {
    assert_eq!(std::env::var("SDABLE_AGENT_TIMING").as_deref(), Ok("1"));
    let path = |name: &str| PathBuf::from(std::env::var_os(name).expect(name));
    let root = tempfile::tempdir().unwrap();
    let source = std::fs::read_to_string(path("SDABLE_CODEX_CUTOVER_CONNECTOR")).unwrap();
    let receive = "        this.recordTurnCompleted(serverNotification.params);";
    assert_eq!(
        source.matches(receive).count(),
        1,
        "connector trace anchor moved"
    );
    let observed = root.path().join("observed-connector.mjs");
    let trace = r#"        if (serverNotification.params.turn.status === "interrupted") {
          const {threadId, turn} = serverNotification.params;
          process.stderr.write("SDABLE_ACP_CANCEL " + JSON.stringify({phase:"connectorNativeTerminalRead", timestampUnixMs:Date.now(), providerSessionId:threadId, providerTurnId:turn.id, status:"interrupted", processId:process.pid}) + "\n");
        }
"#;
    std::fs::write(
        &observed,
        source.replacen(receive, &format!("{trace}{receive}"), 1),
    )
    .unwrap();

    crate::runtime_log::host_diagnostics::install(
        root.path().join("diagnostics"),
        "codex-cancellation-live-probe",
    )
    .unwrap();
    let host = AcpHost::start(codex_acp_launch_config(
        Path::new("node"),
        &observed,
        &path("SDABLE_CODEX_CUTOVER_BACKEND"),
        &path("SDABLE_CODEX_CUTOVER_MCP"),
        None,
    ))
    .unwrap();
    let model = std::env::var("SDABLE_CODEX_CUTOVER_MODEL").unwrap();
    let cancel_during_tool = std::env::var("SDABLE_CODEX_CANCEL_DURING_TOOL").as_deref() == Ok("1");
    let prompt = if cancel_during_tool {
        "Use your shell tool to run /bin/sleep 12 in the current directory. Then reply DONE."
    } else {
        "Write 300 numbered nature observations. Start immediately and do not use any tools."
    };
    let (send_cancel, cancel) = mpsc::channel();
    let mut sent = false;
    let result = host.run_turn(
        "upstream-codex-cancellation-probe",
        AgentTurnRequest {
            image_offsets: &[],
            elicitation_handler: None,
            cwd: root.path(),
            prompt,
            provider_title: None,
            provider_session_id: None,
            fork_before_turn_id: None,
            permission_mode: agents::AgentPermissionMode::ApproveForMe,
            permission_handler: None,
            writable_roots: &[],
            model: Some(&model),
            reasoning_effort: Some("high"),
            service_tier: None,
            images: &[],
            cancel,
            dynamic_tools: &[],
        },
        &mut || Ok(()),
        &mut |snapshot| {
            let reached_trigger = if cancel_during_tool {
                snapshot.parts.iter().any(|part| {
                    part.kind == sdable_core::session::SessionMessagePartKind::ToolCall
                        && part.status == SessionMessagePartStatus::Running
                })
            } else {
                !snapshot.assistant_text().is_empty()
            };
            if !sent && reached_trigger {
                send_cancel.send(()).unwrap();
                sent = true;
            }
        },
    );
    let deadline = Instant::now() + Duration::from_secs(2);
    let records = loop {
        let batch = crate::runtime_log::host_diagnostics::read(None);
        let records: Vec<Value> = batch
            .content
            .lines()
            .filter_map(|line| serde_json::from_str::<Value>(line).ok())
            .filter(|record| {
                record["kind"] == "agentTiming" && record["data"]["event"] == "acpCancel"
            })
            .collect();
        if result.is_err()
            || records
                .iter()
                .any(|record| record["data"]["phase"] == "bridgeResponseWritten")
            || Instant::now() >= deadline
        {
            break records;
        }
        thread::sleep(Duration::from_millis(10));
    };
    for record in &records {
        eprintln!("SDABLE_ACP_CANCEL_HOST {record}");
    }
    assert!(sent, "probe did not reach its cancellation trigger");
    assert!(
        records
            .iter()
            .any(|record| record["data"]["phase"] == "hostCancelSent")
    );
    match result {
        Ok(output) => {
            assert!(output.interrupted, "turn ended without cancellation");
            for phase in [
                "nativeTerminalObserved",
                "connectorNativeTerminalRead",
                "connectorResponseRead",
                "bridgeResponseWritten",
                "hostResponseRead",
                "hostPromptResponseHandled",
            ] {
                assert!(
                    records
                        .iter()
                        .any(|record| record["data"]["phase"] == phase),
                    "missing cancellation trace for {phase}"
                );
            }
        }
        Err(failure) => {
            eprintln!("Cancellation probe result: {}", failure.message);
            assert!(failure.outcome_unknown && failure.message.contains("cancellation timed out"));
        }
    }
}
