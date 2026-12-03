#![cfg(test)]
use super::*;
use std::sync::mpsc;
use std::time::Duration;

#[test]
fn another_session_streams_while_idle_admission_holds_its_original_session() {
    let cache = Arc::new(HistoryCache::default());
    let (held_tx, held_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    let idle_cache = Arc::clone(&cache);
    let idle = std::thread::spawn(move || {
        idle_cache
            .with_idle("held", |last_used| {
                assert!(last_used.is_none());
                held_tx.send(()).unwrap();
                release_rx.recv().unwrap();
                Ok(())
            })
            .unwrap();
    });
    held_rx.recv_timeout(Duration::from_secs(2)).unwrap();

    let (same_tx, same_rx) = mpsc::channel();
    let same_cache = Arc::clone(&cache);
    let same = std::thread::spawn(move || {
        same_cache.enter_turn("held").unwrap();
        same_tx.send(()).unwrap();
    });
    let (other_tx, other_rx) = mpsc::channel();
    let other_cache = Arc::clone(&cache);
    let other = std::thread::spawn(move || {
        other_cache.enter_turn("streaming").unwrap();
        let snapshot = AgentTurnSnapshot {
            acp_message_parts: Default::default(),
            provider_duration_ms: None,
            internal_retry: None,
            provider_turns: Vec::new(),
            native_tool_bindings: Vec::new(),
            tool_invocation_bindings: Vec::new(),
            parts: vec![tests::stream_part(0, "独立会话🌿")],
            context_preparation: None,
        };
        let update = other_cache
            .update_assistant("streaming", "assistant", &snapshot)
            .unwrap()
            .unwrap();
        let page = other_cache.page("streaming", None, 50).unwrap();
        other_cache.leave_turn("streaming");
        other_tx.send((update, page)).unwrap();
    });
    let progressed = other_rx.recv_timeout(Duration::from_secs(2));
    let same_progressed = same_rx.try_recv().is_ok();
    release_tx.send(()).unwrap();
    idle.join().unwrap();
    same.join().unwrap();
    other.join().unwrap();
    let (update, page) = progressed.expect("another Session must not wait for idle admission");
    assert!(
        !same_progressed,
        "the same Session must retain its exclusion"
    );
    assert_eq!(page.messages[0].content, "独立会话🌿");
    assert_eq!(page.message_revisions["assistant"], update.revision);
    assert!(cache.with_idle("held", |_| Ok(())).unwrap().is_none());
    cache.leave_turn("held");
    assert!(cache.with_idle("held", |_| Ok(())).unwrap().is_some());
}

#[test]
fn failed_load_wakes_its_waiter_and_retry_preserves_other_session_history() {
    let cache = Arc::new(HistoryCache::default());
    assert_eq!(
        cache
            .try_begin_load("loading", "provider", "/workspace", false, false)
            .unwrap(),
        Some(true)
    );
    let (done_tx, done_rx) = mpsc::channel();
    let waiting_cache = Arc::clone(&cache);
    let waiter = std::thread::spawn(move || {
        waiting_cache
            .wait_for_load("loading", Instant::now() + Duration::from_secs(3))
            .unwrap();
        done_tx
            .send(waiting_cache.messages("loading").unwrap().1)
            .unwrap();
    });
    let snapshot = AgentTurnSnapshot {
        acp_message_parts: Default::default(),
        provider_duration_ms: None,
        internal_retry: None,
        provider_turns: Vec::new(),
        native_tool_bindings: Vec::new(),
        tool_invocation_bindings: Vec::new(),
        parts: vec![tests::stream_part(0, "保留正文")],
        context_preparation: None,
    };
    cache
        .update_assistant("other", "assistant", &snapshot)
        .unwrap();
    cache
        .finish_load("loading", Err(("Provider unavailable".into(), true)))
        .unwrap();
    let status = done_rx.recv_timeout(Duration::from_secs(2)).unwrap();
    waiter.join().unwrap();
    assert!(matches!(
        status,
        crate::AgentHistoryStatus::Unavailable {
            retryable: true,
            ..
        }
    ));
    assert_eq!(
        cache
            .try_begin_load("loading", "provider", "/workspace", true, false)
            .unwrap(),
        Some(true)
    );
    cache.finish_load("loading", Ok(Vec::new())).unwrap();
    cache.enter_turn("loading").unwrap();
    cache.leave_turn("loading");
    assert!(matches!(
        cache.page("loading", None, 50).unwrap().history,
        crate::AgentHistoryStatus::Loaded
    ));
    assert_eq!(
        cache.page("other", None, 50).unwrap().messages[0].content,
        "保留正文"
    );
}
