#![cfg(test)]
use super::*;
use std::cell::Cell;

fn projected_error(owner: &UpdateDiscovery) -> ScopedError {
    let status = owner.status().unwrap();
    assert_eq!(status.phase, "failed");
    assert!(owner.candidate().is_err());
    crate::response::error_from_response(&serde_json::to_value(status.error.unwrap()).unwrap())
        .unwrap()
}

#[tokio::test]
async fn failed_and_unwound_checks_finish_the_original_owner_and_allow_explicit_retry() {
    for mode in ["error", "before-await", "after-await"] {
        let owner = UpdateDiscovery::default();
        let producer = SCOPE.message("original update source failed");
        let failure = owner
            .receive_check(
                async {
                    if mode == "before-await" {
                        panic!("update producer panicked before await");
                    }
                    tokio::task::yield_now().await;
                    if mode == "after-await" {
                        panic!("update producer panicked after await");
                    }
                    Err(producer.clone().into())
                },
                || {},
                || owner.status(),
            )
            .await
            .err()
            .expect("the injected check failure must be returned");
        let stored = projected_error(&owner);
        assert_eq!(stored.code, failure.code);
        assert_eq!(stored.error_id(), failure.error_id());
        if mode == "error" {
            assert_eq!(failure.code, producer.code);
            assert_eq!(failure.error_id(), producer.error_id());
        }
        assert!(owner.operation.try_lock().is_ok());
        let retried = owner
            .receive_check(async { Ok(None) }, || {}, || owner.status())
            .await
            .unwrap();
        assert_eq!(retried.phase, "current");
        assert!(retried.error.is_none());
    }
}

#[tokio::test]
async fn projection_unwind_only_fails_checking_and_never_overwrites_committed_current() {
    for publication in [1, 2] {
        let owner = UpdateDiscovery::default();
        let events = Cell::new(0);
        let source_calls = Cell::new(0);
        let failure = owner
            .receive_check(
                async {
                    source_calls.set(source_calls.get() + 1);
                    Ok(None)
                },
                || {
                    events.set(events.get() + 1);
                    if events.get() == publication {
                        panic!("update projection panicked");
                    }
                },
                || owner.status(),
            )
            .await
            .err()
            .expect("the injected check failure must be returned");
        if publication == 1 {
            assert_eq!(source_calls.get(), 0);
            assert_eq!(projected_error(&owner).error_id(), failure.error_id());
        } else {
            assert_eq!(source_calls.get(), 1);
            let status = owner.status().unwrap();
            assert_eq!(status.phase, "current");
            assert!(status.error.is_none());
            assert!(owner.candidate().is_err());
        }
        assert!(owner.operation.try_lock().is_ok());
    }
}

#[tokio::test]
async fn ordinary_failure_survives_failed_publication_or_owner_save_with_its_identity() {
    for handling in ["publication", "save"] {
        let owner = UpdateDiscovery::default();
        let producer = SCOPE.message("original update source failed");
        let events = Cell::new(0);
        let failure = owner
            .receive_check(
                async {
                    if handling == "save" {
                        let _ = std::panic::catch_unwind(AssertUnwindSafe(|| {
                            let _locked = owner.state.lock().unwrap();
                            panic!("injected failed owner lock");
                        }));
                    }
                    Err(producer.clone().into())
                },
                || {
                    events.set(events.get() + 1);
                    if handling == "publication" && events.get() == 2 {
                        panic!("failure projection also panicked");
                    }
                },
                || owner.status(),
            )
            .await
            .err()
            .expect("the injected check failure must be returned");
        assert_eq!(failure.code, producer.code);
        assert_eq!(failure.error_id(), producer.error_id());
        assert_eq!(
            failure.diagnostic_data()["handlingErrors"]
                .as_array()
                .unwrap()
                .len(),
            1
        );
        assert!(owner.operation.try_lock().is_ok());
        if handling == "publication" {
            assert_eq!(projected_error(&owner).error_id(), producer.error_id());
        } else {
            assert!(owner.status().is_err());
            let uncommitted = owner.state.lock().err().unwrap().into_inner();
            assert_eq!(uncommitted.status.phase, "checking");
            assert!(uncommitted.candidate.is_none());
        }
    }
}

#[tokio::test]
async fn duplicate_observer_never_runs_or_settles_the_original_check() {
    let owner = UpdateDiscovery::default();
    let _operation = owner.operation.lock().await;
    owner
        .replace(
            CheckStatus {
                phase: "checking".into(),
                ..Default::default()
            },
            None,
        )
        .unwrap();
    let observed = owner
        .receive_check(
            async {
                panic!("duplicate source must not execute");
            },
            || panic!("duplicate must not publish"),
            || owner.status(),
        )
        .await
        .unwrap();
    assert_eq!(observed.phase, "checking");
    assert!(owner.status().unwrap().error.is_none());
}
