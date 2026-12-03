#![cfg(test)]
use super::*;
use crate::git::tests::committed_repo;
use sdable_core::error::ErrorInput;
use std::sync::{Arc, mpsc};
use std::time::Duration;

fn test_git() -> Arc<Git> {
    Git::new(crate::control_plane::process::command_executor())
}

#[test]
fn async_entry_awaits_a_complete_operation_on_the_blocking_owner() {
    tauri::async_runtime::block_on(async {
        let folder = committed_repo();
        let source = folder.path().to_path_buf();
        let caller = std::thread::current().id();
        let git = test_git();
        let (head, worker, observed_head) = git
            .execute("Complete Git operation", move |session| {
                let head = session
                    .resolve_ref(&source, "HEAD")
                    .map_err(ErrorInput::source)?;
                let observed = session.observe(&source).map_err(ErrorInput::source)?;
                Ok((head, std::thread::current().id(), observed.head))
            })
            .await
            .expect("complete operation");
        assert!(!head.is_empty());
        assert_eq!(observed_head.as_deref(), Some(head.as_str()));
        assert_ne!(
            worker, caller,
            "the operation runs on the blocking owner, not the waiting async thread"
        );
    });
}

#[test]
fn dropping_the_async_wait_does_not_cancel_the_started_operation() {
    tauri::async_runtime::block_on(async {
        let git = test_git();
        let (started_tx, started_rx) = mpsc::channel();
        let (release_tx, release_rx) = mpsc::channel();
        let (worker_finished, finished) = mpsc::channel();
        let waiter = tauri::async_runtime::spawn(async move {
            git.execute::<()>("Dropped wait", move |_| {
                started_tx.send(()).expect("started");
                release_rx.recv().expect("release");
                let _ = worker_finished.send(());
                Ok(())
            })
            .await
        });
        started_rx
            .recv_timeout(Duration::from_secs(10))
            .expect("operation started");
        waiter.abort();
        release_tx.send(()).expect("release started operation");
        finished
            .recv_timeout(Duration::from_secs(10))
            .expect("a started operation must settle even after its waiter is gone");
    });
}

#[test]
fn synchronous_adapter_is_explicit_and_keeps_the_current_thread() {
    let folder = committed_repo();
    let source = folder.path().to_path_buf();
    let caller = std::thread::current().id();
    let (head, worker) = test_git()
        .execute_sync(|session| {
            Ok::<_, ErrorInput>((
                session
                    .resolve_ref(&source, "HEAD")
                    .map_err(ErrorInput::source)?,
                std::thread::current().id(),
            ))
        })
        .expect("sync adapter result");
    assert!(!head.is_empty());
    assert_eq!(
        worker, caller,
        "the explicit sync adapter does not introduce a second execution position"
    );
}

#[test]
fn execute_holds_the_repository_lease_through_post_verification() {
    tauri::async_runtime::block_on(async {
        let source = committed_repo();
        let source_path = source.path().to_path_buf();
        let git = test_git();
        let head = {
            let source = source_path.clone();
            git.execute("Fixture head", move |session| {
                session
                    .resolve_ref(&source, "HEAD")
                    .map_err(ErrorInput::source)
            })
            .await
            .expect("fixture head")
        };
        let (entered_tx, entered_rx) = mpsc::channel();
        let (release_tx, release_rx) = mpsc::channel();
        let (finished_tx, finished_rx) = mpsc::channel();
        let holder = git.clone();
        let holder_source = source_path.clone();
        let holder_head = head.clone();
        tauri::async_runtime::spawn(async move {
            holder
                .execute::<()>("Holder operation", move |session| {
                    session
                        .with_write(&holder_source, |operation| {
                            operation.run_git(
                                &holder_source,
                                &["update-ref", "refs/heads/first", &holder_head],
                            )?;
                            entered_tx.send(()).expect("entered");
                            release_rx.recv().expect("release");
                            operation.run_git(&holder_source, &["status", "--porcelain"])?;
                            operation.run_git(
                                &holder_source,
                                &["update-ref", "refs/heads/last", &holder_head],
                            )?;
                            Ok(())
                        })
                        .map_err(ErrorInput::source)
                })
                .await
                .expect("holder operation");
            finished_tx.send(()).expect("finished");
        });
        entered_rx
            .recv_timeout(Duration::from_secs(10))
            .expect("holder entered");
        let contender = git.clone();
        let contender_source = source_path.clone();
        let contender_head = head.clone();
        let (contended_tx, contended_rx) = mpsc::channel();
        tauri::async_runtime::spawn(async move {
            contender
                .execute::<()>("Contender operation", move |session| {
                    session
                        .with_write(&contender_source, |operation| {
                            contended_tx.send(()).expect("contended");
                            operation.run_git(
                                &contender_source,
                                &["update-ref", "refs/heads/contender", &contender_head],
                            )?;
                            Ok(())
                        })
                        .map_err(ErrorInput::source)
                })
                .await
                .expect("contender operation");
        });
        assert!(
            contended_rx
                .recv_timeout(Duration::from_millis(200))
                .is_err(),
            "another writer must not enter while the complete operation runs"
        );
        release_tx.send(()).expect("release holder");
        finished_rx
            .recv_timeout(Duration::from_secs(10))
            .expect("holder settled");
        contended_rx
            .recv_timeout(Duration::from_secs(10))
            .expect("contender settled after release");
    });
}
