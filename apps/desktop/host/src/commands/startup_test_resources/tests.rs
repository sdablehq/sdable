#![cfg(test)]
use super::*;
#[test]
fn group_lock_and_reverse_cleanup_allow_retry() {
    let lease = TestLease::acquire("group-test").unwrap();
    assert!(TestLease::active("group-test"));
    assert!(TestLease::acquire("group-test").is_err());
    let mut order = vec![];
    assert!(
        stop_all(3, |i| {
            order.push(i);
            if i == 1 {
                Err("unresolved".into())
            } else {
                Ok(())
            }
        })
        .is_err()
    );
    assert_eq!(order, vec![2, 1, 0]);
    drop(lease);
    assert!(!TestLease::active("group-test"));
    assert!(TestLease::acquire("group-test").is_ok());
}

#[test]
fn cancellation_is_scoped_to_exact_run_and_does_not_escape_retry() {
    let lease = TestLease::acquire("cancel-test").unwrap();
    lease.bind("first").unwrap();
    assert!(TestLease::request_cancel("cancel-test", "stale").is_err());
    assert!(lease.check().is_ok());
    TestLease::request_cancel("cancel-test", "first").unwrap();
    assert!(TestLease::cancelling("cancel-test"));
    assert!(lease.check().is_err());
    let mut order = vec![];
    stop_all(3, |index| {
        order.push(index);
        Ok(())
    })
    .unwrap();
    assert_eq!(order, vec![2, 1, 0]);
    drop(lease);
    let retry = TestLease::acquire("cancel-test").unwrap();
    retry.bind("second").unwrap();
    assert!(!TestLease::cancelling("cancel-test"));
    assert!(TestLease::request_cancel("cancel-test", "first").is_err());
    assert!(retry.check().is_ok());
}
