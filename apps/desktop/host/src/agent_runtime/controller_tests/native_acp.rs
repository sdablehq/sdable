#![cfg(test)]
use super::*;
use std::{thread, time::Duration as StdDuration};

struct NativeHost {
    supervisor: AgentRuntimeSupervisor,
    directory: tempfile::TempDir,
}

impl Drop for NativeHost {
    fn drop(&mut self) {
        self.supervisor.invalidate("opencode", || {});
    }
}

fn prepare_host() -> NativeHost {
    let temporary_root = tempfile::Builder::new()
        .prefix("sdable-native-acp-host-")
        .tempdir()
        .unwrap();
    let root = temporary_root.path();

    let cli = root.join("fake-native-acp.mjs");
    fs::write(&cli, include_str!("fixtures/native-acp.mjs")).expect("fake native ACP server");
    make_executable(&cli);
    let supervisor = AgentRuntimeSupervisor::default();
    let node = Path::new("node");
    supervisor
        .prepare(
            "opencode",
            &cli,
            None,
            Some(node),
            None,
            Some(&root.join("mcp-host.mjs")),
            None,
        )
        .expect("OpenCode preparation");
    NativeHost {
        supervisor,
        directory: temporary_root,
    }
}

fn request<'a>(cwd: &'a Path, prompt: &'a str, cancel: mpsc::Receiver<()>) -> AgentTurnRequest<'a> {
    AgentTurnRequest {
        image_offsets: &[],
        cwd,
        prompt,
        cancel,
        permission_mode: agents::AgentPermissionMode::RequestApproval,
        model: Some("opencode/test"),
        provider_title: None,
        provider_session_id: None,
        fork_before_turn_id: None,
        permission_handler: None,
        elicitation_handler: None,
        writable_roots: &[],
        reasoning_effort: None,
        service_tier: None,
        images: &[],
        dynamic_tools: &[],
    }
}

#[test]
fn streams_committed_text_and_cancels_unhandled_permission() {
    let host = prepare_host();
    let root = host.directory.path();
    let (_cancel_sender, cancel_receiver) = mpsc::channel();
    let mut deltas = Vec::new();
    let mut dispatched = false;
    let output = host
        .supervisor
        .run_turn(
            "session-opencode",
            "opencode",
            request(root, "Say hello", cancel_receiver),
            || {
                dispatched = true;
                Ok(())
            },
            |snapshot| deltas.push(snapshot.assistant_text()),
        )
        .expect("OpenCode turn");
    assert_eq!(output.assistant_message, "Hello from OpenCode");
    assert_eq!(output.provider_session_id.as_deref(), Some("acp-1"));
    assert!(!output.interrupted);
    assert!(
        dispatched,
        "dispatch is durably acknowledged after transport write"
    );
    assert!(deltas.iter().any(|delta| delta == "Hello from "));
    assert!(
        deltas
            .last()
            .is_some_and(|delta| delta == "Hello from OpenCode")
    );
    let permission = fs::read_to_string(root.join("permission-log.json")).expect("permission log");
    assert!(
        permission.contains("cancelled"),
        "unhandled permission must be cancelled: {permission}"
    );
}

#[test]
fn returns_distinct_selected_permission_options() {
    let host = prepare_host();
    let root = host.directory.path();
    let (_approval_cancel, approval_receiver) = mpsc::channel();
    let approval_update_seen = Arc::new((std::sync::Mutex::new(false), std::sync::Condvar::new()));
    let handler_update_seen = Arc::clone(&approval_update_seen);
    host.supervisor
        .run_turn(
            "session-opencode-approved",
            "opencode",
            AgentTurnRequest {
                image_offsets: &[],
                permission_handler: Some(Arc::new(move |request, respond| {
                    request.validate()?;
                    let tool_call_id = request
                        .tool_call
                        .get("toolCallId")
                        .and_then(Value::as_str)
                        .unwrap();
                    let option_id = if tool_call_id == "tool-2" {
                        "allow-session"
                    } else {
                        "allow-once"
                    }
                    .to_string();
                    let update_seen = Arc::clone(&handler_update_seen);
                    thread::spawn(move || {
                        let (seen, changed) = &*update_seen;
                        drop(
                            changed
                                .wait_timeout_while(
                                    seen.lock().unwrap(),
                                    StdDuration::from_millis(200),
                                    |seen| !*seen,
                                )
                                .unwrap(),
                        );
                        respond(agents::AgentPermissionResponse::Selected { option_id })
                            .expect("response after notification");
                    });
                    Ok(Box::new(|| {}))
                })),
                ..request(root, "Say hello with approval", approval_receiver)
            },
            || Ok(()),
            |_| {
                let (seen, changed) = &*approval_update_seen;
                *seen.lock().unwrap() = true;
                changed.notify_all();
            },
        )
        .expect("Human-approved OpenCode turn");
    let permission = fs::read_to_string(root.join("permission-log.json")).expect("permission log");
    assert!(
        permission.contains("allow-once") && permission.contains("allow-session"),
        "same-turn permissions must preserve distinct option IDs: {permission}"
    );
}

#[test]
fn stop_cancels_pending_permission() {
    let host = prepare_host();
    let root = host.directory.path();
    let stop_cancelled_permission = Arc::new(AtomicBool::new(false));
    let stop_cancelled_flag = Arc::clone(&stop_cancelled_permission);
    let (cancel_sender, cancel_receiver) = mpsc::channel();
    let cancelled = host
        .supervisor
        .run_turn(
            "session-opencode-cancel",
            "opencode",
            AgentTurnRequest {
                image_offsets: &[],
                permission_handler: Some(Arc::new(move |_, _| {
                    let flag = Arc::clone(&stop_cancelled_flag);
                    Ok(Box::new(move || flag.store(true, Ordering::Release)))
                })),
                ..request(root, "Cancel me", cancel_receiver)
            },
            || Ok(()),
            |_| {
                let _ = cancel_sender.send(());
            },
        )
        .expect("cancelled OpenCode turn");
    assert!(cancelled.interrupted);
    assert!(stop_cancelled_permission.load(Ordering::Acquire));
}

#[test]
fn disconnect_cancels_pending_permission() {
    let host = prepare_host();
    let root = host.directory.path();
    let pending_cancelled = Arc::new(AtomicBool::new(false));
    let observed_cancel = Arc::clone(&pending_cancelled);
    let (_pending_cancel, pending_receiver) = mpsc::channel();
    let failure = host
        .supervisor
        .run_turn(
            "session-opencode-pending-eof",
            "opencode",
            AgentTurnRequest {
                image_offsets: &[],
                permission_handler: Some(Arc::new(move |_, _| {
                    let flag = Arc::clone(&observed_cancel);
                    Ok(Box::new(move || flag.store(true, Ordering::Release)))
                })),
                ..request(root, "Disconnect with pending", pending_receiver)
            },
            || Ok(()),
            |_| {},
        )
        .expect_err("EOF must end a pending native permission request");
    assert!(failure.outcome_unknown);
    assert!(pending_cancelled.load(Ordering::Acquire));
}
