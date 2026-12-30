#![cfg(test)]
use super::*;
use serde_json::json;

fn notice(timing: Timing) -> Notification<String> {
    Notification {
        field: "sample",
        revision: "rev".into(),
        data: json!({"updated":true}),
        guidance: "check",
        timing,
    }
}

#[test]
fn next_turn_material_is_not_offered_at_tool_completion() {
    let mut input = AgentInput {
        instructions: "task".into(),
        context: json!({"prior":1}),
        user_message: "hello".into(),
    };
    assert!(
        notice(Timing::NextTurn)
            .offer(&mut input, Timing::Earliest)
            .is_none()
    );
    assert_eq!(input.context, json!({"prior":1}));
    assert_eq!(
        notice(Timing::NextTurn)
            .offer(&mut input, Timing::NextTurn)
            .as_deref(),
        Some("rev")
    );
    assert_eq!(input.user_message, "hello");
    assert_eq!(input.context, json!({"prior":1,"sample":{"updated":true}}));
}

fn immediately(work: Box<dyn FnOnce() + Send>) -> bool {
    work();
    true
}

#[test]
fn only_the_current_dispatch_may_poll_and_replays_are_suppressed() {
    let source: Source = Arc::new(|_| Some(notice(Timing::Earliest)));
    let mut params = json!({});
    let mut window = Window::open(&source, &mut params);
    let rpc = json!({"id":"notice","params":params["_meta"]["sdable.com/notifications"]});
    assert!(!window.dispatch(&json!({"params":{"token":"other"}}), immediately));
    assert!(window.dispatch(&rpc, immediately));
    assert_eq!(
        window.completed().unwrap()["result"]["context"]["sample"]["updated"],
        true
    );
    assert!(window.dispatch(&rpc, immediately));
    assert!(window.completed().unwrap()["result"].is_null());
    let mut next = Window::open(&source, &mut json!({}));
    assert!(!next.dispatch(&rpc, immediately));
}

#[test]
fn expired_and_cancelled_requests_skip_the_source() {
    let source: Source = Arc::new(|_| panic!("cancelled probe executed"));
    let mut params = json!({});
    let mut window = Window::open(&source, &mut params);
    let mut rpc = json!({"id":"notice","params":params["_meta"]["sdable.com/notifications"]});
    rpc["params"]["expiresAt"] = json!(1);
    assert!(!window.dispatch(&rpc, immediately));
    rpc["params"]["expiresAt"] = Value::Null;
    let mut work = None;
    assert!(window.dispatch(&rpc, |job| {
        work = Some(job);
        true
    }));
    assert!(window.completed().is_none());
    assert!(!window.dispatch(&rpc, immediately));
    drop(window);
    work.unwrap()();
}

#[test]
fn old_probe_returning_during_a_new_query_cannot_fill_the_new_reply() {
    use std::sync::{Mutex, mpsc};
    let (entered, started) = mpsc::channel();
    let (release, waiting) = mpsc::channel();
    let waiting = Mutex::new(waiting);
    let first = AtomicBool::new(true);
    let source: Source = Arc::new(move |probe| {
        let mut fact = notice(Timing::Earliest);
        if first.swap(false, Ordering::Relaxed) {
            entered.send(()).unwrap();
            waiting
                .lock()
                .unwrap()
                .recv_timeout(Duration::from_secs(3))
                .unwrap();
            assert!(!probe.active());
            fact.data = json!("old");
        } else {
            fact.data = json!("new");
        }
        Some(fact)
    });
    std::thread::scope(|scope| {
        let mut params = json!({});
        let mut old = Window::open(&source, &mut params);
        let rpc = json!({"id":"notice","params":params["_meta"]["sdable.com/notifications"]});
        let mut job = None;
        assert!(old.dispatch(&rpc, |work| {
            job = Some(work);
            true
        }));
        let worker = scope.spawn(job.take().unwrap());
        started.recv_timeout(Duration::from_secs(2)).unwrap();
        drop(old);
        let mut next = Window::open(&source, &mut params);
        assert!(!next.dispatch(&rpc, immediately));
        let rpc = json!({"id":"notice","params":params["_meta"]["sdable.com/notifications"]});
        assert!(next.dispatch(&rpc, |work| {
            job = Some(work);
            true
        }));
        release.send(()).unwrap();
        worker.join().unwrap();
        assert!(next.completed().is_none());
        job.unwrap()();
        assert_eq!(
            next.completed().unwrap()["result"]["context"]["sample"],
            "new"
        );
    });
}

#[tokio::test]
async fn workspace_and_observer_with_equal_revisions_keep_their_own_delivery_time() {
    let observer = || Notification {
        field: "ideaReview",
        ..notice(Timing::NextTurn)
    };
    let snapshot = std::sync::atomic::AtomicUsize::new(0);
    let source: Source = Arc::new(move |_| match snapshot.fetch_add(1, Ordering::Relaxed) {
        0 => Some(observer()),
        1 | 2 => Some(Notification {
            field: "workspaceTargetAdvanced",
            ..notice(Timing::Earliest)
        }),
        _ => Some(Notification {
            revision: "second".into(),
            data: json!("new"),
            ..observer()
        }),
    });
    let mut input = AgentInput {
        instructions: "task".into(),
        context: json!({}),
        user_message: "hello".into(),
    };
    let current = prepare(Arc::clone(&source), &mut input).await;
    assert_eq!(input.context, json!({"ideaReview":{"updated":true}}));
    let mut params = json!({});
    let mut window = Window::open(&current, &mut params);
    let rpc = json!({"id":"notice","params":params["_meta"]["sdable.com/notifications"]});
    assert!(window.dispatch(&rpc, immediately));
    assert_eq!(
        window.completed().unwrap()["result"]["context"],
        json!({"workspaceTargetAdvanced":{"updated":true}})
    );
    assert!(window.dispatch(&rpc, immediately));
    assert!(window.completed().unwrap()["result"].is_null());
    assert!(window.dispatch(&rpc, immediately));
    assert!(window.completed().unwrap()["result"].is_null());
    assert_eq!(input.user_message, "hello");
    drop(window);
    let mut next = AgentInput {
        instructions: "task".into(),
        context: json!({}),
        user_message: "continue".into(),
    };
    let _next_source = prepare(source, &mut next).await;
    assert_eq!(next.context, json!({"ideaReview":"new"}));
    assert_eq!(next.user_message, "continue");
}

#[tokio::test]
async fn slow_turn_start_does_not_consume_or_block_the_next_opportunity() {
    let (release, wait) = std::sync::mpsc::channel::<()>();
    let wait = std::sync::Mutex::new(wait);
    let first = AtomicBool::new(true);
    let source: Source = Arc::new(move |_| {
        if first.swap(false, Ordering::Relaxed) {
            let _ = wait.lock().unwrap().recv_timeout(Duration::from_secs(5));
        }
        Some(notice(Timing::Earliest))
    });
    let mut input = AgentInput {
        instructions: "task".into(),
        context: json!({}),
        user_message: "hello".into(),
    };
    let next = tokio::time::timeout(Duration::from_secs(2), prepare(source, &mut input))
        .await
        .unwrap();
    release.send(()).unwrap();
    assert_eq!(input.context, json!({}));
    assert!(next(Probe::new(Duration::from_secs(1))).is_some());
}
