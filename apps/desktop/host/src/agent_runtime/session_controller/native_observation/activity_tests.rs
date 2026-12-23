#![cfg(test)]
use super::*;
use crate::agent_runtime::{
    acp_history_replay::ReplayMessages, providers::AcpProviderId,
    session_controller::user_input::tests::fixture,
};
use sdable_core::session::SessionActivityKind;

fn publish(
    controller: &SessionController,
    session: &SessionId,
    snapshot: &mut AgentTurnSnapshot,
    update: &Value,
) {
    let effect =
        crate::agent_runtime::native_facts::observed_update(snapshot, update, AcpProviderId::Codex)
            .unwrap();
    controller
        .update_stream(session.as_str(), snapshot, effect)
        .unwrap();
}

fn reopened(directory: &tempfile::TempDir) -> SessionController {
    let controller = SessionController::new();
    controller
        .register(
            &ProjectId::from("project:input".to_owned()),
            directory.path().join("sessions.sqlite3"),
        )
        .unwrap();
    controller
}

fn replay(updates: &[Value]) -> Vec<crate::agent_runtime::ReplayedMessage> {
    let mut replay = ReplayMessages::default();
    for update in updates {
        replay.update(update, AcpProviderId::Codex).unwrap();
    }
    replay.finish().unwrap()
}

fn thought(message: &str, channel: Option<&str>) -> Value {
    let mut update = json!({"method":"session/update","params":{
    "sessionId":"provider-session","update":{
        "sessionUpdate":"agent_thought_chunk","messageId":message,
        "content":{"type":"text","text":"public material"},
        "_meta":{"sdable.com/native-facts":{"version":1,
            "sessionId":"provider-session","turn":{"id":"native-turn"},"itemId":"item"}}
    }}});
    if let Some(kind) = channel {
        update["params"]["update"]["_meta"]["sdable"] =
            json!({"reasoning":{"version":1,"kind":kind}});
    }
    update
}

#[test]
fn cold_history_restores_observed_raw_before_summary_without_rewriting_material() {
    assert_cold_channel_order(["raw", "summary"], false);
    assert_cold_channel_order(["summary", "raw"], false);
}

#[test]
fn late_native_identity_uses_the_original_part_position_in_cold_history() {
    assert_cold_channel_order(["raw", "summary"], true);
    assert_cold_channel_order(["summary", "raw"], true);
}

fn assert_cold_channel_order(channels: [&str; 2], late_identity: bool) {
    let (directory, controller, guard, session) = fixture();
    guard.mark_running().unwrap();
    controller
        .bind_opened_provider_session(session.as_str(), "provider-session", Path::new("/work"))
        .unwrap();
    let mut snapshot = AgentTurnSnapshot::default();
    for (position, channel) in channels.iter().enumerate() {
        let mut update = thought("live-id", Some(channel));
        if late_identity && position == 0 {
            update["params"]["update"]["_meta"]
                .as_object_mut()
                .unwrap()
                .remove("sdable.com/native-facts");
        }
        publish(&controller, &session, &mut snapshot, &update);
    }
    if late_identity {
        let mut update = thought("live-id", Some(channels[0]));
        update["params"]["update"]["content"]["text"] = json!("");
        publish(&controller, &session, &mut snapshot, &update);
    }
    let observed = snapshot.parts.clone();
    drop(guard);
    drop(controller);
    let reopened = reopened(&directory);
    let before = serde_json::to_value(reopened.read_session(&session).unwrap()).unwrap();
    let messages = replay(&[
        thought("cold-id", Some(channels[1])),
        thought("cold-id", Some(channels[0])),
    ]);
    let source = messages[0].event.parts.clone();
    let projected = reopened
        .project_history_inputs(&session, messages.clone())
        .unwrap();
    let actual = &projected.messages[0].parts;
    assert_eq!(
        actual.iter().map(|part| &part.id).collect::<Vec<_>>(),
        observed.iter().map(|part| &part.id).collect::<Vec<_>>()
    );
    for part in actual {
        let original = source
            .iter()
            .find(|source| source.activity_kind == part.activity_kind)
            .unwrap();
        let mut restored = original.clone();
        restored.id = part.id.clone();
        assert_eq!(part, &restored);
    }
    reopened
        .begin_history_load(session.as_str(), "provider-session", "/work", true)
        .unwrap();
    reopened
        .finish_projected_history_load(session.as_str(), projected)
        .unwrap();
    let full = reopened.history_messages(session.as_str()).unwrap().0;
    let request = reopened
        .begin_native_history_page(
            session.as_str(),
            "provider-session",
            "/work",
            None,
            10,
            true,
        )
        .unwrap()
        .unwrap();
    reopened
        .finish_native_history_page(
            session.as_str(),
            crate::agent_runtime::AgentNativeHistoryPage {
                request,
                messages,
                native_tool_bindings: vec![],
                next_cursor: None,
                backwards_cursor: None,
                has_earlier: false,
                range_complete: true,
            },
        )
        .unwrap();
    let native = reopened.history_messages(session.as_str()).unwrap().0;
    assert_eq!(
        native[0].parts, full[0].parts,
        "native pages share full-history order recovery"
    );
    assert_eq!(
        serde_json::to_value(reopened.read_session(&session).unwrap()).unwrap(),
        before,
        "history order recovery must be read-only"
    );
    let mut unknown = replay(&[
        thought("unknown-id", Some(channels[1])),
        thought("unknown-id", Some(channels[0])),
    ]);
    for part in &mut unknown[0].event.parts {
        part.provider_item_id = Some("unobserved-item".into());
    }
    let expected = unknown[0].event.parts.clone();
    assert_eq!(
        reopened
            .project_history_inputs(&session, unknown)
            .unwrap()
            .messages[0]
            .parts,
        expected
    );
}

#[test]
fn historical_categories_without_observed_ordinals_keep_provider_order() {
    let (directory, controller, guard, session) = fixture();
    guard.mark_running().unwrap();
    controller
        .bind_opened_provider_session(session.as_str(), "provider-session", Path::new("/work"))
        .unwrap();
    let mut snapshot = AgentTurnSnapshot::default();
    for channel in ["raw", "summary"] {
        publish(
            &controller,
            &session,
            &mut snapshot,
            &thought("live-id", Some(channel)),
        );
    }
    drop(guard);
    drop(controller);
    let db = rusqlite::Connection::open(directory.path().join("sessions.sqlite3")).unwrap();
    db.execute("UPDATE session_part_categories SET ordinal=NULL", [])
        .unwrap();
    drop(db);
    let reopened = reopened(&directory);
    let messages = replay(&[
        thought("cold-id", Some("summary")),
        thought("cold-id", Some("raw")),
    ]);
    let before = messages[0]
        .event
        .parts
        .iter()
        .map(|part| part.activity_kind)
        .collect::<Vec<_>>();
    let actual = reopened.project_history_inputs(&session, messages).unwrap();
    assert_eq!(
        actual.messages[0]
            .parts
            .iter()
            .map(|part| part.activity_kind)
            .collect::<Vec<_>>(),
        before
    );
}

#[test]
fn native_page_restores_approval_category_and_preserves_agent_failure_material() {
    let (directory, controller, guard, session) = fixture();
    guard.mark_running().unwrap();
    controller
        .bind_opened_provider_session(session.as_str(), "provider-session", Path::new("/work"))
        .unwrap();
    let mut update = thought("unused", None);
    update["params"]["update"] = json!({"sessionUpdate":"tool_call_update",
        "toolCallId":"guardian_assessment:review-1", "status":"failed",
        "rawOutput":{"reviewId":"review-1","targetItemId":"command-1","review":{"status":"timedOut"}},
        "_meta":update["params"]["update"]["_meta"].clone()});
    let mut snapshot = AgentTurnSnapshot::default();
    publish(&controller, &session, &mut snapshot, &update);
    assert_eq!(
        snapshot.parts[0].activity_kind,
        Some(SessionActivityKind::ApprovalReview)
    );
    drop(guard);
    drop(controller);
    let reopened = reopened(&directory);
    let request = reopened
        .begin_native_history_page(
            session.as_str(),
            "provider-session",
            "/work",
            None,
            10,
            false,
        )
        .unwrap()
        .unwrap();
    update["params"]["update"]["rawOutput"] = json!({"diagnostic":"observed failure"});
    update["params"]["update"]["rawInput"] = json!({"from":"Agent history"});
    let messages = replay(&[update]);
    let source = messages[0].event.parts[0].clone();
    assert_eq!(source.activity_kind, None);
    reopened
        .finish_native_history_page(
            session.as_str(),
            crate::agent_runtime::AgentNativeHistoryPage {
                request,
                messages,
                native_tool_bindings: vec![],
                next_cursor: None,
                backwards_cursor: None,
                has_earlier: false,
                range_complete: true,
            },
        )
        .unwrap();
    let (messages, _) = reopened.history_messages(session.as_str()).unwrap();
    let part = &messages[0].parts[0];
    assert_eq!(
        part.activity_kind,
        Some(SessionActivityKind::ApprovalReview)
    );
    assert_eq!(part.status, source.status);
    assert_eq!(part.arguments, source.arguments);
    assert_eq!(part.result, source.result);
    assert_eq!(part.text, source.text);
    assert_eq!(part.id, "guardian_assessment:review-1");
}

#[test]
fn retained_dual_channels_require_replayed_discriminator_before_cache_replacement() {
    let (directory, controller, guard, session) = fixture();
    guard.mark_running().unwrap();
    controller
        .bind_opened_provider_session(session.as_str(), "provider-session", Path::new("/work"))
        .unwrap();
    let mut snapshot = AgentTurnSnapshot::default();
    for channel in ["summary", "raw"] {
        publish(
            &controller,
            &session,
            &mut snapshot,
            &thought("live-id", Some(channel)),
        );
    }
    let original = snapshot.parts.clone();
    drop(guard);
    drop(controller);
    let reopened = reopened(&directory);
    reopened
        .begin_history_load(session.as_str(), "provider-session", "/work", true)
        .unwrap();
    let projected = reopened
        .project_history_inputs(
            &session,
            replay(&[
                thought("new-id", Some("summary")),
                thought("new-id", Some("raw")),
            ]),
        )
        .unwrap();
    reopened
        .finish_projected_history_load(session.as_str(), projected)
        .unwrap();
    let before = reopened.history_messages(session.as_str()).unwrap().0;
    assert_eq!(
        before[0].parts.iter().map(|p| &p.id).collect::<Vec<_>>(),
        original.iter().map(|p| &p.id).collect::<Vec<_>>()
    );
    let error = reopened
        .project_history_inputs(&session, replay(&[thought("new-id", None)]))
        .err()
        .expect("two retained channels cannot identify one unmarked replay");
    let error = sdable_core::error::ErrorScope::named("list_agent_events").capture(error);
    assert!(error.to_string().contains("ambiguous retained categories"));
    assert_eq!(
        reopened.history_messages(session.as_str()).unwrap().0,
        before
    );
    let projected = reopened
        .project_history_inputs(&session, replay(&[thought("new-id", Some("summary"))]))
        .unwrap();
    reopened
        .finish_projected_history_load(session.as_str(), projected)
        .unwrap();
    assert_eq!(
        reopened.history_messages(session.as_str()).unwrap().0[0].parts[0].id,
        original[0].id
    );
}

#[test]
fn replay_without_exact_observed_identity_never_inherits_another_category() {
    let (directory, controller, guard, session) = fixture();
    guard.mark_running().unwrap();
    controller
        .bind_opened_provider_session(session.as_str(), "provider-session", Path::new("/work"))
        .unwrap();
    let mut snapshot = AgentTurnSnapshot::default();
    publish(
        &controller,
        &session,
        &mut snapshot,
        &thought("live-id", Some("summary")),
    );
    drop(guard);
    drop(controller);
    let reopened = reopened(&directory);
    for missing in ["item", "turn", "provider", "native"] {
        let mut update = thought("new-id", None);
        let meta = &mut update["params"]["update"]["_meta"];
        match missing {
            "item" => meta["sdable.com/native-facts"]["itemId"] = json!("unseen-item"),
            "turn" => meta["sdable.com/native-facts"]["turn"]["id"] = json!("unseen-turn"),
            "provider" => {
                meta["sdable.com/native-facts"]["sessionId"] = json!("other-provider");
                update["params"]["sessionId"] = json!("other-provider");
            }
            _ => *meta = json!({}),
        }
        let projected = reopened
            .project_history_inputs(&session, replay(&[update]))
            .unwrap();
        assert_eq!(
            projected.messages[0].parts[0].activity_kind, None,
            "{missing}"
        );
        assert_eq!(projected.messages[0].parts[0].text, "public material");
    }
}

#[test]
fn received_reasoning_category_survives_closed_store_and_channel_free_replay() {
    for (channel, expected) in [
        ("summary", SessionActivityKind::ReasoningSummary),
        ("raw", SessionActivityKind::Thinking),
    ] {
        let (directory, controller, guard, session) = fixture();
        guard.mark_running().unwrap();
        controller
            .bind_opened_provider_session(session.as_str(), "provider-session", Path::new("/work"))
            .unwrap();
        let mut snapshot = AgentTurnSnapshot::default();
        let update = thought("live-id", Some(channel));
        let effect = crate::agent_runtime::native_facts::observed_update(
            &mut snapshot,
            &update,
            AcpProviderId::Codex,
        )
        .unwrap();
        let original = snapshot.parts[0].clone();
        assert_eq!(original.activity_kind, Some(expected));
        controller
            .update_stream(session.as_str(), &snapshot, effect)
            .unwrap();
        drop(guard);
        drop(controller);
        let reopened = SessionController::new();
        reopened
            .register(
                &ProjectId::from("project:input".to_owned()),
                directory.path().join("sessions.sqlite3"),
            )
            .unwrap();
        let before = serde_json::to_value(reopened.read_session(&session).unwrap()).unwrap();
        let local = reopened.history_messages(session.as_str()).unwrap().0;
        assert_eq!(local.len(), 1);
        assert!(local[0].interrupted);
        assert_eq!(local[0].parts[0].activity_kind, Some(expected));
        assert_eq!(local[0].parts[0].id, original.id);
        assert_eq!(local[0].parts[0].text, "public material");
        reopened
            .begin_history_load(session.as_str(), "provider-session", "/work", true)
            .unwrap();
        let mut replay = ReplayMessages::default();
        replay
            .update(&thought("new-replay-id", None), AcpProviderId::Codex)
            .unwrap();
        let projected = reopened
            .project_history_inputs(&session, replay.finish().unwrap())
            .unwrap();
        reopened
            .finish_projected_history_load(session.as_str(), projected)
            .unwrap();
        let (messages, _) = reopened.history_messages(session.as_str()).unwrap();
        let part = &messages[0].parts[0];
        assert_eq!(
            part.activity_kind,
            Some(expected),
            "{channel}: received category must survive without the Provider sending it again"
        );
        assert_eq!(part.id, original.id);
        assert_eq!(part.text, "public material");
        let after = serde_json::to_value(reopened.read_session(&session).unwrap()).unwrap();
        assert_eq!(
            after, before,
            "{channel}: category recovery must not mutate durable Session facts"
        );
        drop(reopened);
        let cold = self::reopened(&directory);
        assert_eq!(
            serde_json::to_value(cold.read_session(&session).unwrap()).unwrap(),
            before,
            "{channel}: a fresh SQLite read must retain the same facts"
        );
    }
}

#[test]
fn text_chunks_after_native_activity_do_not_access_session_storage() {
    let (directory, controller, guard, session) = fixture();
    guard.mark_running().unwrap();
    controller
        .bind_opened_provider_session(session.as_str(), "provider-session", Path::new("/work"))
        .unwrap();
    let mut snapshot = AgentTurnSnapshot::default();
    let mut provider = crate::agent_runtime::providers::codex_native_facts::LiveNativeFacts::new(
        "provider-session",
        "stream-test",
    );
    let mut capabilities =
        crate::agent_runtime::connection_capabilities::ConnectionCapabilities::default();
    let mut publish = |notification: &Value| {
        let mut update =
            crate::agent_runtime::acp_updates::apply_acp_session_update_with_capabilities(
                &mut snapshot,
                notification,
                AcpProviderId::Codex,
                &mut capabilities,
            )
            .unwrap();
        update.native_changed |= provider
            .apply(&mut snapshot, notification, &mut capabilities)
            .unwrap();
        controller
            .update_stream(session.as_str(), &snapshot, update)
            .unwrap();
    };
    let mut summary = thought("summary", Some("summary"));
    let facts = &mut summary["params"]["update"]["_meta"]["sdable.com/native-facts"];
    facts["requestId"] = json!("stream-test");
    facts["binding"] = json!(true);
    publish(&summary);
    let db = directory.path().join("sessions.sqlite3");
    let saved = directory.path().join("saved.sqlite3");
    std::fs::rename(&db, &saved).unwrap();
    std::fs::create_dir(&db).unwrap();
    assert!(controller.read_session(&session).is_err());

    let mut answer = summary.clone();
    let update = &mut answer["params"]["update"];
    update["sessionUpdate"] = json!("agent_message_chunk");
    update["messageId"] = json!("answer");
    update["content"]["text"] = json!("x");
    update["_meta"]["sdable.com/native-facts"]["itemId"] = json!("answer");
    for _ in 0..100 {
        publish(&answer);
    }
    publish(&summary);
    assert_eq!(
        controller.history_messages(session.as_str()).unwrap().0[0].content,
        "x".repeat(100)
    );

    std::fs::remove_dir(&db).unwrap();
    std::fs::rename(saved, db).unwrap();
    assert_eq!(
        controller
            .read_session(&session)
            .unwrap()
            .part_categories_for_session(&session)
            .len(),
        1
    );
}
