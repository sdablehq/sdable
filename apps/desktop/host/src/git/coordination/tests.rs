#![cfg(test)]
use super::super::tests::{allocate_at_head, committed_repo, exact_head, test_session};
use super::*;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc,
};

#[cfg(unix)]
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "This repository concurrency test owns both finite writer threads and joins both results before returning."
)]
fn shared_worktree_and_alias_wait_for_the_whole_operation_and_its_process_lease() {
    let source = committed_repo();
    let other = committed_repo();
    let worktree = allocate_at_head(source.path(), "coordinated-worktree");
    let aliases = tempfile::tempdir().unwrap();
    let alias = aliases.path().join("repository");
    std::os::unix::fs::symlink(source.path(), &alias).unwrap();
    let git = test_session();
    let head = exact_head(source.path());
    let (entered_tx, entered_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    let (lease_tx, lease_rx) = mpsc::channel();
    let first_git = git.clone();
    let first_head = head.clone();
    let first = std::thread::spawn(move || {
        first_git.with_write(&alias, |operation| {
            operation.run_git(
                &alias,
                &["update-ref", "refs/heads/first-step", &first_head],
            )?;
            lease_tx
                .send(operation.permit.as_ref().unwrap().clone())
                .unwrap();
            entered_tx.send(()).unwrap();
            release_rx.recv().unwrap();
            operation.run_git(&alias, &["update-ref", "refs/heads/last-step", &first_head])?;
            Ok(())
        })
    });
    entered_rx.recv_timeout(Duration::from_secs(10)).unwrap();
    let process_lease = lease_rx.recv().unwrap();
    let (second_tx, second_rx) = mpsc::channel();
    let second_git = git.clone();
    let workspace = worktree.path.clone();
    let second = std::thread::spawn(move || {
        second_git.with_write(&workspace, |operation| {
            second_tx.send(()).unwrap();
            operation.run_git(
                &workspace,
                &["update-ref", "refs/heads/second-writer", &head],
            )?;
            Ok(())
        })
    });
    assert!(second_rx.recv_timeout(Duration::from_millis(150)).is_err());
    assert!(git.observe(source.path()).unwrap().head.is_some());
    git.with_write(other.path(), |operation| {
        operation.run_git(
            other.path(),
            &["update-ref", "refs/heads/independent", "HEAD"],
        )?;
        Ok(())
    })
    .unwrap();
    release_tx.send(()).unwrap();
    first.join().unwrap().unwrap();
    assert!(second_rx.recv_timeout(Duration::from_millis(150)).is_err());
    drop(process_lease);
    second_rx.recv_timeout(Duration::from_secs(10)).unwrap();
    second.join().unwrap().unwrap();
    assert_eq!(
        git.resolve_ref(source.path(), "refs/heads/first-step")
            .unwrap(),
        git.resolve_ref(source.path(), "refs/heads/last-step")
            .unwrap()
    );
    assert_eq!(
        git.resolve_ref(source.path(), "refs/heads/second-writer")
            .unwrap(),
        exact_head(source.path())
    );
}

#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "This test owns and joins the cancelled repository waiter before checking its absent effect and admitting the next request."
)]
fn cancelled_and_expired_waiters_have_no_effect_and_do_not_block_the_next_request() {
    let source = committed_repo();
    let git = test_session();
    let held = git
        .with_write(source.path(), |operation| {
            Ok(operation.permit.as_ref().unwrap().clone())
        })
        .unwrap();
    let cancelled = Arc::new(AtomicBool::new(false));
    let request_cancelled = cancelled.clone();
    let request = git.with_request_check(Arc::new(move || {
        if request_cancelled.load(Ordering::Acquire) {
            Err(
                sdable_core::error::ErrorScope::named("gitOperationCancelled")
                    .message("the original queued request was cancelled")
                    .into(),
            )
        } else {
            Ok(())
        }
    }));
    let repository = source.path().to_owned();
    let waiter = std::thread::spawn(move || {
        request.with_write(&repository, |operation| {
            operation.run_git(&repository, &["update-ref", "refs/heads/cancelled", "HEAD"])?;
            Ok(())
        })
    });
    cancelled.store(true, Ordering::Release);
    let error = waiter.join().unwrap().unwrap_err();
    let scoped = ErrorInput::source(error);
    assert!(
        scoped
            .as_error()
            .to_string()
            .contains("original queued request was cancelled")
    );
    let expired = GitSession {
        budget: Duration::from_millis(500),
        ..git.clone()
    };
    let error = expired
        .with_write(source.path(), |operation| {
            operation.run_git(source.path(), &["update-ref", "refs/heads/expired", "HEAD"])?;
            Ok(())
        })
        .unwrap_err();
    assert!(matches!(
        error.root_failure(),
        GitMaterialError::TimedOut(_)
    ));
    let timed_out = ErrorInput::source(error);
    let diagnostic = timed_out
        .find_source::<sdable_core::error::ScopedError>()
        .unwrap();
    assert_eq!(diagnostic.context["gitWriteWait"]["reason"], "deadline");
    assert_eq!(diagnostic.context["gitWriteWait"]["queuePosition"], 1);
    assert_eq!(diagnostic.context["gitWriteWait"]["deadlineMs"], 0);
    drop(held);
    git.with_write(source.path(), |operation| {
        operation.run_git(
            source.path(),
            &["update-ref", "refs/heads/after-wait", "HEAD"],
        )?;
        Ok(())
    })
    .unwrap();
    let refs = git.observe(source.path()).unwrap().refs;
    assert!(
        !refs
            .iter()
            .any(|reference| reference.contains("cancelled") || reference.contains("expired"))
    );
    assert!(
        refs.iter()
            .any(|reference| reference.contains("after-wait"))
    );
}

#[test]
fn temporary_workspace_write_has_one_owner_and_last_reference_releases_only_its_scope() {
    let source = committed_repo();
    let worktree = allocate_at_head(source.path(), "runtime-write");
    let other = allocate_at_head(source.path(), "unrelated-workspace");
    let git = test_session();
    let resources = git.workspace_resources(&worktree.path).unwrap().unwrap();
    let owner = ReceiptOwner {
        project_id: "runtime-project".to_owned().into(),
        command_id: "runtime-request".into(),
    };
    let usage = git
        .git
        .borrow_workspace_write(&resources.common_dir, &resources.workspace, owner.clone())
        .unwrap();
    assert!(
        git.git
            .borrow_workspace_write(&resources.common_dir, &resources.workspace, owner.clone())
            .is_err()
    );
    assert!(
        git.ensure_workspace_writer_admission(&worktree.path)
            .is_err()
    );
    assert!(git.ensure_workspace_writer_admission(&other.path).is_ok());
    assert!(git.observe(&worktree.path).is_ok());
    let tail = usage.clone();
    let session = git
        .attach_workspace_write(usage)
        .with_receipt_owner(ReceiptOwner {
            project_id: "irrelevant".to_owned().into(),
            command_id: "cannot-replace-guard-owner".into(),
        });
    session
        .with_write(&worktree.path, |operation| {
            operation.run_git(
                &worktree.path,
                &["update-ref", "refs/heads/runtime-write-proof", "HEAD"],
            )?;
            Ok(())
        })
        .unwrap();
    drop(session);
    assert!(
        git.ensure_workspace_writer_admission(&worktree.path)
            .is_err()
    );
    drop(tail);
    assert!(
        git.ensure_workspace_writer_admission(&worktree.path)
            .is_ok()
    );
}

#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "Finite FIFO workers are joined after releasing the test's permit."
)]
fn fifo_waiters_report_real_holder_and_release_in_arrival_order() {
    let repositories = Arc::new(Repositories::default());
    let common = PathBuf::from("/fixture/common");
    let owner = ReceiptOwner {
        project_id: "project-holder".to_owned().into(),
        command_id: "ready-holder".into(),
    };
    let context = WriteContext {
        project_id: Some(owner.project_id.clone()),
        change_id: Some("change-holder".to_owned().into()),
        operation: Some("synchronize".into()),
        step: None,
    };
    let held = repositories
        .acquire(
            common.clone(),
            Some(&owner),
            &context,
            Instant::now() + Duration::from_secs(5),
            &|| Ok(()),
        )
        .unwrap();
    let (notice_tx, notice_rx) = mpsc::channel();
    *repositories.shared.observer.lock().unwrap() = Some(Arc::new(move |notice| {
        notice_tx.send(notice).unwrap();
    }));
    let (done_tx, done_rx) = mpsc::channel();
    let mut workers = Vec::new();
    for ordinal in 0..3 {
        let queue = repositories.clone();
        let identity = common.clone();
        let done = done_tx.clone();
        workers.push(std::thread::spawn(move || {
            let _permit = queue
                .acquire(
                    identity,
                    None,
                    &WriteContext::default(),
                    Instant::now() + Duration::from_secs(5),
                    &|| Ok(()),
                )
                .unwrap();
            done.send(ordinal).unwrap();
        }));
        let notice = notice_rx.recv_timeout(Duration::from_secs(2)).unwrap();
        assert_eq!(notice["gitWriteWait"]["queuePosition"], ordinal + 1);
        assert_eq!(notice["gitWriteWait"]["changeId"], "change-holder");
        assert_eq!(notice["gitWriteWait"]["operation"], "synchronize");
        assert_eq!(notice["gitWriteWait"]["owner"]["commandId"], "ready-holder");
    }
    drop(held);
    for ordinal in 0..3 {
        assert_eq!(
            done_rx.recv_timeout(Duration::from_secs(2)).unwrap(),
            ordinal
        );
    }
    for worker in workers {
        worker.join().unwrap();
    }
}

#[test]
fn receipt_is_not_queued_or_cleared_and_its_recovery_identity_is_preserved() {
    let repositories = Repositories::default();
    let common = PathBuf::from("/fixture/receipt");
    let owner = ReceiptOwner {
        project_id: "original-project".to_owned().into(),
        command_id: "workspace-recovery:receipt-original".into(),
    };
    repositories
        .reserve(common.clone(), owner.clone(), None)
        .unwrap();
    repositories
        .describe_receipt(
            &common,
            &owner,
            WriteContext {
                project_id: Some(owner.project_id.clone()),
                change_id: Some("original-change".to_owned().into()),
                operation: Some("workspaceRecovery".into()),
                step: Some("receipt-original".into()),
            },
        )
        .unwrap();
    let error = repositories
        .acquire(
            common.clone(),
            None,
            &WriteContext::default(),
            Instant::now() + Duration::from_secs(5),
            &|| Ok(()),
        )
        .err()
        .unwrap();
    let source = ErrorInput::source(error);
    let scoped = source
        .find_source::<sdable_core::error::ScopedError>()
        .unwrap();
    assert_eq!(scoped.context["gitWriteWait"]["kind"], "receipt");
    assert_eq!(
        scoped.context["gitWriteWait"]["changeId"],
        "original-change"
    );
    assert_eq!(
        scoped.context["gitWriteWait"]["reason"],
        "receiptRecoveryRequired"
    );
    let expired = repositories
        .acquire(
            common.clone(),
            None,
            &WriteContext::default(),
            Instant::now() - Duration::from_secs(1),
            &|| Ok(()),
        )
        .err()
        .unwrap();
    assert!(matches!(
        expired.root_failure(),
        GitMaterialError::ReadFailed(_)
    ));
    let expired_source = ErrorInput::source(expired);
    let expired_scope = expired_source
        .find_source::<sdable_core::error::ScopedError>()
        .unwrap();
    assert_eq!(
        expired_scope.context["gitWriteWait"]["reason"],
        "receiptRecoveryRequired"
    );
    assert!(expired_scope.context["gitWriteWait"]["heldForMs"].is_null());
    let reported_deadline = expired_scope.context["gitWriteWait"]["deadlineAtUnixMs"]
        .as_u64()
        .unwrap();
    assert!(u128::from(reported_deadline) + 900 < unix_millis().unwrap());
    assert_eq!(
        repositories.shared.state.lock().unwrap().repositories[&common]
            .reservations
            .len(),
        1
    );
    let permit = repositories
        .acquire(
            common.clone(),
            Some(&owner),
            &WriteContext::default(),
            Instant::now() + Duration::from_secs(5),
            &|| Ok(()),
        )
        .unwrap();
    drop(permit);
    repositories.release(&common, &owner).unwrap();
    assert!(
        repositories
            .shared
            .state
            .lock()
            .unwrap()
            .repositories
            .is_empty()
    );
}

#[test]
fn workspace_scope_reuses_its_permit_and_releases_after_error_and_unwind() {
    let source = committed_repo();
    let worktree = allocate_at_head(source.path(), "closure-scope");
    let git = test_session();
    let owner = ReceiptOwner {
        project_id: "closure-project".to_owned().into(),
        command_id: "closure-request".into(),
    };
    let result: Result<(), ErrorInput> =
        git.with_workspace_write(&worktree.path, owner.clone(), |operation| {
            operation
                .run_git(
                    &worktree.path,
                    &["update-ref", "refs/heads/scoped-write", "HEAD"],
                )
                .map_err(ErrorInput::source)?;
            Err(ErrorInput::message("owned closure failure"))
        });
    assert!(result.is_err());
    assert!(
        git.ensure_workspace_writer_admission(&worktree.path)
            .is_ok()
    );
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let _: Result<(), ErrorInput> =
            git.with_workspace_write(&worktree.path, owner, |_| panic!("owned closure panic"));
    }));
    assert!(result.is_err());
    assert!(
        git.ensure_workspace_writer_admission(&worktree.path)
            .is_ok()
    );
    git.with_write(source.path(), |_| Ok(())).unwrap();
}

#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "This finite transient-lease waiter is cancelled and joined before the original lease is dropped."
)]
fn transient_reservation_waits_and_cancelled_waiter_keeps_the_original_owner() {
    let git = Git::new(crate::control_plane::process::command_executor());
    let source = committed_repo();
    let native = git.session();
    let common = native.git_common_directory(source.path()).unwrap();
    let workspace = source.path().canonicalize().unwrap();
    let owner = ReceiptOwner {
        project_id: "lease-project".to_owned().into(),
        command_id: "lease-command".into(),
    };
    let lease = git
        .borrow_workspace_write(&common, &workspace, owner.clone())
        .unwrap();
    let (notice_tx, notice_rx) = mpsc::channel();
    git.observe_write_waits(Arc::new(move |notice| {
        let _ = notice_tx.send(notice);
    }))
    .unwrap();
    let cancel = Arc::new(AtomicBool::new(false));
    let check_cancel = cancel.clone();
    let waiting = native.with_request_check(Arc::new(move || {
        if check_cancel.load(Ordering::Acquire) {
            Err(
                sdable_core::error::ErrorScope::named("gitOperationCancelled")
                    .message("cancel this queued writer")
                    .into(),
            )
        } else {
            Ok(())
        }
    }));
    let ran = Arc::new(AtomicBool::new(false));
    let observed_ran = ran.clone();
    let worker = std::thread::spawn(move || {
        waiting.with_write(&workspace, |_| {
            observed_ran.store(true, Ordering::Release);
            Ok(())
        })
    });
    let notice = notice_rx.recv_timeout(Duration::from_secs(3)).unwrap();
    assert_eq!(notice["gitWriteWait"]["kind"], "lease");
    assert_eq!(
        notice["gitWriteWait"]["owner"]["commandId"],
        "lease-command"
    );
    cancel.store(true, Ordering::Release);
    let error = ErrorInput::source(worker.join().unwrap().unwrap_err());
    let scoped = error
        .find_source::<sdable_core::error::ScopedError>()
        .unwrap();
    assert_eq!(scoped.context["gitWriteWait"]["reason"], "cancelled");
    assert!(!ran.load(Ordering::Acquire));
    assert!(
        native
            .ensure_workspace_writer_admission(source.path())
            .is_err()
    );
    drop(lease);
    native.with_write(source.path(), |_| Ok(())).unwrap();
}
