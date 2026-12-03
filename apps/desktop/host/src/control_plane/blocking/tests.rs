#![cfg(test)]
#![allow(
    clippy::disallowed_methods,
    reason = "Synchronous test roots enter the shared runtime; the nested entry runs only on the owned blocking worker."
)]

use super::*;

#[test]
fn async_owner_awaits_sync_work_preserves_failure_and_can_retry_after_worker_panic() {
    tauri::async_runtime::block_on(async {
        let success = tauri::async_runtime::spawn(async {
            run("Synchronous protocol", || {
                tauri::async_runtime::block_on(async { Ok(42) })
            })
            .await
        })
        .await
        .unwrap();
        assert_eq!(success.unwrap(), 42);

        let source = ErrorScope::named("previewIntegrationProtocol")
            .source(std::io::Error::other("protocol producer failed"));
        let retained = source.clone();
        let failure = run::<()>("Service protocol", move || Err(retained.into()))
            .await
            .unwrap_err();
        let projected = crate::response::AppResponse::from_scoped_result::<(), _>(
            ErrorScope::named("resume_change_execution"),
            sdable_core::session_context::OutputLocale::EnUs,
            Err(failure),
        );
        assert_eq!(projected.completed().code, source.code.get());
        assert_eq!(projected.completed().data, source.diagnostic_data());

        let failure = run::<()>("Synchronous owner", || panic!("worker failed"))
            .await
            .unwrap_err();
        let projected = ErrorScope::named("resume_change_execution").capture(failure);
        assert_eq!(
            projected.code,
            ErrorScope::named("hostBlockingTaskFailed")
                .descriptor()
                .code
        );
        assert!(projected.error_id().is_some());
        assert!(
            projected
                .diagnostic_data()
                .to_string()
                .contains("worker failed")
        );
        assert_eq!(run("Explicit retry", || Ok(43)).await.unwrap(), 43);
    });
}

#[test]
fn dropping_the_wait_keeps_the_workers_owned_lease_until_actual_completion() {
    use std::sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    };
    struct Lease(Arc<AtomicBool>);
    impl Drop for Lease {
        fn drop(&mut self) {
            self.0.store(false, Ordering::SeqCst);
        }
    }
    tauri::async_runtime::block_on(async {
        let held = Arc::new(AtomicBool::new(true));
        let lease = Lease(held.clone());
        let (started_tx, started_rx) = tokio::sync::oneshot::channel();
        let (release_tx, release_rx) = mpsc::channel();
        let (finished_tx, finished_rx) = tokio::sync::oneshot::channel();
        let waiter = tauri::async_runtime::spawn(run("Owned operation", move || {
            let guard = lease;
            let _ = started_tx.send(());
            release_rx.recv().map_err(ErrorInput::source)?;
            drop(guard);
            let _ = finished_tx.send(());
            Ok(())
        }));
        started_rx.await.unwrap();
        waiter.abort();
        assert!(waiter.await.is_err());
        assert!(held.load(Ordering::SeqCst));
        release_tx.send(()).unwrap();
        tokio::time::timeout(std::time::Duration::from_secs(2), finished_rx)
            .await
            .unwrap()
            .unwrap();
        assert!(!held.load(Ordering::SeqCst));
    });
}
