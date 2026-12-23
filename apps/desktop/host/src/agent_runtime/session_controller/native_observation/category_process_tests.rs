#![cfg(test)]
use super::*;
use crate::agent_runtime::{
    acp_history_replay::ReplayMessages, providers::AcpProviderId,
    session_controller::user_input::tests::fixture,
};
use sdable_core::session::{SessionActivityKind, SessionMessagePart};
use std::{fs, process::Command};

const TEST: &str = "agent_runtime::session_controller::native_observation::category_process_tests::killed_writer_categories_are_recovered_by_an_independent_history_reader";
const ROLE: &str = "SDABLE_CATEGORY_PROCESS_ROLE";
const ROOT: &str = "SDABLE_CATEGORY_PROCESS_ROOT";
const OUTPUT: &str = "SDABLE_CATEGORY_PROCESS_OUTPUT";

fn save(root: &Path, name: &str, value: &Value) {
    fs::write(root.join(name), serde_json::to_vec_pretty(value).unwrap()).unwrap();
}

fn load(root: &Path, name: &str) -> Value {
    serde_json::from_slice(&fs::read(root.join(name)).unwrap()).unwrap()
}

fn notification(item: &str, mut update: Value) -> Value {
    update["_meta"]["sdable.com/native-facts"] = json!({"version":1,
        "sessionId":"provider-session","turn":{"id":"native-turn"},"itemId":item});
    json!({"method":"session/update","params":{"sessionId":"provider-session","update":update}})
}

fn inputs() -> Vec<Value> {
    let mut updates = vec![notification(
        "commentary",
        json!({
            "sessionUpdate":"agent_message_chunk","messageId":"commentary",
            "content":{"type":"text","text":"Observed commentary before recovery."},
            "_meta":{"sdable":{"messagePhase":{"version":1,"value":"commentary"}}}
        }),
    )];
    for (item, channel, text) in [
        (
            "summary",
            "summary",
            "Public **summary** from the owning history.",
        ),
        ("raw", "raw", "Raw material from the owning history."),
    ] {
        updates.push(notification(
            item,
            json!({"sessionUpdate":"agent_thought_chunk",
            "messageId":item,"content":{"type":"text","text":text},
            "_meta":{"sdable":{"reasoning":{"version":1,"kind":channel}}}}),
        ));
        updates.push(notification(
            item,
            json!({"sessionUpdate":"agent_thought_chunk",
            "messageId":item,"content":{"type":"text","text":" Continued."}}),
        ));
        updates.push(notification(
            item,
            json!({"sessionUpdate":"sdable_item_status",
            "messageId":item,"_meta":{"sdable.com/item-status":"completed"}}),
        ));
    }
    updates.extend([
        notification(
            "review-1",
            json!({"sessionUpdate":"tool_call",
            "toolCallId":"guardian_assessment:review-1","title":"Guardian Review",
            "status":"in_progress","rawInput":{"reviewId":"review-1",
                "targetItemId":"command-1","review":{"status":"inProgress"}}}),
        ),
        notification(
            "review-1",
            json!({"sessionUpdate":"tool_call_update",
            "toolCallId":"guardian_assessment:review-1","status":"in_progress",
            "rawOutput":{"progress":"observed update without category metadata"}}),
        ),
        notification(
            "review-1",
            json!({"sessionUpdate":"tool_call_update",
            "toolCallId":"guardian_assessment:review-1","status":"completed",
            "rawOutput":{"reviewId":"review-1","targetItemId":"command-1",
                "review":{"status":"approved"}}}),
        ),
        notification(
            "review-2",
            json!({"sessionUpdate":"tool_call_update",
            "toolCallId":"guardian_assessment:review-2","status":"failed",
            "rawOutput":{"reviewId":"review-2","targetItemId":"command-2",
                "review":{"status":"timedOut"}}}),
        ),
        notification(
            "final",
            json!({"sessionUpdate":"agent_message_chunk",
            "messageId":"final","content":{"type":"text","text":"Observed final answer."},
            "_meta":{"sdable":{"messagePhase":{"version":1,"value":"finalAnswer"}}}}),
        ),
    ]);
    updates
}

fn writer(root: &Path) -> ! {
    let (directory, controller, guard, session) = fixture();
    guard.mark_running().unwrap();
    controller
        .bind_opened_provider_session(session.as_str(), "provider-session", Path::new("/work"))
        .unwrap();
    let mut snapshot = AgentTurnSnapshot::default();
    let updates = inputs();
    let mut observed = Vec::new();
    for update in &updates {
        let effect = crate::agent_runtime::native_facts::observed_update(
            &mut snapshot,
            update,
            AcpProviderId::Codex,
        )
        .unwrap();
        controller
            .update_stream(session.as_str(), &snapshot, effect)
            .unwrap();
        observed.push(json!({"update":update,"parts":snapshot.parts}));
    }
    let store = controller.read_session(&session).unwrap();
    let categories = store.part_categories_for_session(&session);
    assert_eq!(categories.len(), 4);
    assert_eq!(
        categories
            .iter()
            .filter(|p| p.activity_kind == SessionActivityKind::ApprovalReview)
            .count(),
        2
    );
    save(root, "writer-observations.json", &json!(observed));
    save(
        root,
        "expected.json",
        &json!({"writerPid":std::process::id(),
        "database":directory.path().join("sessions.sqlite3"),"sessionId":session.as_str(),
        "store":serde_json::to_value(&store).unwrap(),"categories":categories,
        "parts":snapshot.parts,"replayUpdates":updates}),
    );
    fs::write(root.join("writer-ready"), b"committed").unwrap();
    loop {
        std::thread::park();
    }
}

fn replay(root: &Path) -> Vec<crate::agent_runtime::ReplayedMessage> {
    let mut updates = load(root, "expected.json")["replayUpdates"]
        .as_array()
        .unwrap()
        .clone();
    for value in &mut updates {
        let update = &mut value["params"]["update"];
        if update["sessionUpdate"] == "agent_thought_chunk" {
            update["_meta"].as_object_mut().unwrap().remove("sdable");
            let item = update["messageId"].as_str().unwrap();
            update["messageId"] = json!(format!("history-{item}"));
        }
        if update["toolCallId"].as_str().is_some() {
            update.as_object_mut().unwrap().remove("rawInput");
            update["rawOutput"] = json!({"diagnostic":"Agent-owned historical result"});
        }
    }
    save(root, "agent-history-source.json", &json!(updates));
    let mut replay = ReplayMessages::default();
    for update in &updates {
        replay.update(update, AcpProviderId::Codex).unwrap();
    }
    replay.finish().unwrap()
}

fn reader(root: &Path) {
    let expected = load(root, "expected.json");
    assert_ne!(json!(std::process::id()), expected["writerPid"]);
    let session = SessionId::from(expected["sessionId"].as_str().unwrap().to_owned());
    let controller = SessionController::new();
    controller
        .register(
            &ProjectId::from("project:input".to_owned()),
            PathBuf::from(expected["database"].as_str().unwrap()),
        )
        .unwrap();
    let before = serde_json::to_value(controller.read_session(&session).unwrap()).unwrap();
    assert_eq!(before["sessions"], expected["store"]["sessions"]);
    assert_eq!(
        before["part_categories"],
        expected["store"]["part_categories"]
    );
    let recovered = &before["turns"]["turn:input"];
    let previous = &expected["store"]["turns"]["turn:input"];
    for field in [
        "id",
        "sessionId",
        "eventId",
        "inputFingerprint",
        "providerSessionId",
        "providerTurns",
    ] {
        assert_eq!(
            recovered[field], previous[field],
            "startup preserves {field}"
        );
    }
    assert_eq!(previous["phase"], "dispatching");
    assert_eq!(recovered["phase"], "terminal");
    assert_eq!(recovered["status"], "interrupted");
    assert_eq!(recovered["outcome"], "unknown");
    assert_eq!(
        recovered["error"],
        "Agent Host ended after dispatch; the Provider outcome is unknown"
    );
    assert_eq!(
        recovered["revision"].as_u64().unwrap(),
        previous["revision"].as_u64().unwrap() + 1
    );
    assert!(recovered["finishedAtMs"].as_u64().is_some());
    save(
        root,
        "startup-recovery.json",
        &json!({"beforeKill":previous,
        "afterRegistration":recovered,"categories":before["part_categories"]}),
    );
    let local = controller.history_messages(session.as_str()).unwrap().0;
    assert_eq!(local.len(), 1);
    assert!(local[0].interrupted);
    assert!(!local[0].parts.is_empty());
    assert!(
        !controller
            .history_read_required(session.as_str(), None, false)
            .unwrap()
    );
    let source = replay(root);
    let source_parts: Vec<SessionMessagePart> =
        source.iter().flat_map(|m| m.event.parts.clone()).collect();
    assert!(source_parts.iter().all(|p| p.activity_kind.is_none()));
    controller
        .begin_history_load(session.as_str(), "provider-session", "/work", true)
        .unwrap();
    let projected = controller
        .project_history_inputs(&session, source.clone())
        .unwrap();
    let actual: Vec<_> = projected
        .messages
        .iter()
        .flat_map(|m| m.parts.clone())
        .collect();
    assert_eq!(actual.len(), source_parts.len());
    let categories = controller
        .read_session(&session)
        .unwrap()
        .part_categories_for_session(&session);
    for (part, original) in actual.iter().zip(&source_parts) {
        let category = categories
            .iter()
            .find(|fact| fact.provider_item_id == part.provider_item_id.as_deref().unwrap());
        let mut restored = original.clone();
        if let Some(fact) = category {
            restored.id = fact.part_id.clone();
            restored.activity_kind = Some(fact.activity_kind);
        }
        assert_eq!(
            part, &restored,
            "only exact observed ID and category may change"
        );
    }
    controller
        .finish_projected_history_load(session.as_str(), projected)
        .unwrap();
    let full = controller.history_messages(session.as_str()).unwrap().0;
    let request = controller
        .begin_native_history_page(
            session.as_str(),
            "provider-session",
            "/work",
            None,
            20,
            true,
        )
        .unwrap()
        .unwrap();
    controller
        .finish_native_history_page(
            session.as_str(),
            crate::agent_runtime::AgentNativeHistoryPage {
                request,
                messages: source,
                native_tool_bindings: vec![],
                next_cursor: None,
                backwards_cursor: None,
                has_earlier: false,
                range_complete: true,
            },
        )
        .unwrap();
    let (page, history) = controller.history_messages(session.as_str()).unwrap();
    assert_eq!(page, full);
    let store = controller.read_session(&session).unwrap();
    assert_eq!(
        serde_json::to_value(&store).unwrap(),
        before,
        "history recovery must be read-only"
    );
    save(
        root,
        "consumer-data.json",
        &json!({"writerPid":expected["writerPid"],
        "readerPid":std::process::id(),"session":store.session(&session).unwrap(),
        "turns":store.turns_for_session(&session),"messages":page,"history":history,
        "fullHistory":full,"categories":categories,
        "limits":"Killed test writer and independent test reader; simulated Agent history, no real Provider, native App startup or UI observation."}),
    );
}

#[test]
fn killed_writer_categories_are_recovered_by_an_independent_history_reader() {
    if let Some(role) = std::env::var_os(ROLE) {
        let root = PathBuf::from(std::env::var_os(ROOT).unwrap());
        match role.to_str().unwrap() {
            "writer" => writer(&root),
            "reader" => reader(&root),
            _ => panic!("unknown category process role"),
        }
        return;
    }
    let output = std::env::var_os(OUTPUT).map(PathBuf::from);
    if let Some(path) = &output {
        fs::create_dir_all(path).unwrap();
    }
    let directory = match &output {
        Some(path) => tempfile::tempdir_in(path).unwrap(),
        None => tempfile::tempdir().unwrap(),
    };
    let root = fs::canonicalize(directory.path()).unwrap();
    let command = |role: &str| {
        let mut command = Command::new(std::env::current_exe().unwrap());
        command
            .args(["--exact", TEST, "--nocapture"])
            .env(ROLE, role)
            .env(ROOT, &root)
            .env("TMPDIR", &root)
            .stdout(fs::File::create(root.join(format!("{role}.stdout.log"))).unwrap())
            .stderr(fs::File::create(root.join(format!("{role}.stderr.log"))).unwrap());
        command
    };
    let mut child = command("writer").spawn().unwrap();
    let started = std::time::Instant::now();
    while !root.join("writer-ready").exists() {
        if let Some(status) = child.try_wait().unwrap() {
            panic!(
                "writer exited before commit: {status}; {}",
                fs::read_to_string(root.join("writer.stderr.log")).unwrap()
            );
        }
        if started.elapsed() > Duration::from_secs(20) {
            child.kill().unwrap();
            child.wait().unwrap();
            panic!("writer did not commit within 20 seconds");
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let writer_pid = child.id();
    child.kill().unwrap();
    let killed = child.wait().unwrap();
    assert!(!killed.success());
    let mut child = command("reader").spawn().unwrap();
    let reader_pid = child.id();
    let result = child.wait().unwrap();
    save(
        &root,
        "process-result.json",
        &json!({"parentPid":std::process::id(),
        "writerPid":writer_pid,"readerPid":reader_pid,"writerExit":killed.to_string(),
        "readerExit":result.to_string(),"readerSuccess":result.success(),
        "writerGuardDropped":false,"root":root}),
    );
    assert!(
        result.success(),
        "reader failed: {}; {}",
        fs::read_to_string(root.join("reader.stdout.log")).unwrap(),
        fs::read_to_string(root.join("reader.stderr.log")).unwrap()
    );
    if let Some(output) = output {
        fs::copy(
            root.join("consumer-data.json"),
            output.join("consumer-data.json"),
        )
        .unwrap();
        save(&output, "process-location.json", &json!({"root":root}));
        let _ = directory.keep();
    }
}
