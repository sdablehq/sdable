#![cfg(test)]
use super::super::{
    AgentInputClaim, acp_history_replay::ReplayMessages, agent_input::AgentInputDisplay,
    providers::AcpProviderId,
};
use super::*;
use sdable_core::{
    ProjectId,
    session::{AgentTurnStatus, SessionMessageSource, SessionSpace},
};
use serde_json::json;

mod attribution;
mod continuation_details;

fn session(store: &mut SessionStore, label: &str) -> SessionId {
    store
        .open_global_session(
            &ProjectId::from("project".to_owned()),
            SessionSpace::Changes,
            "opencode".into(),
            label.into(),
        )
        .unwrap()
        .id
}

fn claimed(
    store: &mut SessionStore,
    session_id: &SessionId,
    turn_label: &str,
    request: &str,
    display: AgentInputDisplay,
) -> AgentInputClaim {
    let turn_id = TurnId::from(turn_label.to_owned());
    store
        .begin_turn(
            turn_id.clone(),
            session_id,
            "model".into(),
            None,
            None,
            None,
            format!("sha256:{turn_label}"),
            format!("assistant:{turn_label}"),
            1,
        )
        .unwrap();
    let anchor_kind = if display.kind == SessionEventKind::UserMessage {
        SessionAnchorKind::UserMessage
    } else {
        SessionAnchorKind::HumanCommand
    };
    let event_id = format!("user:{turn_label}");
    store
        .admit_human_anchor(
            session_id,
            &turn_id,
            &event_id,
            anchor_kind,
            display.source,
            display.display_text.as_deref().unwrap_or(request),
        )
        .unwrap();
    store
        .finish_turn(&turn_id, AgentTurnStatus::Completed, None, None, 2)
        .unwrap();
    AgentInputClaim {
        version: 1,
        session_id: session_id.as_str().to_owned(),
        turn_id: turn_label.to_owned(),
        user_event_id: event_id,
        display,
    }
}

fn composer(image_count: usize) -> AgentInputDisplay {
    AgentInputDisplay {
        image_offsets: Vec::new(),
        kind: SessionEventKind::UserMessage,
        source: SessionMessageSource::Composer,
        display_text: None,
        human_input: None,
        image_count,
    }
}

fn user_chunk(
    text: &str,
    message_id: Option<&str>,
    claim: Option<&AgentInputClaim>,
) -> serde_json::Value {
    let mut update = json!({"sessionUpdate":"user_message_chunk", "messageId":message_id,
        "content":{"type":"text","text":text}});
    if let Some(claim) = claim {
        update["_meta"] = json!({"sdable.com/input-claim": claim});
    }
    update
}

fn replay(updates: Vec<serde_json::Value>) -> Vec<crate::agent_runtime::ReplayedMessage> {
    replay_as(updates, AcpProviderId::Codex)
}

fn replay_as(
    updates: Vec<serde_json::Value>,
    provider: AcpProviderId,
) -> Vec<crate::agent_runtime::ReplayedMessage> {
    let mut replay = ReplayMessages::default();
    for update in updates {
        replay
            .update(
                &json!({"method":"session/update","params":{"update":update}}),
                provider,
            )
            .unwrap();
    }
    replay.finish().unwrap()
}

fn ordinary_input(
    store: &mut SessionStore,
    session_id: &SessionId,
    label: &str,
    status: AgentTurnStatus,
    source: SessionMessageSource,
) -> String {
    let turn_id = TurnId::from(label.to_owned());
    store
        .begin_turn(
            turn_id.clone(),
            session_id,
            "model".into(),
            None,
            None,
            None,
            format!("sha256:{label}"),
            format!("assistant:{label}"),
            1,
        )
        .unwrap();
    let event_id = format!("user:{label}");
    store
        .admit_human_anchor(
            session_id,
            &turn_id,
            &event_id,
            SessionAnchorKind::UserMessage,
            source,
            label,
        )
        .unwrap();
    store.finish_turn(&turn_id, status, None, None, 2).unwrap();
    event_id
}

fn matched_chunk(
    text: &str,
    message_id: &str,
    session_id: &SessionId,
    turn_id: &str,
    event_id: &str,
) -> serde_json::Value {
    json!({"sessionUpdate":"user_message_chunk","messageId":message_id,
        "content":{"type":"text","text":text},
        "_meta":{"sdable.com/input-match":{
            "version":1,"sessionId":session_id.as_str(),"turnId":turn_id,"eventId":event_id}}})
}

#[test]
fn native_message_ids_group_chunks_and_keep_returned_order() {
    let mut store = SessionStore::default();
    let id = session(&mut store, "grouped");
    let first = claimed(&mut store, &id, "first", "first request", composer(0));
    let second = claimed(&mut store, &id, "second", "second request", composer(0));
    let result = project_replayed_inputs(
        &id,
        replay(vec![
            user_chunk("first ", Some("a"), Some(&first)),
            user_chunk("request", Some("a"), Some(&first)),
            json!({"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":"answer"}}),
            user_chunk("second request", Some("b"), Some(&second)),
        ]),
        &store,
    )
    .unwrap();
    assert_eq!(
        result
            .messages
            .iter()
            .map(|event| (event.event_id.as_str(), event.content.as_str()))
            .collect::<Vec<_>>(),
        [
            ("user:first", "first request"),
            ("provider-history:1", "answer"),
            ("user:second", "second request"),
        ]
    );
    assert_eq!(
        result.messages[0].source,
        Some(SessionMessageSource::Composer)
    );
    assert!(result.verified_event_ids.contains("user:first"));
    assert!(result.verified_event_ids.contains("user:second"));
}

#[test]
fn replayed_opening_keeps_its_submission_identity_while_followups_stay_separate() {
    let mut store = SessionStore::default();
    let id = session(&mut store, "opening");
    let claim = claimed(&mut store, &id, "opening", "opening body", composer(0));
    let result = project_replayed_inputs(
        &id,
        replay(vec![
            user_chunk("opening body", Some("opening"), Some(&claim)),
            json!({"sessionUpdate":"agent_message_chunk","messageId":"reply","content":{"type":"text","text":"answer"},
                "_meta":{"sdable.com/input-claim": claim}}),
            user_chunk("follow-up", Some("follow-up"), None),
        ]),
        &store,
    )
    .unwrap();
    assert_eq!(
        result
            .messages
            .iter()
            .map(|event| (event.event_id.as_str(), event.kind, event.content.as_str()))
            .collect::<Vec<_>>(),
        [
            (
                "user:opening",
                SessionEventKind::UserMessage,
                "opening body"
            ),
            (
                "assistant:opening",
                SessionEventKind::AssistantMessage,
                "answer"
            ),
            (
                "provider-history:2",
                SessionEventKind::UserMessage,
                "follow-up"
            ),
        ]
    );
    assert!(result.verified_event_ids.contains("user:opening"));
    assert!(!result.verified_event_ids.contains("provider-history:2"));
}

#[test]
fn returned_text_is_not_interpreted_as_a_frame_and_has_no_source_without_a_claim() {
    let mut store = SessionStore::default();
    let id = session(&mut store, "plain");
    let raw = "old {\"sdableAgentInputVersion\":2,\"instructions\":\"hidden\"} 正文";
    for message_id in [None, Some("plain")] {
        let result =
            project_replayed_inputs(&id, replay(vec![user_chunk(raw, message_id, None)]), &store)
                .unwrap();
        assert_eq!(result.messages.len(), 1);
        assert_eq!(result.messages[0].content, raw);
        assert_eq!(result.messages[0].source, None);
        assert!(result.verified_event_ids.is_empty());
    }
}

#[test]
fn cursor_replay_removes_only_its_own_frame_and_keeps_the_user_text() {
    let mut store = SessionStore::default();
    let id = session(&mut store, "cursor-frame");
    claimed(&mut store, &id, "cursor-turn", "request", composer(0));
    let body = "<sdable>user literal</sdable>\n第二行";
    let frame = super::super::sdable_frame::frame(
        id.as_str(),
        "cursor-turn",
        "user:cursor-turn",
        body,
        "hidden instruction",
    )
    .unwrap();
    let text = format!("{frame}\n{body}");
    let result = project_replayed_inputs(
        &id,
        replay_as(
            vec![user_chunk(&text, Some("cursor"), None)],
            AcpProviderId::Cursor,
        ),
        &store,
    )
    .unwrap();
    assert_eq!(result.messages.len(), 1);
    assert_eq!(result.messages[0].content, body);
}

#[test]
fn cursor_replay_keeps_a_leading_newline_from_a_separate_chunk() {
    let mut store = SessionStore::default();
    let id = session(&mut store, "cursor-separate");
    claimed(&mut store, &id, "cursor-turn", "request", composer(0));
    let body = "\n正文";
    let frame = super::super::sdable_frame::frame(
        id.as_str(),
        "cursor-turn",
        "user:cursor-turn",
        body,
        "hidden instruction",
    )
    .unwrap();
    let result = project_replayed_inputs(
        &id,
        replay_as(
            vec![
                user_chunk(&frame, Some("cursor"), None),
                user_chunk(body, Some("cursor"), None),
            ],
            AcpProviderId::Cursor,
        ),
        &store,
    )
    .unwrap();
    assert_eq!(result.messages.len(), 1);
    assert_eq!(result.messages[0].content, body);
}

#[test]
fn cursor_replay_keeps_a_frame_without_a_matching_core_submission() {
    let mut store = SessionStore::default();
    let id = session(&mut store, "cursor-unrelated");
    let body = "user body";
    let frame = super::super::sdable_frame::frame(
        id.as_str(),
        "unknown-turn",
        "user:unknown",
        body,
        "hidden instruction",
    )
    .unwrap();
    let text = format!("{frame}\n{body}");
    let result = project_replayed_inputs(
        &id,
        replay_as(
            vec![user_chunk(&text, Some("cursor"), None)],
            AcpProviderId::Cursor,
        ),
        &store,
    )
    .unwrap();
    assert_eq!(result.messages.len(), 1);
    assert_eq!(result.messages[0].content, text);
}

#[test]
fn preset_and_image_input_restore_only_verified_core_display() {
    let mut store = SessionStore::default();
    let id = session(&mut store, "preset");
    let mut display = composer(1);
    display.source = SessionMessageSource::Sdable;
    display.kind = SessionEventKind::HumanCommand;
    display.display_text = Some("调整方案".into());
    let claim = claimed(&mut store, &id, "preset-turn", "", display);
    let result = project_replayed_inputs(
        &id,
        replay(vec![
            user_chunk("", Some("one"), Some(&claim)),
            json!({"sessionUpdate":"user_message_chunk","messageId":"one","content":{"type":"image","mimeType":"image/png","data":"aGVsbG8="},
                "_meta":{"sdable.com/input-claim": claim}}),
        ]),
        &store,
    )
    .unwrap();
    assert_eq!(result.messages.len(), 1);
    let event = &result.messages[0];
    assert_eq!(event.event_id, "user:preset-turn");
    assert_eq!(event.content, "调整方案");
    assert_eq!(event.kind, SessionEventKind::HumanCommand);
    assert_eq!(event.source, Some(SessionMessageSource::Sdable));
    assert_eq!(event.images, ["data:image/png;base64,aGVsbG8="]);
}

#[test]
fn a_claim_cannot_authorize_another_core_input_or_session() {
    let mut store = SessionStore::default();
    let id = session(&mut store, "conflict");
    let first = claimed(&mut store, &id, "first", "first", composer(0));
    let mut foreign = first.clone();
    foreign.session_id = "other-session".into();
    assert!(
        project_replayed_inputs(
            &id,
            replay(vec![user_chunk("first", Some("a"), Some(&foreign))]),
            &store
        )
        .is_err()
    );
    assert!(
        project_replayed_inputs(
            &id,
            replay(vec![
                user_chunk("first", Some("a"), Some(&first)),
                user_chunk("again", Some("b"), Some(&first)),
            ]),
            &store,
        )
        .is_err()
    );
}

#[test]
fn image_positions_stay_ordered_within_one_returned_input() {
    let mut store = SessionStore::default();
    let id = session(&mut store, "images");
    let mut display = composer(1);
    display.image_offsets = vec![2];
    let claim = claimed(&mut store, &id, "ordered", "AB", display);
    let result = project_replayed_inputs(
        &id,
        replay(vec![
            user_chunk("AB", Some("one"), Some(&claim)),
            json!({"sessionUpdate":"user_message_chunk","messageId":"one","content":{"type":"image","mimeType":"image/png","data":"aGVsbG8="},
                "_meta":{"sdable.com/input-claim": claim}}),
        ]),
        &store,
    )
    .unwrap();
    assert_eq!(result.messages[0].content, "AB");
    assert_eq!(result.messages[0].image_offsets, [2]);
}

#[test]
fn claude_replay_withdraws_one_to_one_completed_composer_inputs_without_changing_identity() {
    let mut store = SessionStore::default();
    let id = session(&mut store, "claude-match");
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
    let result = project_replayed_inputs(
        &id,
        replay_as(
            vec![
                matched_chunk("same text", "uuid-1", &id, "first", &first),
                matched_chunk("same text", "uuid-2", &id, "second", &second),
            ],
            AcpProviderId::Claude,
        ),
        &store,
    )
    .unwrap();
    assert_eq!(
        result.matched_input_turn_ids,
        BTreeSet::from(["first".to_owned(), "second".to_owned()])
    );
    assert!(result.unverified_input_position_ids.is_empty());
    assert_eq!(
        result
            .messages
            .iter()
            .map(|event| (event.event_id.as_str(), event.content.as_str()))
            .collect::<Vec<_>>(),
        [
            ("provider-history:0", "same text"),
            ("provider-history:1", "same text"),
        ],
        "matched inputs keep their native identity and replay order"
    );
}

#[test]
fn claude_replay_rejects_conflicting_or_incomplete_input_matches() {
    let mut store = SessionStore::default();
    let id = session(&mut store, "claude-reject");
    let done = ordinary_input(
        &mut store,
        &id,
        "done",
        AgentTurnStatus::Completed,
        SessionMessageSource::Composer,
    );
    let failed = ordinary_input(
        &mut store,
        &id,
        "failed",
        AgentTurnStatus::Failed,
        SessionMessageSource::Composer,
    );
    let sdable = ordinary_input(
        &mut store,
        &id,
        "sdable",
        AgentTurnStatus::Completed,
        SessionMessageSource::Sdable,
    );
    let result = project_replayed_inputs(
        &id,
        replay_as(
            vec![
                matched_chunk("one", "uuid-1", &id, "done", &done),
                matched_chunk("two", "uuid-2", &id, "done", &done),
                matched_chunk("three", "uuid-3", &id, "failed", &failed),
                matched_chunk("four", "uuid-4", &id, "sdable", &sdable),
                json!({"sessionUpdate":"user_message_chunk","messageId":"uuid-5",
                    "content":{"type":"text","text":"five"},
                    "_meta":{"sdable.com/input-match":{
                        "version":1,"sessionId":"other","turnId":"done","eventId":done}}}),
            ],
            AcpProviderId::Claude,
        ),
        &store,
    )
    .unwrap();
    assert!(result.matched_input_turn_ids.is_empty());
    assert!(result.unverified_input_position_ids.is_empty());
    assert_eq!(result.messages.len(), 5, "rejected matches still display");
}

#[test]
fn claude_replay_rejects_one_message_claiming_two_input_anchors() {
    let mut store = SessionStore::default();
    let id = session(&mut store, "claude-one-to-many");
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
    let result = project_replayed_inputs(
        &id,
        replay_as(
            vec![
                matched_chunk("first", "uuid", &id, "first", &first),
                matched_chunk("second", "uuid", &id, "second", &second),
            ],
            AcpProviderId::Claude,
        ),
        &store,
    )
    .unwrap();
    assert!(result.matched_input_turn_ids.is_empty());
}

#[test]
fn claude_ordinary_inputs_without_a_match_keep_no_position_hint() {
    let mut store = SessionStore::default();
    let id = session(&mut store, "claude-unmatched");
    let result = project_replayed_inputs(
        &id,
        replay_as(
            vec![user_chunk("without attachment", Some("uuid"), None)],
            AcpProviderId::Claude,
        ),
        &store,
    )
    .unwrap();
    assert!(result.matched_input_turn_ids.is_empty());
    assert!(result.unverified_input_position_ids.is_empty());
    assert_eq!(result.messages.len(), 1);
}

#[test]
fn claude_replay_attributes_orphan_assistant_output_to_its_verified_input_turn() {
    let mut store = SessionStore::default();
    let id = session(&mut store, "claude-attributed");
    let event_id = ordinary_input(
        &mut store,
        &id,
        "first",
        AgentTurnStatus::Completed,
        SessionMessageSource::Composer,
    );
    store
        .record_provider_duration(&TurnId::from("first".to_owned()), "provider", Some(4321))
        .unwrap();
    let result = project_replayed_inputs(
        &id,
        replay_as(
            vec![
                matched_chunk("question", "uuid-1", &id, "first", &event_id),
                json!({"sessionUpdate":"agent_message_chunk","messageId":"answer",
                    "content":{"type":"text","text":"reply"}}),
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
            .map(|event| (event.event_id.as_str(), event.content.as_str()))
            .collect::<Vec<_>>(),
        [
            ("provider-history:0", "question"),
            ("assistant:first", "reply")
        ],
        "the displayed input keeps its native identity while its output uses the Core Turn"
    );
    assert_eq!(result.messages[1].provider_duration_ms, Some(4321));
    assert!(result.verified_event_ids.contains("assistant:first"));
}

#[test]
fn claude_replay_keeps_segments_in_order_and_silent_inputs_unattributed() {
    let mut store = SessionStore::default();
    let id = session(&mut store, "claude-segments");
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
    let result = project_replayed_inputs(
        &id,
        replay_as(
            vec![
                matched_chunk("one", "uuid-1", &id, "first", &first),
                matched_chunk("two", "uuid-2", &id, "second", &second),
                json!({"sessionUpdate":"agent_message_chunk","messageId":"a","content":{"type":"text","text":"first "}}),
                json!({"sessionUpdate":"agent_message_chunk","messageId":"b","content":{"type":"text","text":"second"}}),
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
            .map(|event| (event.event_id.as_str(), event.content.as_str()))
            .collect::<Vec<_>>(),
        [
            ("provider-history:0", "one"),
            ("provider-history:1", "two"),
            ("assistant:second", "first second"),
        ],
        "output follows the last input while same-turn segments keep their order"
    );
    assert_eq!(
        result.messages[2]
            .parts
            .iter()
            .map(|part| part.text.as_str())
            .collect::<Vec<_>>(),
        ["first ", "second"]
    );
}

#[test]
fn claude_replay_attributes_each_interval_to_its_own_completed_turn() {
    let mut store = SessionStore::default();
    let id = session(&mut store, "claude-two-turns");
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
    let result = project_replayed_inputs(
        &id,
        replay_as(
            vec![
                matched_chunk("one", "uuid-1", &id, "first", &first),
                json!({"sessionUpdate":"agent_message_chunk","messageId":"a","content":{"type":"text","text":"answer one"}}),
                matched_chunk("two", "uuid-2", &id, "second", &second),
                json!({"sessionUpdate":"agent_message_chunk","messageId":"b","content":{"type":"text","text":"answer two"}}),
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
            "assistant:first",
            "provider-history:2",
            "assistant:second",
        ]
    );
}

#[test]
fn claude_replay_keeps_output_after_an_unverified_input_unknown() {
    let mut store = SessionStore::default();
    let id = session(&mut store, "claude-unverified");
    let event_id = ordinary_input(
        &mut store,
        &id,
        "first",
        AgentTurnStatus::Completed,
        SessionMessageSource::Composer,
    );
    let result = project_replayed_inputs(
        &id,
        replay_as(
            vec![
                matched_chunk("one", "uuid-1", &id, "first", &event_id),
                json!({"sessionUpdate":"agent_message_chunk","messageId":"a","content":{"type":"text","text":"before"}}),
                user_chunk("unmatched steering", Some("uuid-2"), None),
                json!({"sessionUpdate":"agent_message_chunk","messageId":"b","content":{"type":"text","text":"after"}}),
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
            .map(|event| (event.event_id.as_str(), event.content.as_str()))
            .collect::<Vec<_>>(),
        [
            ("provider-history:0", "one"),
            ("assistant:first", "before"),
            ("provider-history:2", "unmatched steering"),
            ("provider-history:3", "after"),
        ],
        "only the interval opened by the verified anchor is attributed"
    );
}

#[test]
fn claude_replay_leaves_output_of_unfinished_and_second_turn_intervals_unknown() {
    let mut store = SessionStore::default();
    let id = session(&mut store, "claude-rejections");
    let failed = ordinary_input(
        &mut store,
        &id,
        "failed",
        AgentTurnStatus::Failed,
        SessionMessageSource::Composer,
    );
    let completed = ordinary_input(
        &mut store,
        &id,
        "completed",
        AgentTurnStatus::Completed,
        SessionMessageSource::Composer,
    );
    let conflicting = claimed(
        &mut store,
        &id,
        "conflicting",
        "conflicting request",
        composer(0),
    );
    let result = project_replayed_inputs(
        &id,
        replay_as(
            vec![
                matched_chunk("failed input", "uuid-1", &id, "failed", &failed),
                json!({"sessionUpdate":"agent_message_chunk","messageId":"a","content":{"type":"text","text":"failed answer"}}),
                matched_chunk("completed input", "uuid-2", &id, "completed", &completed),
                json!({"sessionUpdate":"agent_message_chunk","messageId":"b","content":{"type":"text","text":"plain answer"}}),
                json!({"sessionUpdate":"agent_message_chunk","messageId":"c","content":{"type":"text","text":"claimed answer"},
                    "_meta":{"sdable.com/input-claim": conflicting}}),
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
            .map(|event| (event.event_id.as_str(), event.content.as_str()))
            .collect::<Vec<_>>(),
        [
            ("provider-history:0", "failed input"),
            ("provider-history:1", "failed answer"),
            ("provider-history:2", "completed input"),
            ("provider-history:3", "plain answer"),
            ("assistant:conflicting", "claimed answer"),
        ],
        "an unfinished Turn or a second Core Turn in the interval forbids anchor attribution"
    );
}

#[test]
fn claude_replay_keeps_output_before_the_first_input_unknown() {
    let mut store = SessionStore::default();
    let id = session(&mut store, "claude-leading-output");
    let event_id = ordinary_input(
        &mut store,
        &id,
        "first",
        AgentTurnStatus::Completed,
        SessionMessageSource::Composer,
    );
    let result = project_replayed_inputs(
        &id,
        replay_as(
            vec![
                json!({"sessionUpdate":"agent_message_chunk","messageId":"a","content":{"type":"text","text":"leading"}}),
                matched_chunk("one", "uuid-1", &id, "first", &event_id),
                json!({"sessionUpdate":"agent_message_chunk","messageId":"b","content":{"type":"text","text":"answer"}}),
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
            "assistant:first"
        ]
    );
}

mod steering;
