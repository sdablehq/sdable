#![cfg(test)]
use super::*;
use crate::agents::{AgentTurnSnapshot, ContextPreparation};

#[test]
fn explicit_prompt_duration_reaches_live_payload_and_bounded_readback_without_native_identity() {
    let cache = HistoryCache::default();
    let snapshot = AgentTurnSnapshot {
        provider_duration_ms: Some(4200),
        ..Default::default()
    };
    let update = cache
        .update_assistant("session", "assistant:elapsed", &snapshot)
        .unwrap()
        .unwrap();
    assert_eq!(update.provider_duration_ms, Some(4200));
    assert_eq!(update.revision, 1);
    assert!(update.provider_turns.is_empty());
    assert!(
        cache
            .update_assistant("session", "assistant:elapsed", &snapshot)
            .unwrap()
            .is_none()
    );
    let page = cache.page("session", None, 50).unwrap();
    assert_eq!(page.messages[0].provider_duration_ms, Some(4200));
    assert!(page.messages[0].provider_turn_id.is_none());
    assert!(page.messages[0].provider_turns.is_empty());
    let cleared = AgentTurnSnapshot::default();
    let update = cache
        .update_assistant("session", "assistant:elapsed", &cleared)
        .unwrap()
        .unwrap();
    assert_eq!(update.provider_duration_ms, None);
    assert_eq!(update.revision, 2);
    let page = cache.page("session", None, 50).unwrap();
    assert_eq!(page.messages[0].provider_duration_ms, None);
    assert!(page.messages[0].provider_turn_id.is_none());
}

fn snapshot_with_hint(hint: Option<ContextPreparation>) -> AgentTurnSnapshot {
    AgentTurnSnapshot {
        acp_message_parts: Default::default(),
        provider_duration_ms: None,
        internal_retry: None,
        provider_turns: Vec::new(),
        native_tool_bindings: Vec::new(),
        tool_invocation_bindings: Vec::new(),
        parts: Vec::new(),
        context_preparation: hint,
    }
}

#[test]
fn hint_only_delta_advances_revision_and_page_keeps_hint_out_of_history_parts() {
    let cache = HistoryCache::default();
    let first = cache
        .update_assistant(
            "session",
            "assistant:turn",
            &snapshot_with_hint(Some(ContextPreparation::ContextCompaction)),
        )
        .unwrap()
        .unwrap();

    assert_eq!(
        first.context_preparation,
        Some(ContextPreparation::ContextCompaction)
    );
    assert_eq!(first.part_count, 0);
    assert!(first.parts.is_empty());
    assert_eq!(first.revision, 1);

    let page = cache.page("session", None, 50).unwrap();
    let hint = page.context_preparation.unwrap();
    assert_eq!(hint.event_id, "assistant:turn");
    assert_eq!(hint.kind, ContextPreparation::ContextCompaction);
    assert_eq!(page.message_revisions["assistant:turn"], first.revision);
    assert_eq!(page.messages.len(), 1);
    assert_eq!(page.messages[0].event_id, "assistant:turn");
    assert!(page.messages[0].content.is_empty());
    assert!(page.messages[0].parts.is_empty());
}

#[test]
fn explicit_null_clears_only_the_hint_and_reuses_message_revision() {
    let cache = HistoryCache::default();
    let first = cache
        .update_assistant(
            "session",
            "assistant:turn",
            &snapshot_with_hint(Some(ContextPreparation::ContextCompaction)),
        )
        .unwrap()
        .unwrap();
    let clear = cache
        .update_assistant("session", "assistant:turn", &snapshot_with_hint(None))
        .unwrap()
        .unwrap();

    assert_eq!(clear.context_preparation, None);
    assert_eq!(clear.parts.len(), 0);
    assert_eq!(clear.revision, first.revision + 1);
    let wire = serde_json::to_value(&clear).unwrap();
    assert!(wire.get("contextPreparation").unwrap().is_null());
    assert!(wire["parts"].as_array().unwrap().is_empty());

    let page = cache.page("session", None, 50).unwrap();
    assert!(page.context_preparation.is_none());
    assert_eq!(page.message_revisions["assistant:turn"], clear.revision);
    assert!(page.messages[0].content.is_empty());
    assert!(page.messages[0].parts.is_empty());
}

#[test]
fn final_settlement_leave_and_new_binding_clear_the_current_hint() {
    let cache = HistoryCache::default();
    assert!(
        cache
            .try_begin_load("session", "provider-a", "workspace", false, false)
            .unwrap()
            .expect("no competing history reader")
    );
    cache.finish_load("session", Ok(Vec::new())).unwrap();

    cache
        .update_assistant(
            "session",
            "assistant:turn-one",
            &snapshot_with_hint(Some(ContextPreparation::ContextCompaction)),
        )
        .unwrap();
    cache
        .set_final_assistant("session", "assistant:turn-one", "final".into(), Vec::new())
        .unwrap();
    assert!(
        cache
            .page("session", None, 50)
            .unwrap()
            .context_preparation
            .is_none()
    );

    cache
        .update_assistant(
            "session",
            "assistant:turn-final",
            &snapshot_with_hint(Some(ContextPreparation::ContextCompaction)),
        )
        .unwrap();
    cache
        .finish_assistant(
            "session",
            "assistant:turn-final",
            false,
            Some("native-turn".into()),
        )
        .unwrap();
    assert!(
        cache
            .page("session", None, 50)
            .unwrap()
            .context_preparation
            .is_none()
    );

    cache.enter_turn("session").unwrap();
    cache
        .update_assistant(
            "session",
            "assistant:turn-two",
            &snapshot_with_hint(Some(ContextPreparation::ContextCompaction)),
        )
        .unwrap();
    cache.leave_turn("session");
    assert!(
        cache
            .page("session", None, 50)
            .unwrap()
            .context_preparation
            .is_none()
    );

    cache
        .update_assistant(
            "session",
            "assistant:turn-three",
            &snapshot_with_hint(Some(ContextPreparation::ContextCompaction)),
        )
        .unwrap();
    let before_bind = cache.page("session", None, 50).unwrap();
    assert!(before_bind.context_preparation.is_some());
    assert!(
        cache
            .try_begin_load("session", "provider-b", "workspace", false, false)
            .unwrap()
            .expect("no competing history reader")
    );
    let rebound = cache.page("session", None, 50).unwrap();
    assert!(rebound.context_preparation.is_none());
    assert!(rebound.messages.is_empty());
    assert!(rebound.history_snapshot_generation > before_bind.history_snapshot_generation);
    cache.finish_load("session", Ok(Vec::new())).unwrap();
}
