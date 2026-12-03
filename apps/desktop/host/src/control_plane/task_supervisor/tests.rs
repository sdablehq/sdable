#![cfg(test)]
use super::*;
use std::sync::atomic::AtomicUsize;

fn runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .unwrap()
}
fn owner(runtime: &tokio::runtime::Runtime) -> (TaskSupervisor, Arc<Mutex<Vec<ScopedError>>>) {
    let failures = Arc::new(Mutex::new(Vec::new()));
    let captured = Arc::clone(&failures);
    (
        TaskSupervisor::new(
            runtime.handle().clone(),
            || {},
            move |error| captured.lock().unwrap().push(error),
        ),
        failures,
    )
}
fn drain(runtime: &tokio::runtime::Runtime, owner: &TaskSupervisor) {
    assert!(
        runtime
            .block_on(owner.wait_settled(std::time::Instant::now() + Duration::from_secs(3), true))
            .unwrap(),
        "owner must receive every accepted result"
    );
}

#[test]
fn immediate_results_and_discarded_observation_still_settle_once() {
    let runtime = runtime();
    let (owner, failures) = owner(&runtime);
    let facts = Arc::new(Mutex::new(Vec::new()));
    for after_await in [false, true] {
        let facts = Arc::clone(&facts);
        owner
            .submit(
                "accepted-work",
                TaskLifetime::Work,
                async move {
                    if after_await {
                        tokio::task::yield_now().await;
                    }
                    panic!("injected worker unwind")
                },
                move |result: Result<(), ScopedError>| async move {
                    facts.lock().unwrap().push(result.unwrap_err());
                    Ok(())
                },
            )
            .unwrap();
    }
    let facts2 = Arc::clone(&facts);
    let ordinary = ErrorScope::named("changeAuthorityRejected").message("ordinary denial");
    let id = ordinary.error_id().unwrap().to_owned();
    let (tx, rx) = tokio::sync::oneshot::channel::<()>();
    drop(rx);
    owner
        .submit(
            "ordinary-result",
            TaskLifetime::Work,
            async move { TaskOutcome::from_scoped_result(Err::<(), _>(ordinary)) },
            move |result| async move {
                facts2.lock().unwrap().push(result.unwrap().unwrap_err());
                let _ = tx.send(());
                Ok(())
            },
        )
        .unwrap();
    drain(&runtime, &owner);
    let facts = facts.lock().unwrap();
    assert_eq!(facts.len(), 3);
    assert_eq!(
        facts
            .iter()
            .filter(|error| error.code == ErrorScope::named("hostTaskPanicked").descriptor().code)
            .count(),
        2
    );
    assert_eq!(
        facts
            .iter()
            .filter(|error| error.error_id() == Some(id.as_str()))
            .count(),
        1
    );
    assert!(failures.lock().unwrap().is_empty());
}

#[test]
fn exit_admission_serializes_registration_and_refuses_unstarted_work() {
    let runtime = runtime();
    let (owner, _) = owner(&runtime);
    let exit = super::super::exit::ExitCoordinator::default();
    let (release, wait) = tokio::sync::oneshot::channel();
    owner
        .submit_top_level(
            &exit,
            "before-exit",
            async { TaskOutcome::infallible(wait.await.unwrap()) },
            |_| async { Ok(()) },
        )
        .unwrap();
    exit.review_exit().unwrap();
    let ran = Arc::new(AtomicBool::new(false));
    let work = Arc::clone(&ran);
    assert!(
        owner
            .submit_top_level(
                &exit,
                "after-exit",
                async move {
                    work.store(true, Ordering::Release);
                    TaskOutcome::infallible(())
                },
                |_| async { Ok(()) }
            )
            .is_err()
    );
    assert!(
        runtime
            .block_on(owner.finish_work(Duration::from_millis(10)))
            .is_err()
    );
    release.send(()).unwrap();
    runtime
        .block_on(owner.finish_work(Duration::from_secs(2)))
        .unwrap();
    assert!(!ran.load(Ordering::Acquire));
}

#[test]
fn cancelled_exit_waits_for_old_maintenance_before_restart() {
    let runtime = runtime();
    let (owner, _) = owner(&runtime);
    let exit = super::super::exit::ExitCoordinator::default();
    let (release, wait) = tokio::sync::oneshot::channel();
    owner
        .submit(
            "maintenance",
            TaskLifetime::Maintenance,
            async { TaskOutcome::infallible(wait.await.unwrap()) },
            |_| async { Ok(()) },
        )
        .unwrap();
    owner.stop_maintenance();
    assert!(
        runtime
            .block_on(owner.resume_maintenance(&exit, Duration::from_millis(20), || Ok(())))
            .is_err()
    );
    assert!(owner.maintenance_stopping());
    release.send(()).unwrap();
    assert!(
        runtime
            .block_on(owner.resume_maintenance(&exit, Duration::from_secs(2), || Ok(())))
            .unwrap()
    );
    assert!(!owner.maintenance_stopping());
    assert!(
        !runtime
            .block_on(owner.resume_maintenance(&exit, Duration::from_millis(10), || Ok(())))
            .unwrap()
    );
    let completed = Arc::new(AtomicBool::new(false));
    let recorded = Arc::clone(&completed);
    owner
        .submit(
            "maintenance",
            TaskLifetime::Maintenance,
            async { TaskOutcome::infallible(()) },
            move |_| async move {
                recorded.store(true, Ordering::Release);
                Ok(())
            },
        )
        .unwrap();
    drain(&runtime, &owner);
    assert!(completed.load(Ordering::Acquire));
}

#[test]
fn a_new_exit_rejects_previous_cancelled_maintenance_restart() {
    let runtime = runtime();
    let (owner, _) = owner(&runtime);
    let exit = super::super::exit::ExitCoordinator::default();
    owner.stop_maintenance();
    exit.review_exit().unwrap();
    let restarted = AtomicBool::new(false);
    assert!(
        runtime
            .block_on(owner.resume_maintenance(&exit, Duration::from_secs(1), || {
                restarted.store(true, Ordering::Release);
                Ok(())
            }))
            .is_err()
    );
    assert!(!restarted.load(Ordering::Acquire));
    assert!(owner.maintenance_stopping());
}

#[test]
fn a_started_blocking_worker_remains_owned_until_its_actual_result_is_received() {
    let runtime = runtime();
    let (owner, failures) = owner(&runtime);
    let (started_tx, started_rx) = std::sync::mpsc::channel();
    let (release_tx, release_rx) = std::sync::mpsc::channel();
    let settled = Arc::new(AtomicUsize::new(0));
    let received = Arc::clone(&settled);
    owner
        .try_submit_blocking(
            "owned blocking work",
            TaskLifetime::Work,
            move || {
                started_tx.send(()).unwrap();
                release_rx.recv().unwrap();
                TaskOutcome::infallible(7)
            },
            move |result| async move {
                assert_eq!(result?, 7);
                received.fetch_add(1, Ordering::AcqRel);
                Ok(())
            },
        )
        .unwrap();
    started_rx.recv_timeout(Duration::from_secs(2)).unwrap();
    assert!(
        runtime
            .block_on(owner.finish_work(Duration::from_millis(20)))
            .is_err()
    );
    assert_eq!(settled.load(Ordering::Acquire), 0);
    release_tx.send(()).unwrap();
    runtime
        .block_on(owner.finish_work(Duration::from_secs(2)))
        .unwrap();
    assert_eq!(settled.load(Ordering::Acquire), 1);
    assert!(failures.lock().unwrap().is_empty());
}

#[test]
fn ordinary_error_survives_settlement_failure_before_and_after_await() {
    let runtime = runtime();
    let (owner, failures) = owner(&runtime);
    let mut identities = Vec::new();
    for mode in 2..4 {
        let primary =
            ErrorScope::named("changeAuthorityRejected").message("original ordinary failure");
        let handling = ErrorScope::named("errorHandlingFailed").message("settlement returned Err");
        identities.push((
            primary.error_id().unwrap().to_owned(),
            (mode == 3).then(|| handling.error_id().unwrap().to_owned()),
        ));
        owner
            .submit(
                "ordinary-error-settlement",
                TaskLifetime::Work,
                async move { TaskOutcome::from_scoped_result(Err::<(), _>(primary)) },
                move |outcome: Result<Result<(), ScopedError>, ScopedError>| async move {
                    tokio::task::yield_now().await;
                    if mode == 3 {
                        let mut enhanced = outcome.unwrap().unwrap_err();
                        enhanced.handling_failed(handling);
                        Err(enhanced)
                    } else {
                        Err(handling)
                    }
                },
            )
            .unwrap();
    }
    drain(&runtime, &owner);
    let failures = failures.lock().unwrap();
    assert_eq!(failures.len(), 2);
    for (identity, enhanced_handling_id) in identities {
        let failure = failures
            .iter()
            .find(|failure| failure.error_id() == Some(identity.as_str()))
            .expect("an ordinary producer error must survive its settlement failure");
        assert_eq!(
            failure.code,
            ErrorScope::named("changeAuthorityRejected")
                .descriptor()
                .code
        );
        assert_eq!(failure.technical_detail, "original ordinary failure");
        let diagnostics = failure.minimal_diagnostic_data();
        assert_eq!(diagnostics["handlingErrors"].as_array().unwrap().len(), 1);
        if let Some(handling_id) = enhanced_handling_id {
            assert_eq!(
                diagnostics["handlingErrors"][0]["data"]["errorId"], handling_id,
                "the enhanced result returned by the original settlement must not be replaced or appended twice"
            );
            assert_eq!(
                diagnostics["handlingErrors"][0]["data"]["technicalDetail"],
                "settlement returned Err"
            );
        }
    }
}
