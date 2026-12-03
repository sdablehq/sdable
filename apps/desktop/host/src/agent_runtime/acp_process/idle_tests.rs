#![cfg(test)]
use super::*;

#[test]
fn output_failure_retry_receives_completed_reader_without_repeating_child_close() {
    let owners = AcpProcessOwners::default();
    let process = super::tests::spawn(&owners, "cat >/dev/null; exit 0");
    let executions = Arc::new(AtomicU64::new(0));
    let observed = Arc::clone(&executions);
    process
        .start_reader(
            "idleOutputFailureFixture",
            move || {
                observed.fetch_add(1, Ordering::AcqRel);
                Err(ErrorInput::source(std::io::Error::new(
                    std::io::ErrorKind::Other,
                    "fixture output receive failed",
                )))
            },
            |_| {},
        )
        .unwrap();
    assert!(
        process
            .workers
            .wait_readers_until(Instant::now() + Duration::from_secs(2))
    );
    process.begin_idle_close().unwrap();
    let (facts, _) = process
        .close_changed
        .wait_timeout_while(
            process.facts.lock().unwrap(),
            Duration::from_secs(3),
            |facts| facts.failure.is_none(),
        )
        .unwrap();
    let original_child = facts.child_status.unwrap();
    drop(facts);
    let failed = process.idle_close_state().unwrap();
    assert!(matches!(failed, IdleCloseState::Failed(_)));
    assert!(!process.is_settled());
    assert_eq!(owners.unsettled_count().unwrap(), 1);
    process.retry_idle_close().unwrap();
    process
        .wait_idle_close(Instant::now() + Duration::from_secs(3))
        .unwrap();
    assert_eq!(
        process.facts.lock().unwrap().child_status,
        Some(original_child)
    );
    assert_eq!(executions.load(Ordering::Acquire), 1);
    assert!(!process.facts.lock().unwrap().force_started);
    owners
        .complete_idle_close("", &process.instance_id)
        .unwrap();
    assert_eq!(owners.unsettled_count().unwrap(), 0);
}
