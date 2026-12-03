#![cfg(test)]
use super::*;
use crate::agents::AgentToolInvocationBinding;
use sdable_core::session::{InteractionKind, SessionProviderTurn};
use serde_json::json;

#[test]
fn claude_replay_keeps_a_message_split_across_intervals_unknown() {
    let mut store = SessionStore::default();
    let id = session(&mut store, "claude-cross-interval");
    let first = ordinary_input(
        &mut store,
        &id,
        "first",
        AgentTurnStatus::Completed,
        SessionMessageSource::Composer,
    );
    let second = ordinary_input(
        &mut store,
        &id,
        "second",
        AgentTurnStatus::Completed,
        SessionMessageSource::Composer,
    );
    store
        .record_provider_duration(&TurnId::from("first".to_owned()), "provider", Some(1_000))
        .unwrap();
    store
        .record_provider_duration(&TurnId::from("second".to_owned()), "provider", Some(2_000))
        .unwrap();
    let result = project_replayed_inputs(
        &id,
        replay_as(
            vec![
                matched_chunk("one", "uuid-1", &id, "first", &first),
                json!({"sessionUpdate":"agent_message_chunk","messageId":"same",
                    "content":{"type":"text","text":"before"}}),
                matched_chunk("two", "uuid-2", &id, "second", &second),
                json!({"sessionUpdate":"agent_message_chunk","messageId":"same",
                    "content":{"type":"text","text":"after"}}),
            ],
            AcpProviderId::Claude,
        ),
        &store,
    )
    .unwrap();
    assert_eq!(
        result
            .messages
            .iter()
            .map(|event| event.event_id.as_str())
            .collect::<Vec<_>>(),
        [
            "provider-history:0",
            "provider-history:1",
            "provider-history:2",
            "provider-history:3",
        ],
        "one native assistant message spanning two owned intervals cannot choose a Core Turn"
    );
    assert!(
        !result
            .verified_event_ids
            .iter()
            .any(|event_id| event_id.starts_with("assistant:"))
    );
}

#[test]
fn claude_replay_attributes_output_with_a_resolved_tool_binding_to_the_same_turn() {
    let mut store = SessionStore::default();
    let id = session(&mut store, "claude-tool-interval");
    let turn_id = TurnId::from("first".to_owned());
    store
        .begin_turn(
            turn_id.clone(),
            &id,
            "model".into(),
            None,
            None,
            None,
            "sha256:first".into(),
            "assistant:first".into(),
            1,
        )
        .unwrap();
    let event_id = "user:first".to_owned();
    store
        .admit_human_anchor(
            &id,
            &turn_id,
            &event_id,
            SessionAnchorKind::UserMessage,
            SessionMessageSource::Composer,
            "first",
        )
        .unwrap();
    store
        .submit_interaction(
            "call",
            &id,
            Some(&turn_id),
            InteractionKind::Questions,
            json!({}),
            false,
        )
        .unwrap();
    store
        .record_interaction_source("call", &id, "call")
        .unwrap();
    store
        .record_provider_turns(
            &turn_id,
            "provider",
            &[SessionProviderTurn {
                provider_turn_id: "native".into(),
                started_at_ms: None,
                completed_at_ms: None,
                duration_ms: None,
            }],
        )
        .unwrap();
    store
        .bind_tool_source(&id, &turn_id, "call", "provider", "native", "tool")
        .unwrap();
    store
        .record_provider_duration(&turn_id, "provider", Some(4_321))
        .unwrap();
    store
        .finish_turn(&turn_id, AgentTurnStatus::Completed, None, None, 2)
        .unwrap();
    let mut messages = replay_as(
        vec![
            matched_chunk("question", "uuid-1", &id, "first", &event_id),
            json!({"sessionUpdate":"agent_message_chunk","messageId":"a",
                "content":{"type":"text","text":"reply"}}),
        ],
        AcpProviderId::Claude,
    );
    messages[1]
        .tool_invocation_bindings
        .push(AgentToolInvocationBinding {
            invocation_id: "call".into(),
            part_id: "acp-message:a".into(),
        });
    let result = project_replayed_inputs(&id, messages, &store).unwrap();
    assert_eq!(result.messages[1].event_id, "assistant:first");
    assert_eq!(result.messages[1].provider_duration_ms, Some(4_321));
}

#[test]
fn claude_replay_keeps_output_unknown_when_an_anchor_has_multiple_message_candidates() {
    let mut store = SessionStore::default();
    let id = session(&mut store, "claude-ambiguous-anchor");
    let event_id = ordinary_input(
        &mut store,
        &id,
        "ambiguous",
        AgentTurnStatus::Completed,
        SessionMessageSource::Composer,
    );
    let result = project_replayed_inputs(
        &id,
        replay_as(
            vec![
                matched_chunk("one", "uuid-1", &id, "ambiguous", &event_id),
                matched_chunk("one again", "uuid-2", &id, "ambiguous", &event_id),
                json!({"sessionUpdate":"agent_message_chunk","messageId":"a",
                    "content":{"type":"text","text":"answer"}}),
            ],
            AcpProviderId::Claude,
        ),
        &store,
    )
    .unwrap();
    assert_eq!(
        result
            .messages
            .iter()
            .map(|event| event.event_id.as_str())
            .collect::<Vec<_>>(),
        [
            "provider-history:0",
            "provider-history:1",
            "provider-history:2",
        ],
        "two native messages claiming one anchor cannot choose a Core Turn"
    );
    assert!(result.matched_input_turn_ids.is_empty());
    assert!(result.verified_event_ids.is_empty());
}

#[test]
fn claude_replay_keeps_same_turn_appended_inputs_attributed_and_ordered() {
    let mut store = SessionStore::default();
    let id = session(&mut store, "claude-same-turn-appended");
    let turn_id = TurnId::from("same".to_owned());
    store
        .begin_turn(
            turn_id.clone(),
            &id,
            "model".into(),
            None,
            None,
            None,
            "sha256:same".into(),
            "assistant:same".into(),
            1,
        )
        .unwrap();
    for event_id in ["user:first", "user:appended"] {
        store
            .admit_human_anchor(
                &id,
                &turn_id,
                event_id,
                SessionAnchorKind::UserMessage,
                SessionMessageSource::Composer,
                event_id,
            )
            .unwrap();
    }
    store
        .record_provider_duration(&turn_id, "provider", Some(7_000))
        .unwrap();
    store
        .finish_turn(&turn_id, AgentTurnStatus::Completed, None, None, 2)
        .unwrap();
    let result = project_replayed_inputs(
        &id,
        replay_as(
            vec![
                matched_chunk("first", "uuid-1", &id, "same", "user:first"),
                json!({"sessionUpdate":"agent_message_chunk","messageId":"a",
                    "content":{"type":"text","text":"before"}}),
                matched_chunk("appended", "uuid-2", &id, "same", "user:appended"),
                json!({"sessionUpdate":"agent_message_chunk","messageId":"b",
                    "content":{"type":"text","text":"after"}}),
            ],
            AcpProviderId::Claude,
        ),
        &store,
    )
    .unwrap();
    assert_eq!(
        result
            .messages
            .iter()
            .map(|event| event.event_id.as_str())
            .collect::<Vec<_>>(),
        ["provider-history:0", "assistant:same", "provider-history:2",],
        "both verified inputs keep their Core Turn while the merged output stays one event"
    );
    let assistant = &result.messages[1];
    assert_eq!(assistant.provider_duration_ms, Some(7_000));
    assert_eq!(
        assistant
            .parts
            .iter()
            .map(|part| part.text.as_str())
            .collect::<Vec<_>>(),
        ["before", "after"],
        "same-turn segments keep the returned part order"
    );
    assert!(result.verified_event_ids.contains("assistant:same"));
    let boundary = result
        .steering_boundaries
        .get("provider-history:2")
        .expect("the appended verified input keeps its observed boundary");
    assert_eq!(boundary.assistant_event_id, "assistant:same");
    assert_eq!(boundary.user_event_id, "provider-history:2");
    assert_eq!(
        boundary
            .parts
            .iter()
            .map(|part| (part.part_id.as_str(), part.text_offset_utf16))
            .collect::<Vec<_>>(),
        [("acp-message:a", "before".encode_utf16().count())],
        "the appended input is placed after the output observed before it"
    );
}
