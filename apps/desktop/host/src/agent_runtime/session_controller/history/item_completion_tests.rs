#![cfg(test)]
use super::*;
use crate::agent_runtime::{AcpProviderId, apply_acp_session_update, native_facts};

#[test]
fn native_item_completion_replaces_both_channel_states_in_live_terminal_and_pages() {
    let cache = HistoryCache::default();
    let mut snapshot = AgentTurnSnapshot::default();
    let facts = json!({"version":1,"sessionId":"session","turn":{"id":"native"},"itemId":"item"});
    for channel in ["summary", "raw"] {
        let update = json!({"method":"session/update","params":{"sessionId":"session","update":{
            "sessionUpdate":"agent_thought_chunk","messageId":"item",
            "content":{"type":"text","text":channel},"_meta":{
                "sdable":{"reasoning":{"version":1,"kind":channel}},"sdable.com/native-facts":facts
            }
        }}});
        let effect =
            apply_acp_session_update(&mut snapshot, &update, AcpProviderId::Codex).unwrap();
        native_facts::apply(&mut snapshot, &update, AcpProviderId::Codex).unwrap();
        cache
            .apply_update("session", "assistant", &snapshot, effect)
            .unwrap();
    }
    let original = snapshot.parts.clone();
    let update = json!({"method":"session/update","params":{"sessionId":"session","update":{
        "sessionUpdate":"sdable_item_status","messageId":"item",
        "_meta":{"sdable.com/item-status":"completed","sdable.com/native-facts":facts}
    }}});
    let effect = apply_acp_session_update(&mut snapshot, &update, AcpProviderId::Codex).unwrap();
    let payload = cache
        .apply_update("session", "assistant", &snapshot, effect)
        .unwrap()
        .unwrap();
    assert_eq!(payload.parts.len(), 2);
    assert!(payload.parts.iter().all(|part| !part.append_text && part.part.status == SessionMessagePartStatus::Complete));
    for (part, old) in snapshot.parts.iter().zip(&original) {
        assert_eq!(
            (&part.id, &part.text, part.activity_kind),
            (&old.id, &old.text, old.activity_kind)
        );
    }
    assert_eq!(
        cache.page("session", None, 1).unwrap().messages[0].parts,
        snapshot.parts
    );
    cache
        .set_final_assistant(
            "session",
            "assistant",
            snapshot.assistant_text(),
            snapshot.parts.clone(),
        )
        .unwrap();
    cache
        .finish_assistant("session", "assistant", false, Some("native".into()))
        .unwrap();
    let page = cache.page("session", None, 1).unwrap();
    assert_eq!(page.messages[0].parts, snapshot.parts);
    assert!(page.messages[0].content.is_empty());
}

#[test]
#[ignore = "requires saved original live/replay ACP frames from the real provider probe"]
fn recorded_real_provider_summary_reaches_history_consumer_without_body_recovery() {
    consume_recorded_reasoning(
        AcpProviderId::Codex,
        Some(sdable_core::session::SessionActivityKind::ReasoningSummary),
    );
}

#[test]
#[ignore = "requires saved original Claude live/replay frames without channel metadata"]
fn recorded_real_channel_free_reasoning_stays_unknown_through_history_consumer() {
    consume_recorded_reasoning(AcpProviderId::Claude, None);
}

fn consume_recorded_reasoning(
    provider: AcpProviderId,
    category: Option<sdable_core::session::SessionActivityKind>,
) {
    use crate::agent_runtime::acp_history_replay::ReplayMessages;
    let frames = |name: &str| -> Vec<Value> {
        serde_json::from_slice(&std::fs::read(std::env::var_os(name).expect(name)).unwrap())
            .unwrap()
    };
    let cache = HistoryCache::default();
    let mut snapshot = AgentTurnSnapshot::default();
    for frame in frames("SDABLE_REASONING_LIVE_FRAMES") {
        let message = &frame["message"];
        if frame["direction"] != "server" || message["method"] != "session/update" {
            continue;
        }
        let effect = apply_acp_session_update(&mut snapshot, message, provider).unwrap();
        native_facts::apply(&mut snapshot, message, provider).unwrap();
        cache
            .apply_update("observed", "assistant", &snapshot, effect)
            .unwrap();
    }
    let summaries = |parts: &[SessionMessagePart]| {
        parts
            .iter()
            .filter(|part| {
                part.kind == SessionMessagePartKind::Reasoning && part.activity_kind == category
            })
            .cloned()
            .collect::<Vec<_>>()
    };
    let live = summaries(&snapshot.parts);
    assert!(
        !live.is_empty(),
        "the original must contain an actual public summary"
    );
    assert!(
        live.iter()
            .all(|part| !part.text.is_empty() && part.status == SessionMessagePartStatus::Complete)
    );
    assert_eq!(
        cache.page("observed", None, 10).unwrap().messages[0].parts,
        snapshot.parts
    );
    cache
        .set_final_assistant(
            "observed",
            "assistant",
            snapshot.assistant_text(),
            snapshot.parts.clone(),
        )
        .unwrap();
    cache
        .finish_assistant("observed", "assistant", false, None)
        .unwrap();
    assert_eq!(
        summaries(&cache.page("observed", None, 10).unwrap().messages[0].parts),
        live
    );
    let mut replay = ReplayMessages::default();
    for frame in frames("SDABLE_REASONING_REPLAY_FRAMES") {
        let message = &frame["message"];
        if frame["direction"] == "server" && message["method"] == "session/update" {
            replay.update(message, provider).unwrap();
        }
    }
    let replayed = replay.finish().unwrap();
    let parts = replayed
        .iter()
        .flat_map(|message| message.event.parts.clone())
        .collect::<Vec<_>>();
    assert_eq!(
        summaries(&parts),
        live,
        "original native identity, channel, text and state must survive actual Provider replay"
    );
    println!(
        "actual public summaries restored through Host and terminal page: {}",
        live.len()
    );
}
