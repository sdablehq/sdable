#![cfg(test)]

use super::*;
use sdable_core::authority::ChangeId;

fn execution_key(project: &str, change: &str) -> ExecutionKey {
    (project.to_owned(), change.to_owned())
}

fn state(project: &str, change: &str, execution_id: &str) -> AcceptExecution {
    AcceptExecution {
        execution_id: execution_id.to_owned(),
        stop_failure: None,
        project_id: ProjectId::from(project.to_owned()),
        change_id: ChangeId::from(change.to_owned()),
        command_id: "command".into(),
        step: None,
        stopping: false,
    }
}

#[test]
fn registers_and_returns_owned_values() {
    let owner = AcceptanceExecutionOwner::<u8>::default();
    let key = execution_key("project:a", "change:a");
    owner
        .register(
            key.clone(),
            Arc::new(1),
            state("project:a", "change:a", "exec:1"),
        )
        .unwrap();

    let first = owner.get(&key).unwrap().unwrap();
    assert_eq!(first.execution_id, "exec:1");

    owner
        .update(
            &key,
            AcceptExecutionUpdate::Step(Some(AcceptStep::CleanupWorktree)),
        )
        .unwrap();
    assert_eq!(first.step, None);
    assert_eq!(
        owner.get(&key).unwrap().unwrap().step,
        Some(AcceptStep::CleanupWorktree)
    );
}

#[test]
fn rejects_duplicate_and_missing_updates() {
    let owner = AcceptanceExecutionOwner::<u8>::default();
    let key = execution_key("project:a", "change:a");
    owner
        .register(
            key.clone(),
            Arc::new(1),
            state("project:a", "change:a", "exec:1"),
        )
        .unwrap();
    assert!(
        owner
            .register(
                key.clone(),
                Arc::new(2),
                state("project:a", "change:a", "exec:2")
            )
            .is_err()
    );

    assert!(
        owner
            .update(
                &execution_key("project:a", "change:missing"),
                AcceptExecutionUpdate::Stopping,
            )
            .unwrap()
            .is_none()
    );
}

#[test]
fn snapshots_are_project_scoped_and_immutable() {
    let owner = AcceptanceExecutionOwner::<u8>::default();
    let a = execution_key("project:a", "change:a");
    let b = execution_key("project:b", "change:b");
    owner
        .register(
            a.clone(),
            Arc::new(1),
            state("project:a", "change:a", "exec:a"),
        )
        .unwrap();
    owner
        .register(
            b.clone(),
            Arc::new(2),
            state("project:b", "change:b", "exec:b"),
        )
        .unwrap();

    let snapshot = owner
        .snapshot(&ProjectId::from("project:a".to_owned()))
        .unwrap();
    assert_eq!(snapshot.len(), 1);
    owner.update(&a, AcceptExecutionUpdate::Stopping).unwrap();
    assert!(!snapshot[0].stopping);
    assert_eq!(owner.get(&a).unwrap().unwrap().stopping, true);
}

#[test]
fn remove_if_requires_the_same_execution() {
    let owner = AcceptanceExecutionOwner::<u8>::default();
    let key = execution_key("project:a", "change:a");
    let execution = Arc::new(1);
    owner
        .register(
            key.clone(),
            execution.clone(),
            state("project:a", "change:a", "exec:1"),
        )
        .unwrap();

    assert!(owner.remove_if(&key, &Arc::new(2)).unwrap().is_none());
    assert!(owner.get(&key).unwrap().is_some());

    assert!(owner.remove_if(&key, &execution).unwrap().is_some());
    assert!(owner.get(&key).unwrap().is_none());
}

#[test]
fn update_after_remove_is_missing() {
    let owner = AcceptanceExecutionOwner::<u8>::default();
    let key = execution_key("project:a", "change:a");
    let execution = Arc::new(1);
    owner
        .register(
            key.clone(),
            execution.clone(),
            state("project:a", "change:a", "exec:1"),
        )
        .unwrap();

    assert!(owner.remove_if(&key, &execution).unwrap().is_some());
    assert!(
        owner
            .update(&key, AcceptExecutionUpdate::Stopping)
            .unwrap()
            .is_none()
    );
    assert!(owner.get(&key).unwrap().is_none());
}

#[test]
fn poisoned_owner_returns_error_instead_of_hanging() {
    let owner = AcceptanceExecutionOwner::<u8>::default();
    let key = execution_key("project:a", "change:a");
    let poisoned = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let _guard = owner.inner.lock().unwrap();
        panic!("poison acceptance execution owner");
    }));
    assert!(poisoned.is_err());
    assert!(owner.get(&key).is_err());
    assert!(owner.update(&key, AcceptExecutionUpdate::Stopping).is_err());
}
