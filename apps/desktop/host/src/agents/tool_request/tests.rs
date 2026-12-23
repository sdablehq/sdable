#![cfg(test)]
use super::*;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

#[test]
fn cancellation_only_settles_registered_waits_and_normal_completion_unregisters() {
    let request = ToolRequestCancellation::default();
    let other = ToolRequestCancellation::default();
    let calls = Arc::new(AtomicUsize::new(0));
    let observed = Arc::clone(&calls);
    let completed = request.on_cancel(move || {
        observed.fetch_add(100, Ordering::SeqCst);
    });
    drop(completed);
    let observed = Arc::clone(&calls);
    let waiting = request.on_cancel(move || {
        observed.fetch_add(1, Ordering::SeqCst);
    });
    request.cancel();
    request.cancel();
    drop(waiting);
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    assert!(request.check().is_err());
    assert!(other.check().is_ok());
    let observed = Arc::clone(&calls);
    let _late = request.on_cancel(move || {
        observed.fetch_add(1, Ordering::SeqCst);
    });
    assert_eq!(calls.load(Ordering::SeqCst), 2);
}

#[test]
fn request_scope_restores_after_panic_and_does_not_borrow_the_next_call() {
    let first = ToolRequestCancellation::default();
    let inner = ToolRequestCancellation::default();
    inner.cancel();
    with_tool_request(first, || {
        let panic = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            with_tool_request(inner, || {
                assert!(current_tool_request().unwrap().is_cancelled());
                panic!("original handler failed");
            });
        }));
        assert!(panic.is_err());
        assert!(!current_tool_request().unwrap().is_cancelled());
    });
    assert!(current_tool_request().is_none());
}
