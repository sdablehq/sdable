#![cfg(test)]
use super::*;
use crate::agents::{AgentTurnSnapshot, InternalRetry};

fn retry(reason: &str) -> InternalRetry {
    InternalRetry {
        reason: reason.into(),
        attempt: Some(2),
        max_attempts: Some(4),
        next_retry_at: Some("2026-10-02T12:00:05.000Z".into()),
    }
}

fn snapshot_with_retry(retry: Option<InternalRetry>) -> AgentTurnSnapshot {
    AgentTurnSnapshot {
        acp_message_parts: Default::default(),
        provider_duration_ms: None,
        native_tool_bindings: Vec::new(),
        tool_invocation_bindings: Vec::new(),
        provider_turns: Vec::new(),
        internal_retry: retry,
        parts: Vec::new(),
        context_preparation: None,
    }
}

#[test]
fn retry_only_delta_advances_revision_and_page_keeps_wait_out_of_history_parts() {
    let cache = HistoryCache::default();
    let first = cache
        .update_assistant(
            "session",
            "assistant:turn",
            &snapshot_with_retry(Some(retry("rate limited"))),
        )
        .unwrap()
        .unwrap();

    assert_eq!(
        first.internal_retry,
        Some(retry("rate limited")),
        "the live payload carries the Provider-confirmed wait"
    );
    assert_eq!(first.part_count, 0);
    assert!(first.parts.is_empty());
    assert_eq!(first.revision, 1);

    assert!(
        cache
            .update_assistant(
                "session",
                "assistant:turn",
                &snapshot_with_retry(Some(retry("rate limited"))),
            )
            .unwrap()
            .is_none()
    );

    let page = cache.page("session", None, 50).unwrap();
    let hint = page.internal_retry.unwrap();
    assert_eq!(hint.event_id, "assistant:turn");
    assert_eq!(hint.reason, "rate limited");
    assert_eq!((hint.attempt, hint.max_attempts), (Some(2), Some(4)));
    assert_eq!(page.message_revisions["assistant:turn"], first.revision);
    assert_eq!(page.messages[0].event_id, "assistant:turn");
    assert!(page.messages[0].content.is_empty());
    assert!(
        page.messages[0].parts.is_empty(),
        "the wait is not a stored Part"
    );
}

#[test]
fn explicit_clear_ends_the_wait_without_removing_history_or_reusing_revision() {
    let cache = HistoryCache::default();
    let first = cache
        .update_assistant(
            "session",
            "assistant:turn",
            &snapshot_with_retry(Some(retry("network error"))),
        )
        .unwrap()
        .unwrap();
    let clear = cache
        .update_assistant("session", "assistant:turn", &snapshot_with_retry(None))
        .unwrap()
        .unwrap();

    assert_eq!(clear.internal_retry, None);
    assert_eq!(clear.parts.len(), 0);
    assert_eq!(clear.revision, first.revision + 1);
    let wire = serde_json::to_value(&clear).unwrap();
    assert!(wire.get("internalRetry").unwrap().is_null());

    let page = cache.page("session", None, 50).unwrap();
    assert!(page.internal_retry.is_none());
    assert_eq!(page.message_revisions["assistant:turn"], clear.revision);
    assert_eq!(page.messages.len(), 1, "clearing the wait keeps history");
    assert_eq!(page.messages[0].event_id, "assistant:turn");
}

#[test]
fn settlement_and_rebinding_clear_the_wait_without_reconstructing_it() {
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
            &snapshot_with_retry(Some(retry("overloaded"))),
        )
        .unwrap();
    cache
        .set_final_assistant("session", "assistant:turn-one", "final".into(), Vec::new())
        .unwrap();
    let settled = cache.page("session", None, 50).unwrap();
    assert!(settled.internal_retry.is_none());
    assert_eq!(settled.messages[0].content, "final");

    cache
        .update_assistant(
            "session",
            "assistant:turn-two",
            &snapshot_with_retry(Some(retry("overloaded"))),
        )
        .unwrap();
    cache
        .finish_assistant(
            "session",
            "assistant:turn-two",
            false,
            Some("native".into()),
        )
        .unwrap();
    assert!(
        cache
            .page("session", None, 50)
            .unwrap()
            .internal_retry
            .is_none()
    );

    cache.enter_turn("session").unwrap();
    cache
        .update_assistant(
            "session",
            "assistant:turn-three",
            &snapshot_with_retry(Some(retry("overloaded"))),
        )
        .unwrap();
    cache.leave_turn("session");
    assert!(
        cache
            .page("session", None, 50)
            .unwrap()
            .internal_retry
            .is_none()
    );

    cache
        .update_assistant(
            "session",
            "assistant:turn-four",
            &snapshot_with_retry(Some(retry("overloaded"))),
        )
        .unwrap();
    assert!(
        cache
            .page("session", None, 50)
            .unwrap()
            .internal_retry
            .is_some()
    );
    assert!(
        cache
            .try_begin_load("session", "provider-b", "workspace", false, false)
            .unwrap()
            .expect("no competing history reader")
    );
    let rebound = cache.page("session", None, 50).unwrap();
    assert!(
        rebound.internal_retry.is_none(),
        "rebinding never restores an old wait"
    );
    cache.finish_load("session", Ok(Vec::new())).unwrap();
}
