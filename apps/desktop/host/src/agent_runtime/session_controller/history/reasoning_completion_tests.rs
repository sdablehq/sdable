#![cfg(test)]
use super::*;
use crate::agent_runtime::{AcpProviderId, acp_history_replay::ReplayMessages, native_facts};

#[test]
fn native_delta_completion_preserves_channels_through_live_terminal_and_replayed_pages() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let output = std::process::Command::new("node")
        .arg("quality/fixtures/native/reasoning-completion.ts")
        .current_dir(root)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let frames: Value = serde_json::from_slice(&output.stdout).unwrap();
    let cache = HistoryCache::default();
    let mut snapshot = AgentTurnSnapshot::default();
    let mut steering_parts = Vec::new();
    for (index, frame) in frames["live"].as_array().unwrap().iter().enumerate() {
        if index == frames["steeringAt"].as_u64().unwrap() as usize {
            steering_parts = snapshot.parts.clone();
            cache
                .append_input_at(
                    "session",
                    SessionEvent {
                        image_offsets: Vec::new(),
                        event_id: "steering".into(),
                        sequence: 0,
                        kind: SessionEventKind::UserMessage,
                        content: "S".into(),
                        parts: vec![],
                        provider_turn_id: None,
                        provider_turns: vec![],
                        provider_duration_ms: None,
                        images: vec![],
                        source: None,
                        interrupted: false,
                        replaces_event_id: None,
                    },
                    Some("assistant"),
                )
                .unwrap();
        }
        let effect = apply_acp_session_update(&mut snapshot, frame, AcpProviderId::Codex).unwrap();
        native_facts::apply(&mut snapshot, frame, AcpProviderId::Codex).unwrap();
        cache
            .apply_update("session", "assistant", &snapshot, effect)
            .unwrap();
        assert_eq!(
            cache.page("session", None, 50).unwrap().messages[0].parts,
            snapshot.parts,
            "every received delta or completion must reach the live cache"
        );
    }
    assert_eq!(snapshot.parts.len(), 2);
    assert_eq!(snapshot.parts[0].text, frames["summary"].as_str().unwrap());
    assert_eq!(snapshot.parts[1].text, frames["raw"].as_str().unwrap());
    assert!(
        snapshot
            .parts
            .iter()
            .all(|part| part.status == SessionMessagePartStatus::Complete)
    );
    assert!(snapshot.assistant_text().is_empty());
    let mut status_only = snapshot.parts[0].clone();
    status_only.text.clear();
    assert_eq!(
        crate::agent_runtime::acp_history_replay::merge_replayed_part(
            &snapshot.parts[0],
            status_only
        ),
        snapshot.parts[0]
    );
    assert_eq!(
        cache.page("session", None, 50).unwrap().messages[0].parts,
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
    let page = cache.page("session", None, 50).unwrap();
    assert_eq!(page.steering_boundaries.len(), 1);
    for (boundary, part) in page.steering_boundaries[0]
        .parts
        .iter()
        .zip(&steering_parts)
    {
        assert_eq!(boundary.part_id, part.id);
        assert_eq!(boundary.text_offset_utf16, part.text.encode_utf16().count());
        let current = snapshot
            .parts
            .iter()
            .find(|current| current.id == part.id)
            .unwrap();
        assert!(
            current.text.starts_with(&part.text),
            "Steering freezes an immutable prefix"
        );
    }
    assert_eq!(
        page.steering_boundaries[0].parts.len(),
        steering_parts.len()
    );
    assert_eq!(page.messages[0].parts, snapshot.parts);
    let mut replay = ReplayMessages::default();
    for frame in frames["replay"].as_array().unwrap() {
        replay.update(frame, AcpProviderId::Codex).unwrap();
    }
    let replayed = replay.finish().unwrap();
    let parts = replayed
        .iter()
        .flat_map(|message| message.event.parts.clone())
        .collect::<Vec<_>>();
    assert_eq!(parts.len(), snapshot.parts.len());
    for (index, (part, live)) in parts.iter().zip(&snapshot.parts).enumerate() {
        let mut expected = live.clone();
        expected.text = frames[if index == 0 {
            "historySummary"
        } else {
            "historyRaw"
        }]
        .as_str()
        .unwrap()
        .to_owned();
        assert_eq!(
            part, &expected,
            "history retains IDs, channels, identity and status"
        );
    }
    if let Some(path) = std::env::var_os("SDABLE_REASONING_COMPLETION_PAGE") {
        std::fs::write(path, serde_json::to_vec_pretty(&page).unwrap()).unwrap();
    }
    println!(
        "actual sidecar → Host: ordered deltas retained in live/terminal/page; Steering prefix frozen; native block history replayed with identical identity/channel/status; answer empty"
    );
}
