#![cfg(test)]
use super::*;
use std::{sync::mpsc, thread, time::Duration};

fn wait_closed(access: &ResourceAccess<&str>, key: &'static str) {
    let limit = std::time::Instant::now() + Duration::from_secs(5);
    while access.try_use(&key).unwrap().is_some() {
        assert!(
            std::time::Instant::now() < limit,
            "retirement did not close admission"
        );
        thread::yield_now();
    }
}

#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "Concurrency contract owns and joins the exact retirement thread after releasing its reader."
)]
fn retirement_waits_for_actual_reader_and_isolates_other_scopes() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("source");
    std::fs::write(&path, "retained").unwrap();
    let access = Arc::new(ResourceAccess::default());
    let usage = access.try_use(&"attempt").unwrap().unwrap();
    let (finished, result) = mpsc::channel();
    let worker = {
        let access = access.clone();
        let path = path.clone();
        thread::spawn(move || {
            access
                .exclusive(&"attempt", || {
                    std::fs::remove_file(&path).map_err(ErrorInput::from)
                })
                .unwrap();
            finished.send(()).unwrap();
        })
    };
    wait_closed(&access, "attempt");
    assert!(access.try_use(&"other-project/attempt").unwrap().is_some());
    assert!(result.try_recv().is_err());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "retained");
    drop(usage);
    result.recv_timeout(Duration::from_secs(5)).unwrap();
    worker.join().unwrap();
    assert!(!path.exists());
}

#[test]
fn failed_retirement_releases_lock_but_preserves_source_for_explicit_retry() {
    let access = ResourceAccess::default();
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("source");
    std::fs::write(&path, "retained").unwrap();
    assert!(
        access
            .exclusive(&"workspace", || -> Result<(), ErrorInput> {
                Err("injected retirement failure".into())
            })
            .is_err()
    );
    let usage = access.try_use(&"workspace").unwrap().unwrap();
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "retained");
    drop(usage);
    access
        .exclusive(&"workspace", || {
            std::fs::remove_file(path).map_err(ErrorInput::from)
        })
        .unwrap();
}

#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "Contract test owns and joins the real blocking reader after cancelling its waiter."
)]
fn cancelled_waiter_does_not_release_the_blocking_reader_borrow() {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let access = Arc::new(ResourceAccess::default());
    let usage = access.try_use(&"attempt").unwrap().unwrap();
    let (release, held) = mpsc::channel();
    let (started, running) = mpsc::channel();
    let reader = runtime.spawn_blocking(move || {
        let _usage = usage;
        started.send(()).unwrap();
        held.recv().unwrap();
    });
    running.recv_timeout(Duration::from_secs(5)).unwrap();
    reader.abort();
    let (done, completion) = mpsc::channel();
    let writer = {
        let access = access.clone();
        thread::spawn(move || {
            access.exclusive(&"attempt", || Ok(())).unwrap();
            done.send(()).unwrap();
        })
    };
    wait_closed(&access, "attempt");
    assert!(completion.try_recv().is_err());
    release.send(()).unwrap();
    runtime.block_on(reader).unwrap();
    completion.recv_timeout(Duration::from_secs(5)).unwrap();
    writer.join().unwrap();
}

#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "The isolated test owns and joins the retirement thread while controlling its reader."
)]
fn bounded_retirement_keeps_writer_preference_and_does_not_run_after_deadline() {
    let access = Arc::new(ResourceAccess::default());
    let usage = access.try_use(&"attempt").unwrap().unwrap();
    let executed = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let worker = {
        let access = access.clone();
        let executed = executed.clone();
        thread::spawn(move || {
            let deadline = std::time::Instant::now() + Duration::from_millis(300);
            tauri::async_runtime::block_on(async {
                let guard = access
                    .exclusive_until(&"attempt", deadline, || {
                        if std::time::Instant::now() >= deadline {
                            Err(ErrorInput::message("deadline"))
                        } else {
                            Ok(())
                        }
                    })
                    .await?;
                executed.store(true, std::sync::atomic::Ordering::Release);
                drop(guard);
                Ok::<(), ErrorInput>(())
            })
        })
    };
    wait_closed(&access, "attempt");
    assert!(access.try_use(&"other").unwrap().is_some());
    assert!(worker.join().unwrap().is_err());
    assert!(!executed.load(std::sync::atomic::Ordering::Acquire));
    drop(usage);
    tauri::async_runtime::block_on(async {
        access
            .exclusive_until(
                &"attempt",
                std::time::Instant::now() + Duration::from_secs(2),
                || Ok(()),
            )
            .await
            .unwrap();
        let cancelled = access
            .exclusive_until(
                &"attempt",
                std::time::Instant::now() + Duration::from_secs(2),
                || Err(ErrorInput::message("cancelled")),
            )
            .await;
        assert!(cancelled.is_err());
    });
}
