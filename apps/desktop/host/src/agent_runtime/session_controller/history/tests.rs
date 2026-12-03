#![cfg(test)]
use super::*;
use crate::agent_runtime::{
    acp_history_replay::ReplayMessages,
    agent_input::{AgentInputClaim, AgentInputDisplay},
    input_replay::project_replayed_inputs,
};
use sdable_core::session::{
    AgentTurnStatus, SessionAnchorKind, SessionMessagePartKind, SessionMessageSource, SessionSpace,
    TurnId,
};

pub(super) fn stream_part(index: usize, text: &str) -> SessionMessagePart {
    SessionMessagePart {
        provider_turn_id: None,
        provider_item_id: None,
        activity_kind: None,
        message_phase: None,
        id: format!("text:{index}"),
        kind: SessionMessagePartKind::Text,
        text: text.to_owned(),
        content: None,
        tool_name: None,
        tool_data: None,
        arguments: None,
        arguments_truncated: false,
        result: None,
        result_truncated: false,
        action_execution_id: None,
        status: SessionMessagePartStatus::Running,
    }
}

#[test]
fn long_turn_sends_only_changed_part_and_shared_page_revision() {
    let cache = HistoryCache::default();
    let mut snapshot = AgentTurnSnapshot {
        acp_message_parts: Default::default(),
        provider_duration_ms: None,
        internal_retry: None,
        provider_turns: Vec::new(),
        native_tool_bindings: Vec::new(),
        tool_invocation_bindings: Vec::new(),
        context_preparation: None,
        parts: (0..120)
            .map(|index| stream_part(index, &"先前内容".repeat(100)))
            .collect(),
    };
    let first = cache
        .update_assistant("session", "assistant:turn", &snapshot)
        .unwrap()
        .unwrap();
    assert_eq!(first.parts.len(), 120);
    snapshot.parts[73].text.push_str("新增🌿");
    let update = cache
        .update_assistant("session", "assistant:turn", &snapshot)
        .unwrap()
        .unwrap();
    assert_eq!(update.revision, 2);
    assert_eq!(update.parts.len(), 1);
    assert_eq!(update.parts[0].index, 73);
    assert_eq!(update.parts[0].part.text, "新增🌿");
    assert!(update.parts[0].append_text);
    let wire = serde_json::to_value(&update).unwrap();
    assert!(wire.get("content").is_none());
    assert_eq!(wire["parts"].as_array().unwrap().len(), 1);
    let (page, basis) = cache.page_with_messages("session", None, 50).unwrap();
    assert_eq!(
        page.history_snapshot_generation,
        update.history_snapshot_generation
    );
    assert_eq!(page.message_revisions["assistant:turn"], update.revision);
    assert_eq!(basis[0].parts, snapshot.parts);
    let window = page
        .part_windows
        .first()
        .expect("the 120-Part message exceeds the display budget");
    assert_eq!(window.total, snapshot.parts.len());
    assert_eq!(
        page.messages[0].parts[0].id,
        snapshot.parts[window.start].id
    );
}

#[test]
fn duplicate_snapshot_is_silent_and_replacement_or_truncation_is_exact() {
    let cache = HistoryCache::default();
    let mut snapshot = AgentTurnSnapshot {
        acp_message_parts: Default::default(),
        provider_duration_ms: None,
        internal_retry: None,
        provider_turns: Vec::new(),
        native_tool_bindings: Vec::new(),
        tool_invocation_bindings: Vec::new(),
        context_preparation: None,
        parts: vec![stream_part(0, "你好世界"), stream_part(1, "old")],
    };
    cache
        .update_assistant("session", "assistant:turn", &snapshot)
        .unwrap();
    assert!(
        cache
            .update_assistant("session", "assistant:turn", &snapshot)
            .unwrap()
            .is_none()
    );
    snapshot.parts[0].text = "你好".into();
    snapshot.parts.pop();
    let changed = cache
        .update_assistant("session", "assistant:turn", &snapshot)
        .unwrap()
        .unwrap();
    assert_eq!(changed.part_count, 1);
    assert_eq!(changed.parts.len(), 1);
    assert!(!changed.parts[0].append_text);
    assert_eq!(changed.parts[0].part.text, "你好");
    snapshot.parts.clear();
    let removed = cache
        .update_assistant("session", "assistant:turn", &snapshot)
        .unwrap()
        .unwrap();
    assert_eq!(removed.part_count, 0);
    assert!(removed.parts.is_empty());
    assert_eq!(removed.revision, changed.revision + 1);
    assert!(
        cache.page("session", None, 50).unwrap().messages[0]
            .parts
            .is_empty()
    );
}

#[test]
fn reordered_parts_and_tool_status_keep_exact_metadata() {
    let cache = HistoryCache::default();
    let mut tool = stream_part(1, "running");
    tool.kind = SessionMessagePartKind::ToolCall;
    tool.tool_name = Some("read_file".into());
    tool.arguments = Some("{\"path\":\"main.rs\"}".into());
    let mut snapshot = AgentTurnSnapshot {
        acp_message_parts: Default::default(),
        provider_duration_ms: None,
        internal_retry: None,
        provider_turns: Vec::new(),
        native_tool_bindings: Vec::new(),
        tool_invocation_bindings: Vec::new(),
        context_preparation: None,
        parts: vec![stream_part(0, "text"), tool.clone()],
    };
    cache
        .update_assistant("session", "assistant:turn", &snapshot)
        .unwrap();
    tool.status = SessionMessagePartStatus::Complete;
    tool.result = Some("done".into());
    snapshot.parts[1] = tool.clone();
    let status = cache
        .update_assistant("session", "assistant:turn", &snapshot)
        .unwrap()
        .unwrap();
    assert_eq!(status.parts.len(), 1);
    assert_eq!(status.parts[0].index, 1);
    assert_eq!(status.parts[0].part, tool);
    assert!(!status.parts[0].append_text);
    snapshot.parts.swap(0, 1);
    let reordered = cache
        .update_assistant("session", "assistant:turn", &snapshot)
        .unwrap()
        .unwrap();
    assert_eq!(reordered.parts.len(), 2);
    assert!(reordered.parts.iter().all(|part| !part.append_text));
    assert_eq!(
        cache.page("session", None, 50).unwrap().messages[0].parts,
        snapshot.parts
    );
}

#[test]
fn final_mutations_advance_version_and_replay_resets_it() {
    let cache = HistoryCache::default();
    let snapshot = AgentTurnSnapshot {
        acp_message_parts: Default::default(),
        provider_duration_ms: None,
        internal_retry: None,
        provider_turns: Vec::new(),
        native_tool_bindings: Vec::new(),
        tool_invocation_bindings: Vec::new(),
        context_preparation: None,
        parts: vec![stream_part(0, "live")],
    };
    let live = cache
        .update_assistant("session", "assistant:turn", &snapshot)
        .unwrap()
        .unwrap();
    let final_part = stream_part(0, "final");
    cache
        .set_final_assistant(
            "session",
            "assistant:turn",
            "final".into(),
            vec![final_part],
        )
        .unwrap();
    cache
        .finish_assistant(
            "session",
            "assistant:turn",
            true,
            Some("provider-turn".into()),
        )
        .unwrap();
    let page = cache.page("session", None, 50).unwrap();
    assert_eq!(page.message_revisions["assistant:turn"], live.revision + 2);
    assert!(page.messages[0].interrupted);
    assert_eq!(page.messages[0].content, "final");
    assert_eq!(
        page.messages[0].parts[0].status,
        SessionMessagePartStatus::Incomplete
    );
    cache
        .finish_load(
            "session",
            Ok(vec![message(
                "provider",
                SessionEventKind::AssistantMessage,
                "replayed",
            )]),
        )
        .unwrap();
    let replay = cache.page("session", None, 50).unwrap();
    assert!(replay.history_snapshot_generation > live.history_snapshot_generation);
    assert_eq!(
        replay
            .message_revisions
            .values()
            .copied()
            .collect::<Vec<_>>(),
        vec![0]
    );
}

#[test]
fn persisted_native_dispatch_replay_retains_assistant_identity_across_pages() {
    let directory = tempfile::tempdir().unwrap();
    let database = directory.path().join("history.sqlite3");
    let project = ProjectId::from("project".to_owned());
    let mut store = SessionStore::default();
    let session_id = store
        .open_global_session(
            &project,
            SessionSpace::Changes,
            "codex".into(),
            "history".into(),
        )
        .unwrap()
        .id;
    store
        .record_provider_session(&session_id, "provider".into(), "/work".into())
        .unwrap();
    let mut claims = Vec::new();
    for label in ["first", "second"] {
        let turn_id = TurnId::from(format!("turn:{label}"));
        let assistant_id = format!("assistant:{}", turn_id.as_str());
        let user_id = format!("user:{}", turn_id.as_str());
        let fingerprint = format!("sha256:{label}");
        store
            .begin_turn(
                turn_id.clone(),
                &session_id,
                "model".into(),
                None,
                None,
                None,
                fingerprint.clone(),
                assistant_id.clone(),
                1,
            )
            .unwrap();
        store
            .admit_human_anchor(
                &session_id,
                &turn_id,
                &user_id,
                SessionAnchorKind::UserMessage,
                SessionMessageSource::Composer,
                label,
            )
            .unwrap();
        store
            .record_provider_turns(
                &turn_id,
                "provider",
                &[sdable_core::session::SessionProviderTurn {
                    provider_turn_id: format!("native:{label}"),
                    started_at_ms: None,
                    completed_at_ms: None,
                    duration_ms: None,
                }],
            )
            .unwrap();
        store
            .finish_turn(&turn_id, AgentTurnStatus::Completed, None, None, 2)
            .unwrap();
        store
            .settle_assistant_anchor(&turn_id, None, false, None)
            .unwrap();
        claims.push(AgentInputClaim {
            version: 1,
            session_id: session_id.as_str().to_owned(),
            turn_id: turn_id.as_str().to_owned(),
            user_event_id: user_id,
            display: AgentInputDisplay {
                image_offsets: Vec::new(),
                kind: SessionEventKind::UserMessage,
                source: SessionMessageSource::Composer,
                display_text: None,
                human_input: None,
                image_count: 0,
            },
        });
    }
    SessionStore::create_project_database(&database, &project, &store).unwrap();
    let persisted = SessionStore::read_project_snapshot(&database, &project).unwrap();
    let mut replay = ReplayMessages::default();
    for (index, mut update) in [
        json!({"sessionUpdate":"user_message_chunk","content":{"type":"text","text":"first"}}),
        json!({"sessionUpdate":"agent_message_chunk","messageId":"first-commentary","content":{"type":"text","text":"first answer"}}),
        json!({"sessionUpdate":"tool_call","toolCallId":"tool:first-choice","title":"Choice","kind":"other","status":"completed"}),
        json!({"sessionUpdate":"user_message_chunk","content":{"type":"text","text":"second"}}),
        json!({"sessionUpdate":"agent_message_chunk","messageId":"second-final","content":{"type":"text","text":"second answer"}}),
    ].into_iter().enumerate() {
        let label = if index < 3 { "first" } else { "second" };
        let item = update.get("messageId").or_else(|| update.get("toolCallId"))
            .and_then(Value::as_str).unwrap_or("input").to_owned();
        update["_meta"] = json!({"sdable.com/input-claim":claims[if index < 3 { 0 } else { 1 }].clone(),
            "sdable.com/native-facts":{ "version":1,
            "sessionId":"provider", "turn":{"id":format!("native:{label}")}, "itemId":item}});
        replay
            .update(
                &json!({"method":"session/update","params":{"sessionId":"provider","update":update}}),
                AcpProviderId::Codex,
            )
            .unwrap();
    }
    let projected =
        project_replayed_inputs(&session_id, replay.finish().unwrap(), &persisted).unwrap();
    assert_eq!(projected.messages.len(), 4);
    let cache = HistoryCache::default();
    cache
        .finish_load_with_verified_ids(
            session_id.as_str(),
            Ok(projected.messages),
            &projected.verified_event_ids,
        )
        .unwrap();
    let latest = cache.page(session_id.as_str(), None, 2).unwrap();
    assert_eq!(latest.messages[0].event_id, "user:turn:second");
    assert_eq!(latest.messages[1].event_id, "assistant:turn:second");
    let earlier = cache
        .page(session_id.as_str(), latest.before_cursor.as_deref(), 2)
        .unwrap();
    assert_eq!(earlier.messages[0].event_id, "user:turn:first");
    assert_eq!(earlier.messages[1].event_id, "assistant:turn:first");
    assert_eq!(earlier.messages[1].content, "first answer");
    assert!(
        earlier.messages[1]
            .parts
            .iter()
            .any(|part| part.id == "tool:first-choice")
    );
}

#[test]
fn load_retains_only_verified_core_input_ids() {
    let cache = HistoryCache::default();
    let verified = BTreeSet::from(["user:accepted".to_owned()]);
    cache
        .finish_load_with_verified_ids(
            "session",
            Ok(vec![
                message("user:accepted", SessionEventKind::UserMessage, "verified"),
                message("user:unverified", SessionEventKind::UserMessage, "raw"),
            ]),
            &verified,
        )
        .unwrap();
    let page = cache.page("session", None, 50).unwrap();
    assert_eq!(page.messages[0].event_id, "user:accepted");
    assert!(page.messages[1].event_id.starts_with("provider-history:"));
    assert_eq!(page.messages[1].content, "raw");
}

fn message(id: &str, kind: SessionEventKind, content: &str) -> SessionEvent {
    SessionEvent {
        image_offsets: Vec::new(),
        provider_duration_ms: None,
        provider_turns: Vec::new(),
        images: Vec::new(),
        source: None,
        event_id: id.into(),
        sequence: 0,
        kind,
        content: content.into(),
        parts: Vec::new(),
        provider_turn_id: None,
        interrupted: false,
        replaces_event_id: None,
    }
}

#[test]
fn failed_load_keeps_known_live_content_and_retries_only_when_requested() {
    let cache = HistoryCache::default();
    assert!(
        cache
            .try_begin_load("session", "provider", "/work", false, false)
            .unwrap()
            .expect("no competing history reader")
    );
    cache
        .append_input(
            "session",
            message("user:one", SessionEventKind::UserMessage, "live"),
        )
        .unwrap();
    cache
        .finish_load("session", Err(("load failed".into(), true)))
        .unwrap();
    let failed = cache.page("session", None, 50).unwrap();
    assert!(matches!(
        failed.history,
        crate::AgentHistoryStatus::Unavailable {
            retryable: true,
            ..
        }
    ));
    assert_eq!(failed.messages[0].content, "live");
    assert!(
        !cache
            .try_begin_load("session", "provider", "/work", false, false)
            .unwrap()
            .expect("no competing history reader")
    );
    assert!(
        cache
            .try_begin_load("session", "provider", "/work", true, false)
            .unwrap()
            .expect("no competing history reader")
    );
    cache
        .finish_load(
            "session",
            Ok(vec![
                message("provider-user", SessionEventKind::UserMessage, "historical"),
                message(
                    "provider-assistant",
                    SessionEventKind::AssistantMessage,
                    "answer",
                ),
            ]),
        )
        .unwrap();
    let page = cache.page("session", None, 1).unwrap();
    assert!(matches!(page.history, crate::AgentHistoryStatus::Loaded));
    assert_eq!(page.messages[0].content, "answer");
    let old_cursor = page.before_cursor.unwrap();
    assert_eq!(
        cache
            .page("session", Some(&old_cursor), 1)
            .unwrap()
            .messages[0]
            .content,
        "historical"
    );
    cache
        .append_input(
            "session",
            message("user:two", SessionEventKind::UserMessage, "next"),
        )
        .unwrap();
    assert_eq!(cache.page("session", None, 3).unwrap().messages.len(), 3);
}

#[test]
fn asynchronous_history_failures_keep_their_full_diagnostic_in_the_page_projection() {
    let cache = HistoryCache::default();
    let source = sdable_core::error::ErrorScope::named("agentToolFailed")
        .message("provider restore source failure");
    let expected_code = source.code.get();
    cache
        .finish_load_with_error("session", source.into(), true)
        .unwrap();

    let failed = cache.page("session", None, 50).unwrap();
    assert!(matches!(
        failed.history,
        crate::AgentHistoryStatus::Unavailable {
            retryable: true,
            ..
        }
    ));
    let diagnostic = failed.history_error.expect("history diagnostic");
    assert_eq!(diagnostic.completed().code, expected_code);
    assert_eq!(diagnostic.completed().data["scenario"], "agentToolFailed");

    cache.finish_load("session", Ok(Vec::new())).unwrap();
    assert!(
        cache
            .page("session", None, 50)
            .unwrap()
            .history_error
            .is_none()
    );
}

#[test]
fn provider_change_invalidates_previous_page_cursor() {
    let cache = HistoryCache::default();
    assert!(
        cache
            .try_begin_load("session", "first", "/work", false, false)
            .unwrap()
            .expect("no competing history reader")
    );
    cache
        .finish_load(
            "session",
            Ok(vec![
                message("a", SessionEventKind::UserMessage, "a"),
                message("b", SessionEventKind::AssistantMessage, "b"),
            ]),
        )
        .unwrap();
    let cursor = cache
        .page("session", None, 1)
        .unwrap()
        .before_cursor
        .unwrap();
    assert!(
        cache
            .try_begin_load("session", "second", "/work", false, false)
            .unwrap()
            .expect("no competing history reader")
    );
    cache.finish_load("session", Ok(Vec::new())).unwrap();
    assert!(cache.page("session", Some(&cursor), 1).is_err());
}

#[test]
fn load_finishes_before_a_waiting_turn_can_append_live_body() {
    let cache = std::sync::Arc::new(HistoryCache::default());
    assert!(
        cache
            .try_begin_load("session", "provider", "/work", false, false)
            .unwrap()
            .expect("no competing history reader")
    );
    let waiting = std::sync::Arc::clone(&cache);
    let (entered_tx, entered_rx) = std::sync::mpsc::channel();
    let turn = std::thread::spawn(move || {
        waiting.enter_turn("session").unwrap();
        entered_tx.send(()).unwrap();
        waiting
            .append_input(
                "session",
                message("live", SessionEventKind::UserMessage, "live input"),
            )
            .unwrap();
        waiting.leave_turn("session");
    });
    assert!(
        entered_rx
            .recv_timeout(std::time::Duration::from_millis(30))
            .is_err()
    );
    cache
        .finish_load(
            "session",
            Ok(vec![message(
                "provider",
                SessionEventKind::AssistantMessage,
                "prior answer",
            )]),
        )
        .unwrap();
    entered_rx
        .recv_timeout(std::time::Duration::from_secs(1))
        .unwrap();
    turn.join().unwrap();
    let page = cache.page("session", None, 50).unwrap();
    assert_eq!(
        page.messages
            .iter()
            .map(|item| item.content.as_str())
            .collect::<Vec<_>>(),
        ["prior answer", "live input"]
    );
}

#[test]
fn active_turn_prevents_load_and_failed_read_releases_waiting_turn() {
    let cache = std::sync::Arc::new(HistoryCache::default());
    cache.enter_turn("session").unwrap();
    assert!(
        !cache
            .try_begin_load("session", "provider", "/work", false, false)
            .unwrap()
            .expect("no competing history reader")
    );
    cache
        .append_input(
            "session",
            message("live", SessionEventKind::UserMessage, "live input"),
        )
        .unwrap();
    cache.leave_turn("session");
    assert!(
        cache
            .try_begin_load("session", "provider", "/work", false, false)
            .unwrap()
            .expect("no competing history reader")
    );
    let waiting = std::sync::Arc::clone(&cache);
    let (entered_tx, entered_rx) = std::sync::mpsc::channel();
    let turn = std::thread::spawn(move || {
        waiting.enter_turn("session").unwrap();
        entered_tx.send(()).unwrap();
        waiting.leave_turn("session");
    });
    assert!(
        entered_rx
            .recv_timeout(std::time::Duration::from_millis(30))
            .is_err()
    );
    cache
        .finish_load("session", Err(("provider unavailable".into(), true)))
        .unwrap();
    entered_rx
        .recv_timeout(std::time::Duration::from_secs(1))
        .unwrap();
    turn.join().unwrap();
    let page = cache.page("session", None, 50).unwrap();
    assert_eq!(page.messages[0].content, "live input");
    assert!(matches!(
        page.history,
        crate::AgentHistoryStatus::Unavailable {
            retryable: true,
            ..
        }
    ));
}

#[test]
fn occupied_history_retains_binding_content_and_admission_until_explicit_recovery() {
    let cache = HistoryCache::default();
    cache
        .try_begin_load("occupied", "original-provider", "/work", false, false)
        .unwrap();
    cache
        .append_input(
            "occupied",
            message("user:kept", SessionEventKind::UserMessage, "kept input"),
        )
        .unwrap();
    let mut source =
        sdable_core::error::ErrorScope::named("agentTransportFailed").message("native rejection");
    source.context["agentSessionAccess"] = serde_json::json!({"reason":"inUse"});
    let source_id = source.error_id().unwrap().to_owned();
    cache
        .finish_load_with_error("occupied", source.into(), true)
        .unwrap();
    let failed = cache.page("occupied", None, 50).unwrap();
    assert_eq!(failed.messages[0].content, "kept input");
    assert_eq!(
        failed.history_error.as_ref().unwrap().completed().data["errorId"],
        source_id
    );
    assert!(
        !cache
            .try_begin_load("occupied", "original-provider", "/work", false, false)
            .unwrap()
            .unwrap()
    );
    cache.enter_turn("occupied").unwrap();
    assert!(
        !cache
            .try_begin_load("occupied", "original-provider", "/work", true, false)
            .unwrap()
            .unwrap()
    );
    cache.leave_turn("occupied");
    assert!(
        cache
            .try_begin_load("independent", "other-provider", "/other", false, false)
            .unwrap()
            .unwrap()
    );
    cache.finish_load("independent", Ok(Vec::new())).unwrap();
    assert!(
        cache
            .try_begin_load("occupied", "original-provider", "/work", true, false)
            .unwrap()
            .unwrap()
    );
    assert!(
        cache
            .try_begin_load("occupied", "original-provider", "/work", true, false)
            .unwrap()
            .is_none()
    );
    let session = cache.session("occupied").unwrap();
    assert_eq!(
        session.lock().unwrap().provider_session_id.as_deref(),
        Some("original-provider")
    );
    cache
        .finish_load(
            "occupied",
            Ok(vec![message(
                "restored",
                SessionEventKind::AssistantMessage,
                "same session restored",
            )]),
        )
        .unwrap();
    let restored = cache.page("occupied", None, 50).unwrap();
    assert!(matches!(
        restored.history,
        crate::AgentHistoryStatus::Loaded
    ));
    assert!(restored.history_error.is_none());
    assert_eq!(restored.messages[0].content, "same session restored");
    assert_eq!(
        failed.history_error.unwrap().completed().data["errorId"],
        source_id
    );
    assert!(
        cache
            .page("occupied", None, 50)
            .unwrap()
            .history_error
            .is_none()
    );
}
