#![cfg(test)]
use super::*;
use crate::{agent_runtime::SessionController, agents};
use sdable_core::session::{
    AgentTurnStatus, SessionId, SessionMessagePartKind, SessionStore, TurnId,
};
use serde_json::{Value, json};
use std::{
    path::PathBuf,
    sync::{Arc, Mutex, mpsc},
    thread,
};

struct AgentOwner {
    sessions: Arc<SessionController>,
    session: SessionId,
    cancel: mpsc::Sender<()>,
    done: mpsc::Sender<()>,
    watchdog: Option<thread::JoinHandle<()>>,
}
impl Drop for AgentOwner {
    fn drop(&mut self) {
        let _ = self.cancel.send(());
        let _ = self.done.send(());
        if let Some(watchdog) = self.watchdog.take() {
            let _ = watchdog.join();
        }
        self.sessions.invalidate("codex");
        crate::agent_runtime::clear_turn_tools(self.session.as_str());
    }
}

#[test]
#[ignore = "requires installed Codex ACP, credentials and network access"]
#[allow(
    clippy::disallowed_methods,
    reason = "real Agent's synchronous MCP adapter exercises production async admission"
)]
fn real_codex_observes_original_material_failure_and_same_registry_status() {
    let executable =
        PathBuf::from(std::env::var_os("SDABLE_CODEX_EXECUTABLE").expect("installed Codex"));
    let connector = PathBuf::from(
        std::env::var_os("SDABLE_CODEX_ACP_CONNECTOR").expect("installed ACP connector"),
    );
    let node =
        PathBuf::from(std::env::var_os("SDABLE_NODE_EXECUTABLE").unwrap_or_else(|| "node".into()));
    let bridge = PathBuf::from(
        std::env::var_os("SDABLE_MCP_HOST_SCRIPT").unwrap_or_else(|| {
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../.runtime/sdable-mcp-host.mjs")
                .into_os_string()
        }),
    );
    assert!(executable.is_file() && connector.is_file() && bridge.is_file());
    let root = tempfile::tempdir().unwrap();
    let (registry, bundle_node, _, service) = crate::service_bundle::tests::fixture(root.path());
    // Startup checks the installed manifest. The unpacked protocol is read during installation.
    let manifest = root.path().join("bundles/web/2.0.0/manifest.json");
    let mut installed: Value = serde_json::from_slice(&std::fs::read(&manifest).unwrap()).unwrap();
    installed["serviceProtocol"]["resourceProtocolVersion"] =
        json!(crate::resource_owner::PROTOCOL_VERSION + 1);
    std::fs::write(manifest, serde_json::to_vec(&installed).unwrap()).unwrap();
    let tilt = crate::managed_tilt::ManagedTilt::from_configuration(
        root.path().join("tilt"),
        crate::application_configuration::test_preview_configuration(),
    )
    .unwrap();
    let mut tilt = tauri::async_runtime::block_on(tilt.report_status(false, false)).unwrap();
    tilt.ready = true;
    let ready_node = super::tests::node(bundle_node);
    let calls = Arc::new(Mutex::new(Vec::<(String, Value)>::new()));
    let observed = calls.clone();
    let tools = vec![agents::DynamicTool {
        effects: agents::ToolEffects::read_only(None),
        name: agents::ToolName::test("sdable_live_runtime_material"),
        description: "Observe production Host startup admission or its current Registry status. Admit reads the real installed material and returns the original structured failure. Status reads that observation without a second probe. Do not retry a failure.".into(),
        input_schema: json!({"type":"object","additionalProperties":false,"required":["action"],"properties":{"action":{"type":"string","enum":["admit","status"]}}}),
        action_execution_id: None,
        handler: agents::tool_handler(move |arguments| {
            let action = arguments["action"].as_str().ok_or("action missing")?;
            let response = match action {
                "admit" => serde_json::to_value(crate::response::AppResponse::from_scoped_result(
                    sdable_core::error::ErrorScope::named("changeStartupFailed"),
                    sdable_core::session_context::OutputLocale::EnUs,
                    tauri::async_runtime::block_on(inspect_components(&registry, vec![service.clone()], async {
                        (Ok((tilt.clone(), None)), Ok(ready_node.clone()))
                    })),
                )).map_err(ErrorInput::from)?,
                "status" => json!({"bundle":registry.read_list().remove(0)}),
                _ => return Err("unsupported observation action".into()),
            };
            observed.lock().unwrap().push((action.into(), response.clone()));
            Ok(response)
        }),
    }];
    let project = ProjectId::from("live-runtime-material".to_string());
    let mut store = SessionStore::default();
    let session = store
        .open_global_session(
            &project,
            sdable_core::session::SessionSpace::Changes,
            "codex".into(),
            "live-material-open".into(),
        )
        .unwrap();
    let session_path = root.path().join("session.sqlite3");
    SessionStore::create_project_database(&session_path, &project, &store).unwrap();
    let sessions = Arc::new(SessionController::new());
    sessions.register(&project, session_path).unwrap();
    sessions
        .prepare(
            "codex",
            &executable,
            None,
            Some(&node),
            Some(&connector),
            Some(&bridge),
            None,
        )
        .unwrap();
    crate::agent_runtime::publish_turn_tools(session.id.as_str(), Arc::new(tools.clone()));
    let (cancel, receiver) = mpsc::channel();
    let (done, finished) = mpsc::channel();
    let timeout_cancel = cancel.clone();
    let watchdog = thread::spawn(move || {
        if finished.recv_timeout(Duration::from_secs(180)).is_err() {
            let _ = timeout_cancel.send(());
        }
    });
    let _owner = AgentOwner {
        sessions: sessions.clone(),
        session: session.id.clone(),
        cancel: cancel.clone(),
        done: done.clone(),
        watchdog: Some(watchdog),
    };
    let turn_id = TurnId::from("turn:live-material".to_string());
    let mut turn = sessions
        .register_turn(
            "material:live".into(),
            project.clone(),
            session.id.clone(),
            "default".into(),
            None,
            None,
            Some("requestApproval".into()),
            turn_id.clone(),
            "material input".into(),
            "assistant:live-material".into(),
            cancel,
        )
        .unwrap();
    turn.mark_running().unwrap();
    let work = sessions.begin_turn_work(session.id.as_str()).unwrap();
    let output = work.run_turn_with_rework("codex", agents::AgentTurnRequest {
                                                                                 image_offsets: &[],
        elicitation_handler: None,
        cwd: root.path(),
        prompt: "Call sdable_live_runtime_material once with action admit, wait for the failure, then once with action status. Never retry. Do not call any other tool. Report the original error code and errorId from both results, and finish with SDABLE_MATERIAL_IDENTITY_OBSERVED.",
        provider_title: Some("Runtime material identity verification"), provider_session_id: None,
        fork_before_turn_id: None, permission_mode: agents::AgentPermissionMode::RequestApproval,
        permission_handler: None,  writable_roots: &[], model: None, reasoning_effort: Some("low"),
        service_tier: None, images: &[], cancel: receiver, dynamic_tools: &tools,
    }, None, |_| {}).expect("real Codex ACP turn");
    let _ = done.send(());
    assert!(!output.interrupted);
    turn.mark_settling().unwrap();
    sessions
        .set_final_history_assistant(
            session.id.as_str(),
            "assistant:live-material",
            output.assistant_message.clone(),
            output.parts.clone(),
        )
        .unwrap();
    sessions
        .finish_history_assistant(
            session.id.as_str(),
            "assistant:live-material",
            false,
            output.provider_turn_id.clone(),
        )
        .unwrap();
    {
        let mut current = sessions.lock(&project).unwrap();
        let mut committed = current.clone();
        committed
            .finish_turn(
                &turn_id,
                AgentTurnStatus::Completed,
                output.provider_turn_id.clone(),
                None,
                now_ms(),
            )
            .unwrap();
        current.persist(committed).unwrap();
    }
    turn.mark_terminal_persisted_for_test();
    drop(turn);
    assert_eq!(
        sessions
            .snapshot(&project)
            .unwrap()
            .turn(&turn_id)
            .unwrap()
            .status,
        AgentTurnStatus::Completed
    );
    let calls = calls.lock().unwrap();
    let diagnostics = json!({
        "assistantMessage":output.assistant_message,
        "interrupted":output.interrupted,
        "turnStatus":sessions.snapshot(&project).unwrap().turn(&turn_id).unwrap().status,
        "expectedTools":["sdable_live_runtime_material"],
        "observedActions":calls.iter().map(|(action, _)| action).collect::<Vec<_>>(),
        "toolFacts":output.parts.iter().filter(|part| part.kind == SessionMessagePartKind::ToolCall)
            .map(|part| json!({"name":part.tool_name,"status":part.status,"activityKind":part.activity_kind})).collect::<Vec<_>>()
    });
    println!("Real material Agent diagnostics: {diagnostics}");
    if let Some(proof) = std::env::var_os("SDABLE_MATERIAL_LIVE_PROOF") {
        let diagnostics_path = PathBuf::from(proof).with_extension("diagnostics.json");
        std::fs::write(
            diagnostics_path,
            serde_json::to_vec_pretty(&diagnostics).unwrap(),
        )
        .unwrap();
    }
    assert_eq!(
        calls
            .iter()
            .map(|(action, _)| action.as_str())
            .collect::<Vec<_>>(),
        vec!["admit", "status"]
    );
    let admission = &calls[0].1;
    let status = &calls[1].1["bundle"]["diagnostic"];
    assert_eq!(
        admission["code"],
        sdable_core::error::ErrorScope::named("previewBundleMaterialsInvalid")
            .descriptor()
            .code
            .get()
    );
    assert_eq!(admission["code"], status["code"]);
    let error_id = admission["data"]["errorId"].as_str().unwrap();
    assert_eq!(status["data"]["errorId"], error_id);
    assert_eq!(admission["data"]["scenario"], status["data"]["scenario"]);
    let tool_parts = output
        .parts
        .iter()
        .filter(|part| {
            part.kind == SessionMessagePartKind::ToolCall
                && part.activity_kind
                    != Some(sdable_core::session::SessionActivityKind::ApprovalReview)
        })
        .collect::<Vec<_>>();
    assert_eq!(
        tool_parts.len(),
        2,
        "only the two actual MCP observations may run"
    );
    let delivered = serde_json::to_string(&tool_parts).unwrap();
    assert!(
        delivered.contains(error_id),
        "actual ACP tool facts retain the original errorId"
    );
    assert!(
        output
            .assistant_message
            .contains("SDABLE_MATERIAL_IDENTITY_OBSERVED")
    );
    if let Some(proof) = std::env::var_os("SDABLE_MATERIAL_LIVE_PROOF") {
        std::fs::write(proof, serde_json::to_vec_pretty(&json!({
            "boundary":"test MCP adapter + real Codex ACP + production startup admission/Registry", "actions":["admit","status"],
            "code":admission["code"],"errorId":error_id,"sameSourceIdentity":true,"actualAcpToolFacts":true,
            "turnCompletedPersisted":true,"wryCommandVerified":false,"nativeAppVerified":false
        })).unwrap()).unwrap();
    }
}
