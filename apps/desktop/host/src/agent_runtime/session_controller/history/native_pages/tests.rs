#![cfg(test)]
use super::*;
use sdable_core::session::{
    AgentTurnStatus, SessionId, SessionProviderTurn, SessionSpace, SessionStore, TurnId,
    predefined_message_parts,
};

fn event(id: &str) -> SessionEvent {
    SessionEvent {
        image_offsets: Vec::new(),
        provider_duration_ms: None,
        event_id: id.into(),
        sequence: 0,
        kind: SessionEventKind::AssistantMessage,
        content: id.into(),
        parts: Vec::new(),
        images: Vec::new(),
        source: None,
        provider_turn_id: Some(id.into()),
        provider_turns: Vec::new(),
        interrupted: false,
        replaces_event_id: None,
    }
}
fn install(
    cache: &HistoryCache,
    request: AgentNativeHistoryRequest,
    id: &str,
    next: Option<&str>,
) -> Result<(), ErrorInput> {
    cache.install_native_page(
        "session",
        AgentNativeHistoryPage {
            request,
            messages: Vec::new(),
            native_tool_bindings: Vec::new(),
            next_cursor: next.map(str::to_owned),
            backwards_cursor: None,
            has_earlier: next.is_some(),
            range_complete: true,
        },
        crate::agent_runtime::input_replay::ProjectedHistory {
            steering_boundaries: Default::default(),
            unverified_input_position_ids: Default::default(),
            matched_input_turn_ids: Default::default(),
            tool_observations: Vec::new(),
            messages: vec![event(id)],
            verified_event_ids: BTreeSet::new(),
        },
    )
}

#[test]
fn local_display_cursor_is_served_without_a_native_read() {
    let cache = HistoryCache::default();
    assert!(
        cache
            .try_begin_load("session", "provider", "/work", false, false)
            .unwrap()
            .expect("no competing history reader")
    );
    cache
        .finish_load("session", Ok(vec![event("one"), event("two")]))
        .unwrap();
    let cursor = cache
        .page("session", None, 1)
        .unwrap()
        .before_cursor
        .expect("local display boundary");
    assert!(
        cache
            .begin_native_page("session", "provider", "/work", Some(&cursor), 1, false)
            .unwrap()
            .is_none(),
        "a local display cursor never starts a Provider read"
    );
    assert_eq!(
        cache
            .page("session", Some(&cursor), 1)
            .unwrap()
            .messages
            .len(),
        1
    );
}

#[test]
fn native_pages_keep_original_cursors_and_prepend_only_the_requested_page() {
    let cache = HistoryCache::default();
    let first = cache
        .begin_native_page("session", "provider", "/work", None, 2, false)
        .unwrap()
        .unwrap();
    install(&cache, first, "later", Some("opaque:native:older")).unwrap();
    let first_page = cache.page("session", None, 2).unwrap();
    assert_eq!(
        first_page.before_cursor.as_deref(),
        Some("opaque:native:older")
    );
    let older = cache
        .begin_native_page(
            "session",
            "provider",
            "/work",
            Some("opaque:native:older"),
            2,
            false,
        )
        .unwrap()
        .unwrap();
    assert_eq!(older.cursor.as_deref(), Some("opaque:native:older"));
    install(&cache, older, "earlier", None).unwrap();
    assert_eq!(
        cache
            .page("session", Some("opaque:native:older"), 2)
            .unwrap()
            .messages[0]
            .event_id,
        "earlier"
    );
    assert_eq!(
        cache.page("session", None, 2).unwrap().messages[0].event_id,
        "later"
    );
    assert_eq!(
        cache
            .messages("session")
            .unwrap()
            .0
            .iter()
            .map(|event| event.event_id.as_str())
            .collect::<Vec<_>>(),
        ["earlier", "later"]
    );
}

#[test]
fn failure_settles_its_request_and_keeps_the_valid_window_and_cursor() {
    let cache = HistoryCache::default();
    let first = cache
        .begin_native_page("session", "provider", "/work", None, 2, false)
        .unwrap()
        .unwrap();
    install(&cache, first, "existing", Some("older")).unwrap();
    let request = cache
        .begin_native_page("session", "provider", "/work", Some("older"), 2, false)
        .unwrap()
        .unwrap();
    cache
        .native_page_failed("session", &request, "Actual native failure".into(), true)
        .unwrap();
    assert_eq!(
        cache.page("session", None, 2).unwrap().messages[0].event_id,
        "existing"
    );
    assert!(
        cache
            .page("session", Some("older"), 2)
            .unwrap_err()
            .as_error()
            .to_string()
            .contains("Actual native failure")
    );
    assert!(
        cache
            .begin_native_page("session", "provider", "/work", Some("older"), 2, true)
            .unwrap()
            .is_some()
    );
}

#[test]
fn departed_result_cannot_replace_the_new_provider_window() {
    let cache = HistoryCache::default();
    let old = cache
        .begin_native_page("session", "old-provider", "/work", None, 2, false)
        .unwrap()
        .unwrap();
    let current = cache
        .begin_native_page("session", "new-provider", "/work", None, 2, false)
        .unwrap()
        .unwrap();
    install(&cache, current, "new", None).unwrap();
    assert!(install(&cache, old, "old", None).is_err());
    assert_eq!(
        cache.page("session", None, 2).unwrap().messages[0].event_id,
        "new"
    );
}

#[test]
fn native_reads_share_turn_admission_and_reject_content_replaced_during_a_read() {
    let cache = HistoryCache::default();
    cache
        .bind_live("session", "provider", "/work", false)
        .unwrap();
    cache.enter_turn("session").unwrap();
    assert!(
        cache
            .begin_native_page("session", "provider", "/work", None, 2, false)
            .unwrap()
            .is_none()
    );
    cache.leave_turn("session");
    let request = cache
        .begin_native_page("session", "provider", "/work", None, 2, false)
        .unwrap()
        .unwrap();
    cache
        .append_input("session", event("new-live-content"))
        .unwrap();
    assert!(install(&cache, request.clone(), "stale", None).is_err());
    cache
        .native_page_failed("session", &request, "Superseded source page".into(), true)
        .unwrap();
    assert_eq!(
        cache.messages("session").unwrap().0[0].event_id,
        "new-live-content"
    );
    cache.enter_turn("session").unwrap();
    cache.leave_turn("session");
}

#[test]
fn failed_refresh_keeps_the_existing_latest_window_and_reports_status() {
    let cache = HistoryCache::default();
    let first = cache
        .begin_native_page("session", "provider", "/work", None, 2, false)
        .unwrap()
        .unwrap();
    install(&cache, first, "existing", Some("older")).unwrap();
    let refresh = cache
        .begin_native_page("session", "provider", "/work", None, 2, true)
        .unwrap()
        .unwrap();
    cache
        .native_page_failed("session", &refresh, "refresh failed".into(), true)
        .unwrap();
    let page = cache.page("session", None, 2).unwrap();
    assert_eq!(page.messages[0].event_id, "existing");
    assert!(matches!(
        page.history,
        crate::AgentHistoryStatus::Unavailable { .. }
    ));
    assert!(
        cache
            .begin_native_page("session", "provider", "/work", None, 2, true)
            .unwrap()
            .is_some(),
        "the failed refresh released its loading marker"
    );
}

#[test]
fn replayed_part_keeps_known_failure_and_earlier_fields() {
    use sdable_core::session::{
        SessionMessagePart, SessionMessagePartKind, SessionMessagePartStatus,
    };
    let previous = SessionMessagePart {
        provider_turn_id: Some("native:turn".into()),
        provider_item_id: Some("item".into()),
        activity_kind: None,
        message_phase: None,
        id: "tool".into(),
        kind: SessionMessagePartKind::ToolCall,
        text: "diagnostic".into(),
        content: None,
        tool_name: Some("Read".into()),
        tool_data: None,
        arguments: Some("{\"path\":\"a\"}".into()),
        arguments_truncated: false,
        result: Some("failure detail".into()),
        result_truncated: false,
        action_execution_id: None,
        status: SessionMessagePartStatus::Failed,
    };
    let incoming = SessionMessagePart {
        provider_turn_id: None,
        provider_item_id: None,
        activity_kind: None,
        message_phase: None,
        id: "tool".into(),
        kind: SessionMessagePartKind::ToolCall,
        text: String::new(),
        content: None,
        tool_name: None,
        tool_data: None,
        arguments: None,
        arguments_truncated: false,
        result: None,
        result_truncated: false,
        action_execution_id: None,
        status: SessionMessagePartStatus::Incomplete,
    };
    let merged = super::merge_replayed_part(&previous, incoming);
    assert_eq!(merged.status, SessionMessagePartStatus::Failed);
    assert_eq!(merged.arguments.as_deref(), Some("{\"path\":\"a\"}"));
    assert_eq!(merged.result.as_deref(), Some("failure detail"));
    assert_eq!(merged.text, "diagnostic");
    assert_eq!(merged.tool_name.as_deref(), Some("Read"));
    assert_eq!(merged.provider_turn_id.as_deref(), Some("native:turn"));
}

#[test]
fn a_native_turn_page_returns_every_message_even_when_the_native_limit_is_smaller() {
    let cache = HistoryCache::default();
    let request = cache
        .begin_native_page("session", "provider", "/work", None, 1, false)
        .unwrap()
        .unwrap();
    let page = AgentNativeHistoryPage {
        request,
        messages: Vec::new(),
        native_tool_bindings: Vec::new(),
        next_cursor: Some("older".into()),
        backwards_cursor: None,
        has_earlier: true,
        range_complete: true,
    };
    cache
        .install_native_page(
            "session",
            page,
            crate::agent_runtime::input_replay::ProjectedHistory {
                steering_boundaries: Default::default(),
                unverified_input_position_ids: Default::default(),
                matched_input_turn_ids: Default::default(),
                tool_observations: Vec::new(),
                messages: vec![event("user"), event("assistant")],
                verified_event_ids: BTreeSet::new(),
            },
        )
        .unwrap();
    let page = cache.page("session", None, 1).unwrap();
    assert_eq!(
        page.messages
            .iter()
            .map(|event| event.event_id.as_str())
            .collect::<Vec<_>>(),
        ["user", "assistant"]
    );
    assert_eq!(page.before_cursor.as_deref(), Some("older"));
}

#[test]
fn older_native_turns_of_one_core_output_precede_newer_parts_and_retry_without_duplicates() {
    let mut store = SessionStore::default();
    let sid = store
        .open_global_session(
            &sdable_core::ProjectId::from("project".to_owned()),
            SessionSpace::Changes,
            "codex".into(),
            "open".into(),
        )
        .unwrap()
        .id;
    store
        .record_provider_session(&sid, "provider".into(), "/work".into())
        .unwrap();
    let tid = TurnId::from("core-turn".to_owned());
    store
        .begin_turn(
            tid.clone(),
            &sid,
            "model".into(),
            None,
            None,
            None,
            "fingerprint".into(),
            "core-output".into(),
            1,
        )
        .unwrap();
    let turns = ["native-a", "native-b"].map(|id| SessionProviderTurn {
        provider_turn_id: id.into(),
        started_at_ms: Some(if id == "native-a" { 1000 } else { 2000 }),
        completed_at_ms: Some(if id == "native-a" { 1500 } else { 2500 }),
        duration_ms: Some(500),
    });
    store
        .record_provider_turns(&tid, "provider", &turns)
        .unwrap();
    store
        .finish_turn(&tid, AgentTurnStatus::Completed, None, None, 3)
        .unwrap();

    let cache = HistoryCache::default();
    let install_turn =
        |request: AgentNativeHistoryRequest, turn: &SessionProviderTurn, next: Option<&str>| {
            let mut message = event(&turn.provider_turn_id);
            message.parts = predefined_message_parts(&message.event_id, &message.content);
            for part in &mut message.parts {
                part.provider_turn_id = Some(turn.provider_turn_id.clone());
                part.provider_item_id = Some(part.id.clone());
            }
            message.provider_turns = vec![turn.clone()];
            let projected = crate::agent_runtime::input_replay::project_replayed_inputs(
                &sid,
                vec![crate::agent_runtime::ReplayedMessage {
                    provider: crate::agent_runtime::providers::AcpProviderId::Custom,
                    input_claim: None,
                    input_match: None,
                    tool_invocation_bindings: Vec::new(),
                    provider_session_id: Some("provider".into()),
                    event: message,
                    message_id: None,
                    user_content: Vec::new(),
                }],
                &store,
            )
            .unwrap();
            assert_eq!(projected.messages[0].event_id, "core-output");
            cache
                .install_native_page(
                    sid.as_str(),
                    AgentNativeHistoryPage {
                        request,
                        messages: Vec::new(),
                        native_tool_bindings: Vec::new(),
                        next_cursor: next.map(str::to_owned),
                        backwards_cursor: None,
                        has_earlier: next.is_some(),
                        range_complete: true,
                    },
                    projected,
                )
                .unwrap();
        };
    let begin = |cursor: Option<&str>, retry| {
        cache
            .begin_native_page(sid.as_str(), "provider", "/work", cursor, 1, retry)
            .unwrap()
            .unwrap()
    };
    install_turn(begin(None, false), &turns[1], Some("older"));
    install_turn(begin(Some("older"), false), &turns[0], None);

    let assert_order = |sid: &SessionId| {
        let messages = cache.messages(sid.as_str()).unwrap().0;
        assert_eq!(messages.len(), 1);
        assert_eq!(messages[0].event_id, "core-output");
        assert_eq!(messages[0].content, "native-anative-b");
        assert_eq!(messages[0].provider_turns, turns);
        assert_eq!(
            messages[0]
                .parts
                .iter()
                .map(|part| part.provider_turn_id.as_deref())
                .collect::<Vec<_>>(),
            [Some("native-a"), Some("native-b")]
        );
    };
    assert_order(&sid);
    install_turn(begin(Some("older"), true), &turns[0], None);
    install_turn(begin(None, true), &turns[1], Some("older"));
    assert_order(&sid);
}

#[test]
fn corrected_turn_invalidates_native_windows_failures_and_inflight_results() {
    let cache = HistoryCache::default();
    let original = cache
        .begin_native_page("session", "provider", "/work", None, 2, false)
        .unwrap()
        .unwrap();
    install(
        &cache,
        original.clone(),
        "old-assistant",
        Some("old-cursor"),
    )
    .unwrap();
    let failed = cache
        .begin_native_page("session", "provider", "/work", Some("old-cursor"), 2, false)
        .unwrap()
        .unwrap();
    cache
        .native_page_failed("session", &failed, "old failure".into(), true)
        .unwrap();
    let mut corrected = event("corrected-user");
    corrected.kind = SessionEventKind::UserMessage;
    cache
        .replace_corrected_turn(
            "session",
            "old-user",
            "old-assistant",
            corrected,
            "corrected-assistant",
        )
        .unwrap();
    let page = cache.page("session", None, 2).unwrap();
    assert_eq!(page.messages[0].event_id, "corrected-user");
    assert!(page.history_error.is_none());
    let fresh = cache
        .begin_native_page("session", "provider", "/work", None, 2, false)
        .unwrap()
        .unwrap();
    assert_ne!(fresh.window_generation, original.window_generation);
    assert!(install(&cache, original, "stale-assistant", None).is_err());
    install(&cache, fresh, "corrected-assistant", None).unwrap();
    assert_eq!(
        cache.page("session", None, 2).unwrap().messages[0].event_id,
        "corrected-assistant"
    );
}

#[path = "commit_tests.rs"]
mod commit_tests;
