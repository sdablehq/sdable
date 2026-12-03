#![cfg(test)]
use super::tests::stream_part;
use super::*;

fn input(id: &str) -> SessionEvent {
    SessionEvent {
        image_offsets: Vec::new(),
        provider_duration_ms: None,
        provider_turns: Vec::new(),
        images: Vec::new(),
        event_id: id.into(),
        sequence: 0,
        kind: SessionEventKind::UserMessage,
        source: Some(sdable_core::session::SessionMessageSource::Composer),
        content: "调整方向".into(),
        parts: vec![],
        provider_turn_id: None,
        interrupted: false,
        replaces_event_id: None,
    }
}

#[test]
fn duplicate_publication_and_failed_reload_preserve_the_observed_steering_boundary() {
    let cache = HistoryCache::default();
    cache
        .bind_live("session", "provider", "workspace", true)
        .unwrap();
    cache
        .update_assistant(
            "session",
            "assistant",
            &AgentTurnSnapshot {
                acp_message_parts: Default::default(),
                provider_duration_ms: None,
                internal_retry: None,
                provider_turns: Vec::new(),
                native_tool_bindings: Vec::new(),
                tool_invocation_bindings: Vec::new(),
                context_preparation: None,
                parts: vec![stream_part(0, "此前😀")],
            },
        )
        .unwrap();
    cache
        .append_input_at("session", input("steering"), Some("assistant"))
        .unwrap();
    let published = cache.page("session", None, 50).unwrap();
    cache
        .update_assistant(
            "session",
            "assistant",
            &AgentTurnSnapshot {
                acp_message_parts: Default::default(),
                provider_duration_ms: None,
                internal_retry: None,
                provider_turns: Vec::new(),
                native_tool_bindings: Vec::new(),
                tool_invocation_bindings: Vec::new(),
                context_preparation: None,
                parts: vec![stream_part(0, "此前😀随后🧭")],
            },
        )
        .unwrap();
    cache
        .append_input_at("session", input("steering"), Some("assistant"))
        .unwrap();
    cache
        .finish_load(
            "session",
            Err(("Provider history unavailable".into(), true)),
        )
        .unwrap();
    let failed = cache.page("session", None, 50).unwrap();
    assert_eq!(failed.steering_boundaries, published.steering_boundaries);
    assert_eq!(failed.messages.len(), 2);
    assert!(matches!(
        failed.history,
        crate::AgentHistoryStatus::Unavailable { .. }
    ));
    assert!(failed.history_error.is_some());
    assert!(
        cache
            .page("different-session", None, 50)
            .unwrap()
            .steering_boundaries
            .is_empty()
    );
}

#[test]
fn provider_replay_replaces_live_ranges_and_preserves_its_own_message_order() {
    let cache = HistoryCache::default();
    cache
        .bind_live("session", "provider", "workspace", true)
        .unwrap();
    cache
        .append_input_at("session", input("steering"), Some("assistant"))
        .unwrap();
    let observed = cache.page("session", None, 50).unwrap();
    let mut before = input("before");
    before.kind = SessionEventKind::AssistantMessage;
    before.content = "此前".into();
    before.parts = vec![stream_part(0, "此前")];
    before.provider_turn_id = Some("same-provider-turn".into());
    let mut after = before.clone();
    after.event_id = "after".into();
    after.content = "随后".into();
    after.parts = vec![stream_part(0, "随后")];
    cache
        .finish_load("session", Ok(vec![before, input("steering"), after]))
        .unwrap();
    let replay = cache.page("session", None, 50).unwrap();
    assert!(replay.history_snapshot_generation > observed.history_snapshot_generation);
    assert!(replay.steering_boundaries.is_empty());
    assert_eq!(
        replay
            .messages
            .iter()
            .map(|event| event.content.as_str())
            .collect::<Vec<_>>(),
        ["此前", "调整方向", "随后"]
    );
    assert_eq!(
        replay.messages[0].provider_turn_id,
        replay.messages[2].provider_turn_id
    );
    cache
        .append_input_at("session", input("new-steering"), Some("assistant"))
        .unwrap();
    cache
        .bind_live("session", "different-provider", "workspace", true)
        .unwrap();
    let rebound = cache.page("session", None, 50).unwrap();
    assert!(rebound.messages.is_empty());
    assert!(rebound.steering_boundaries.is_empty());
}

#[test]
fn cold_full_replay_and_native_page_publish_their_observed_steering_boundaries() {
    use crate::agent_runtime::{AgentNativeHistoryPage, input_replay::ProjectedHistory};

    for paginated in [false, true] {
        let cache = HistoryCache::default();
        let mut steering = input("provider-steering");
        steering.provider_turn_id = Some("native-turn".into());
        let before = stream_part(0, "此前😀");
        let mut assistant = input("assistant");
        assistant.kind = SessionEventKind::AssistantMessage;
        assistant.content = "此前😀随后".into();
        assistant.parts = vec![stream_part(0, &assistant.content)];
        assistant.provider_turn_id = steering.provider_turn_id.clone();
        let boundary = crate::AgentSteeringBoundary::at_output(
            &steering.event_id,
            &assistant.event_id,
            &[before],
        );
        let publish = |projected| {
            if paginated {
                let request = cache
                    .begin_native_page("session", "provider", "workspace", None, 50, true)
                    .unwrap()
                    .unwrap();
                cache
                    .install_native_page(
                        "session",
                        AgentNativeHistoryPage {
                            request,
                            messages: Vec::new(),
                            native_tool_bindings: Vec::new(),
                            next_cursor: None,
                            backwards_cursor: None,
                            has_earlier: false,
                            range_complete: true,
                        },
                        projected,
                    )
                    .unwrap();
            } else {
                cache.finish_projected_load("session", projected).unwrap();
            }
        };
        let replay = |verified| ProjectedHistory {
            steering_boundaries: if verified {
                BTreeMap::from([(steering.event_id.clone(), boundary.clone())])
            } else {
                BTreeMap::new()
            },
            unverified_input_position_ids: if verified {
                BTreeSet::new()
            } else {
                BTreeSet::from([steering.event_id.clone()])
            },
            messages: vec![assistant.clone(), steering.clone()],
            matched_input_turn_ids: BTreeSet::new(),
            tool_observations: Vec::new(),
            verified_event_ids: BTreeSet::new(),
        };
        publish(replay(false));
        let page = cache.page("session", None, 50).unwrap();
        assert_eq!(page.messages.len(), 2);
        assert_eq!(page.messages[1].content, "调整方向");
        assert!(page.steering_boundaries.is_empty());
        let wire = serde_json::to_value(&page).unwrap();
        assert_eq!(
            wire["unverifiedInputPositionIds"],
            serde_json::json!(["provider-steering"])
        );

        publish(replay(true));
        let page = cache.page("session", None, 50).unwrap();
        assert_eq!(page.messages.len(), 2);
        assert_eq!(page.messages[0].content, "此前😀随后");
        assert_eq!(page.steering_boundaries, [boundary]);
        assert!(page.unverified_input_position_ids.is_empty());
    }
}
