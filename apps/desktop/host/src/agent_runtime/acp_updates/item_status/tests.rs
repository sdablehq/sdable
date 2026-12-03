#![cfg(test)]
use super::*;
use crate::agent_runtime::{acp_history_replay::ReplayMessages, native_facts};

fn chunk(channel: &str, text: &str) -> Value {
    json!({"method":"session/update","params":{"sessionId":"session","update":{
        "sessionUpdate":"agent_thought_chunk","messageId":"item",
        "content":{"type":"text","text":text},"_meta":{
            "sdable":{"reasoning":{"version":1,"kind":channel}},
            "sdable.com/native-facts":{"version":1,"sessionId":"session","turn":{"id":"turn"},"itemId":"item"}
        }
    }}})
}

fn completion() -> Value {
    json!({"method":"session/update","params":{"sessionId":"session","update":{
        "sessionUpdate":"sdable_item_status","messageId":"item","_meta":{
            "sdable.com/item-status":"completed",
            "sdable.com/native-facts":{"version":1,"sessionId":"session","turn":{"id":"turn"},"itemId":"item"}
        }
    }}})
}

#[test]
fn whole_item_completion_settles_both_channels_in_live_and_replayed_material() {
    let mut snapshot = AgentTurnSnapshot::default();
    let mut replay = ReplayMessages::default();
    for update in [chunk("summary", "public"), chunk("raw", "raw")] {
        apply_acp_session_update(&mut snapshot, &update, AcpProviderId::Codex).unwrap();
        native_facts::apply(&mut snapshot, &update, AcpProviderId::Codex).unwrap();
        replay.update(&update, AcpProviderId::Codex).unwrap();
    }
    let before = snapshot.parts.clone();
    let update = completion();
    assert_eq!(
        apply_acp_session_update(&mut snapshot, &update, AcpProviderId::Codex).unwrap(),
        AcpSessionUpdateEffect::VisibleChanged
    );
    assert_eq!(snapshot.parts.len(), 2);
    for (part, old) in snapshot.parts.iter().zip(before) {
        assert_eq!(part.status, SessionMessagePartStatus::Complete);
        assert_eq!(
            (part.id.as_str(), part.text.as_str(), part.activity_kind),
            (old.id.as_str(), old.text.as_str(), old.activity_kind)
        );
    }
    replay.update(&update, AcpProviderId::Codex).unwrap();
    assert_eq!(replay.finish().unwrap()[0].event.parts, snapshot.parts);
    assert_eq!(
        apply_acp_session_update(&mut snapshot, &update, AcpProviderId::Codex).unwrap(),
        AcpSessionUpdateEffect::ControlOnly
    );
    assert!(snapshot.assistant_text().is_empty());
}

#[test]
fn completion_never_guesses_scope_from_local_ids_or_another_native_turn() {
    for provider in [AcpProviderId::Codex, AcpProviderId::Custom] {
        let mut snapshot = AgentTurnSnapshot::default();
        let mut update = chunk("summary", "public");
        update["params"]["update"]["_meta"]
            .as_object_mut()
            .unwrap()
            .remove("sdable.com/native-facts");
        apply_acp_session_update(&mut snapshot, &update, provider).unwrap();
        snapshot.parts[0].id = "acp-reasoning:item".into();
        let before = snapshot.parts.clone();
        assert_eq!(
            apply_acp_session_update(&mut snapshot, &completion(), provider).unwrap(),
            AcpSessionUpdateEffect::ControlOnly
        );
        assert_eq!(snapshot.parts, before);
    }
    let mut snapshot = AgentTurnSnapshot::default();
    let update = chunk("summary", "public");
    apply_acp_session_update(&mut snapshot, &update, AcpProviderId::Codex).unwrap();
    native_facts::apply(&mut snapshot, &update, AcpProviderId::Codex).unwrap();
    let before = snapshot.parts.clone();
    let mut other = completion();
    other["params"]["update"]["_meta"]["sdable.com/native-facts"]["turn"]["id"] =
        json!("other-turn");
    assert_eq!(
        apply_acp_session_update(&mut snapshot, &other, AcpProviderId::Codex).unwrap(),
        AcpSessionUpdateEffect::ControlOnly
    );
    other["params"]["sessionId"] = json!("foreign-session");
    assert!(apply_acp_session_update(&mut snapshot, &other, AcpProviderId::Codex).is_err());
    assert_eq!(snapshot.parts, before);
}

#[test]
fn inline_empty_completion_is_visible_and_does_not_duplicate_text() {
    for kind in ["agent_message_chunk", "agent_thought_chunk"] {
        let mut snapshot = AgentTurnSnapshot::default();
        let mut update = chunk("summary", "public");
        update["params"]["update"]["sessionUpdate"] = json!(kind);
        apply_acp_session_update(&mut snapshot, &update, AcpProviderId::Custom).unwrap();
        let before = snapshot.parts[0].clone();
        update["params"]["update"]["content"]["text"] = json!("");
        update["params"]["update"]["_meta"] = json!({"sdable.com/item-status":"completed"});
        assert_eq!(
            apply_acp_session_update(&mut snapshot, &update, AcpProviderId::Custom).unwrap(),
            AcpSessionUpdateEffect::VisibleChanged
        );
        assert_eq!(snapshot.parts.len(), 1);
        assert_eq!(
            (
                &snapshot.parts[0].id,
                &snapshot.parts[0].text,
                snapshot.parts[0].activity_kind
            ),
            (&before.id, &before.text, before.activity_kind)
        );
        assert_eq!(snapshot.parts[0].status, SessionMessagePartStatus::Complete);
    }
}

#[test]
fn message_scope_completes_channels_without_native_history_and_never_guesses() {
    let mut snapshot = AgentTurnSnapshot::default();
    for channel in ["summary", "raw"] {
        let mut update = chunk(channel, channel);
        update["params"]["update"]["_meta"]
            .as_object_mut()
            .unwrap()
            .remove("sdable.com/native-facts");
        apply_acp_session_update(&mut snapshot, &update, AcpProviderId::Custom).unwrap();
    }
    let before = snapshot.parts.clone();
    let mut done = completion();
    done["params"]["update"]["_meta"]
        .as_object_mut()
        .unwrap()
        .remove("sdable.com/native-facts");
    assert_eq!(
        apply_acp_session_update(&mut snapshot, &done, AcpProviderId::Custom).unwrap(),
        AcpSessionUpdateEffect::ControlOnly
    );
    done["params"]["update"]["_meta"]["sdable"] =
        json!({"itemCompletion":{"version":1,"scope":"message"}});
    let mut unrelated = snapshot.clone();
    unrelated.acp_message_parts.clear();
    assert_eq!(
        apply_acp_session_update(&mut unrelated, &done, AcpProviderId::Custom).unwrap(),
        AcpSessionUpdateEffect::ControlOnly
    );
    assert_eq!(unrelated.parts, before);
    assert_eq!(
        apply_acp_session_update(&mut snapshot, &done, AcpProviderId::Custom).unwrap(),
        AcpSessionUpdateEffect::VisibleChanged
    );
    assert_eq!(snapshot.parts.len(), 2);
    for (part, original) in snapshot.parts.iter().zip(before) {
        assert_eq!(part.id, original.id);
        assert_eq!(part.text, original.text);
        assert_eq!(part.status, SessionMessagePartStatus::Complete);
    }
    done["params"]["update"]["_meta"]["sdable"]["itemCompletion"]["scope"] = json!("invalid");
    assert!(apply_acp_session_update(&mut snapshot, &done, AcpProviderId::Custom).is_err());
    done["params"]["update"]["_meta"]["sdable"]["itemCompletion"]["version"] = json!(2);
    assert_eq!(
        apply_acp_session_update(&mut unrelated, &done, AcpProviderId::Custom).unwrap(),
        AcpSessionUpdateEffect::ControlOnly
    );
}

#[test]
fn colliding_message_identity_rejects_before_appending_text() {
    let mut snapshot = AgentTurnSnapshot::default();
    let mut first = chunk("summary", "original");
    first["params"]["update"]["_meta"]
        .as_object_mut()
        .unwrap()
        .remove("sdable.com/native-facts");
    apply_acp_session_update(&mut snapshot, &first, AcpProviderId::Custom).unwrap();
    let before = snapshot.parts.clone();
    let mut collision = first.clone();
    collision["params"]["update"]["messageId"] = json!("item:summary");
    collision["params"]["update"]["_meta"]["sdable"] = json!({});
    assert!(apply_acp_session_update(&mut snapshot, &collision, AcpProviderId::Custom).is_err());
    assert_eq!(snapshot.parts, before);
}
