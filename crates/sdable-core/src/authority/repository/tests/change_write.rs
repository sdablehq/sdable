#![cfg(test)]
use super::*;
use crate::{
    authority::cleanup::{
        CleanupConflictAttempt, CleanupKind, CleanupStep, OrdinaryMutationOperation,
    },
    authority_storage::require_writable_change,
    project_storage::{ProjectStorageError, service::wait_for_queued_writes},
    work_round::WorkflowControl,
};

#[test]
fn change_guard_requires_a_transaction_and_sees_uncommitted_cancellation() {
    let (_dir, mut owner, draft) = repo();
    let id = &draft.id;
    let error = require_writable_change(&owner.db, &p(), id.as_str()).unwrap_err();
    assert!(matches!(
        error.find_source::<ProjectStorageError>(),
        Some(ProjectStorageError::Invalid(_))
    ));

    let control = WorkflowControl::playing(id.clone(), 1);
    let tx = owner.begin_change_write(&p(), id).unwrap();
    tx.execute(
        "UPDATE changes SET stage='Cancelled' WHERE id=?1",
        [id.as_str()],
    )
    .unwrap();
    let error = crate::work_storage::save_workflow_control(&tx, &p(), &control).unwrap_err();
    assert_eq!(
        error.find_source::<AuthorityError>(),
        Some(&AuthorityError::FrozenChange(id.clone()))
    );
    assert_eq!(
        crate::work_storage::workflow_control(&tx, id).unwrap(),
        None
    );
    drop(tx);

    owner.save_workflow_control(&p(), &control).unwrap();
    assert_eq!(
        owner.read_workflow_control(&p(), id).unwrap(),
        Some(control)
    );
}

#[test]
fn queued_authority_and_work_writes_observe_cleanup_then_cancellation() {
    let (dir, mut owner, draft) = repo();
    let path = dir.path().join("authority.sqlite3");
    let mut authority = AuthorityRepository::open_project(&path, &p()).unwrap();
    let mut work = AuthorityRepository::open_project(&path, &p()).unwrap();
    let id = &draft.id;
    let control = WorkflowControl::playing(id.clone(), 1);
    let mut commit_with_queued_writers = |tx: AuthorityTransaction<'_>| {
        let errors = std::thread::scope(|scope| {
            let first = scope.spawn(|| authority.begin_change_write(&p(), id).unwrap_err());
            let second = scope.spawn(|| work.save_workflow_control(&p(), &control).unwrap_err());
            wait_for_queued_writes(&path, 2);
            tx.commit().unwrap();
            [first.join().unwrap(), second.join().unwrap()]
        });
        assert_eq!(work.read_workflow_control(&p(), id).unwrap(), None);
        errors
    };

    let mut cleanup = owner.begin_change(&p(), id, &[], &[]).unwrap();
    let progress = cleanup
        .begin_cleanup(&p(), id, draft.revision, CleanupKind::Delete)
        .unwrap();
    for error in commit_with_queued_writers(cleanup) {
        assert!(matches!(
            error.find_source::<AuthorityError>(),
            Some(AuthorityError::CleanupConflict {
                request,
                attempt: CleanupConflictAttempt::OrdinaryMutation(OrdinaryMutationOperation::Update),
                ..
            }) if *request == progress.identity()
        ));
    }

    let mut cancel = owner.begin_change(&p(), id, &[], &[]).unwrap();
    for step in CleanupStep::ORDER {
        cancel
            .acknowledge_cleanup_step(&progress.key(), step)
            .unwrap();
    }
    cancel.finish_cleanup(&progress.key()).unwrap();
    for error in commit_with_queued_writers(cancel) {
        assert_eq!(
            error.find_source::<AuthorityError>(),
            Some(&AuthorityError::FrozenChange(id.clone()))
        );
    }
}
