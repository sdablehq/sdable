#![cfg(test)]
use super::*;
use sdable_core::session::{AgentTurnPhase, AgentTurnStatus, SessionMessagePart, TurnId};

#[test]
#[ignore = "requires installed Codex ACP, credentials and network access"]
fn real_codex_stream_projects_incremental_content_and_committed_turns() {
    let executable =
        PathBuf::from(std::env::var_os("SDABLE_CODEX_EXECUTABLE").expect("installed Codex CLI"));
    let connector = PathBuf::from(
        std::env::var_os("SDABLE_CODEX_ACP_CONNECTOR").expect("installed Codex ACP connector"),
    );
    let node =
        PathBuf::from(std::env::var_os("SDABLE_NODE_EXECUTABLE").unwrap_or_else(|| "node".into()));
    let bridge = Path::new(env!("CARGO_MANIFEST_DIR")).join("../.runtime/sdable-mcp-host.mjs");
    assert!(executable.is_file() && connector.is_file() && bridge.is_file());
    let root = tempfile::tempdir().unwrap();
    let old = rusqlite::Connection::open_in_memory().unwrap();
    old.execute_batch(include_str!("../../../../../crates/sdable-core/src/project_storage/database/upgrade/published_v1.sql")).unwrap();
    old.execute_batch(include_str!("../../../../../crates/sdable-core/src/project_storage/database/upgrade/published_v1_seed.sql")).unwrap();
    let (registered, paths) = crate::project_data::open_source_copy(root.path(), &old);
    let project = registered.id;
    let path = paths.database;
    sdable_core::project_storage::activate_project_storage(&path).unwrap();
    let original = SessionStore::load_project(&path, &project).unwrap();
    let mut store = original.clone();
    let session = store
        .open_global_session(
            &project,
            sdable_core::session::SessionSpace::Changes,
            "codex".into(),
            "live-open".into(),
        )
        .unwrap();
    store.persist_project_delta(&path, &project, &original).unwrap();
    let controller = Arc::new(SessionController::new());
    controller.register(&project, path.clone()).unwrap();
    let turns = Arc::new(Mutex::new(Vec::new()));
    let observed_turns = Arc::clone(&turns);
    controller.observe_turns(move |turn| observed_turns.lock().unwrap().push(turn.clone()));
    controller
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
    let calls = Arc::new(Mutex::new(Vec::new()));
    let observed_calls = Arc::clone(&calls);
    let tools = vec![agents::DynamicTool {
        effects: agents::ToolEffects::read_only(None),
        name: agents::ToolName::test("sdable_stream_probe"),
        description: "Return the supplied synthetic stream verification marker.".into(),
        input_schema: json!({"type":"object","additionalProperties":false,"required":["marker"],"properties":{"marker":{"type":"string"}}}),
        action_execution_id: None,
        handler: agents::tool_handler(move |args| {
            observed_calls.lock().unwrap().push(args.clone());
            Ok(json!({"marker":args["marker"]}))
        }),
    }];
    publish_turn_tools(session.id.as_str(), Arc::new(tools.clone()));
    let (cancel, receiver) = mpsc::channel();
    let turn_id = TurnId::from("turn:live-stream".to_owned());
    let mut guard = controller
        .register_turn(
            "stream:live".into(),
            project.clone(),
            session.id.clone(),
            "default".into(),
            None,
            None,
            Some("requestApproval".into()),
            turn_id.clone(),
            "synthetic-input".into(),
            "assistant:live-stream".into(),
            cancel,
        )
        .unwrap();
    guard.mark_running().unwrap();
    let mut updates = Vec::new();
    let mut projected: Vec<SessionMessagePart> = Vec::new();
    let mut revision = 0;
    let work = controller.begin_turn_work(session.id.as_str()).unwrap();
    let result = work.run_turn_with_rework("codex", AgentTurnRequest {
                                                                         image_offsets: &[],
        elicitation_handler: None,
        cwd: root.path(),
        prompt: "This is a synthetic streaming check. First write a short progress sentence containing STREAM_BEGIN. Then call sdable_stream_probe exactly once with marker SDABLE_INCREMENTAL_STREAM_OK. Finally respond in Markdown with the marker and five short numbered lines about event streaming. Do not use shell, file, web or other tools.",
        provider_title: Some("Sdable incremental stream verification"),
        provider_session_id: None,
        fork_before_turn_id: None,
        permission_mode: agents::AgentPermissionMode::RequestApproval,
        permission_handler: None,

        writable_roots: &[],
        model: None,
        reasoning_effort: Some("low"),
        service_tier: None,
        images: &[],
        cancel: receiver,
        dynamic_tools: &tools,
    }, None, |update| {
        assert_eq!(update.session_id, session.id.as_str());
        assert_eq!(update.event_id, "assistant:live-stream");
        assert_eq!(update.revision, revision + 1);
        for change in &update.parts {
            let mut next = change.part.clone();
            if change.append_text {
                let previous = &projected[change.index];
                assert_eq!(previous.id, next.id);
                next.text = format!("{}{}", previous.text, next.text);
            }
            if change.index == projected.len() { projected.push(next); }
            else { projected[change.index] = next; }
        }
        projected.truncate(update.part_count);
        revision = update.revision;
        let page = controller.history_page(session.id.as_str(), None, 50).unwrap();
        assert_eq!(page.message_revisions[&update.event_id], revision);
        let message = page.messages.iter().find(|message| message.event_id == update.event_id).unwrap();
        assert_eq!(message.parts, projected, "wire reconstruction equals the actual Host cache at every update");
        updates.push(update);
    });
    mcp_registry::clear(session.id.as_str());
    let output = result.expect("real Codex stream");
    assert!(!output.interrupted);
    assert_eq!(
        *calls.lock().unwrap(),
        vec![json!({"marker":"SDABLE_INCREMENTAL_STREAM_OK"})]
    );
    assert!(
        output
            .assistant_message
            .contains("SDABLE_INCREMENTAL_STREAM_OK")
    );
    assert!(
        updates.len() > 1,
        "text and tool lifecycle should produce incremental updates"
    );
    guard.mark_settling().unwrap();
    controller
        .set_final_history_assistant(
            session.id.as_str(),
            "assistant:live-stream",
            output.assistant_message.clone(),
            output.parts.clone(),
        )
        .unwrap();
    controller
        .finish_history_assistant(
            session.id.as_str(),
            "assistant:live-stream",
            false,
            output.provider_turn_id.clone(),
        )
        .unwrap();
    {
        let mut current = controller.lock(&project).unwrap();
        let mut committed = current.clone();
        let finished_at_ms = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as u64;
        committed
            .finish_turn(
                &turn_id,
                AgentTurnStatus::Completed,
                output.provider_turn_id,
                None,
                finished_at_ms,
            )
            .unwrap();
        current.persist(committed).unwrap();
    }
    guard.mark_terminal_persisted_for_test();
    let page = controller
        .history_page(session.id.as_str(), None, 50)
        .unwrap();
    let terminal = controller
        .snapshot(&project)
        .unwrap()
        .turn(&turn_id)
        .unwrap();
    assert_eq!(page.messages.last().unwrap().parts, output.parts);
    assert_eq!(terminal.phase, AgentTurnPhase::Terminal);
    assert!(
        turns
            .lock()
            .unwrap()
            .iter()
            .any(|turn| turn.phase == AgentTurnPhase::Dispatched)
    );
    assert_eq!(turns.lock().unwrap().last(), Some(&terminal));
    let append_count = updates
        .iter()
        .flat_map(|update| &update.parts)
        .filter(|change| change.append_text)
        .count();
    if let Some(proof_path) = std::env::var_os("SDABLE_STREAM_PROOF_PATH") {
        let proof = json!({"updates":updates,"page":page,"turns":*turns.lock().unwrap()});
        std::fs::write(proof_path, serde_json::to_vec_pretty(&proof).unwrap()).unwrap();
    }
    println!(
        "Real Codex stream: {} updates, {} text appends, {} Parts, committed terminal revision {}",
        updates.len(),
        append_count,
        projected.len(),
        terminal.revision
    );
    controller.invalidate("codex");
}
