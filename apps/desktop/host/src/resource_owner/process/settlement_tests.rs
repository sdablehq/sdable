#![cfg(test)]
use super::*;
use std::sync::{Arc, Barrier};

fn scope(root: &Path) -> ResourceScope {
    let workspace = root.join("workspace");
    fs::create_dir_all(&workspace).unwrap();
    let run_directory = root
        .join("runtime/attempts")
        .join(native_filesystem::run_component("attempt::service"));
    ResourceScope {
        record_path: run_directory.join("resource-owner.json"),
        run_directory,
        workspace,
        project_id: "project".into(),
        attempt_id: "attempt".into(),
        service_id: "service".into(),
        runtime_revision: 1,
        orchestration_directory: None,
        run_generation: Some("run".into()),
    }
}

#[test]
fn parallel_queries_read_committed_state_while_resource_writer_is_held() {
    let root = tempfile::tempdir().unwrap();
    let scope = scope(root.path());
    prepare(scope.clone()).unwrap();
    stop(&scope.ticket(), CloseMode::Explicit).unwrap();
    let before = fs::read(&scope.record_path).unwrap();
    let writer = open(&scope.ticket()).unwrap();
    let barrier = Arc::new(Barrier::new(3));
    std::thread::scope(|threads| {
        let readers: Vec<_> = (0..2)
            .map(|_| {
                let barrier = barrier.clone();
                let directory = &scope.run_directory;
                threads.spawn(move || {
                    barrier.wait();
                    observe_run_settled(directory)
                })
            })
            .collect();
        barrier.wait();
        for reader in readers {
            assert!(reader.join().unwrap().unwrap());
        }
    });
    assert_eq!(fs::read(&scope.record_path).unwrap(), before);
    assert!(open(&scope.ticket()).is_err());
    drop(writer);
    assert!(open(&scope.ticket()).is_ok());
}

fn helper(scope: &ResourceScope, phase: ResourcePhase) -> ManagedJson<ResourceRecord> {
    let process = ProcessIdentity {
        supervisor_pid: 424242,
        supervisor_started_at: "fixture-birth".into(),
    };
    let mut helper_scope = scope.clone();
    helper_scope.record_path = protocol::helper_path(scope, &process);
    fs::create_dir_all(helper_scope.record_path.parent().unwrap()).unwrap();
    ManagedJson::create_typed(
        &helper_scope.record_path,
        helper_scope.identity().unwrap(),
        ResourceRecord {
            generation: helper_scope.generation(),
            scope: helper_scope.clone(),
            process: (phase == ResourcePhase::Spawned).then_some(process),
            phase,
        },
        valid,
    )
    .unwrap()
}

#[test]
fn main_and_helpers_retain_occupancy_until_all_are_stopped() {
    let root = tempfile::tempdir().unwrap();
    let scope = scope(root.path());
    prepare(scope.clone()).unwrap();
    assert!(!observe_run_settled(&scope.run_directory).unwrap());
    stop(&scope.ticket(), CloseMode::Explicit).unwrap();
    let owner = helper(&scope, ResourcePhase::Spawned);
    let before = fs::read(&owner.verified_snapshot().unwrap().value.scope.record_path).unwrap();
    assert!(!observe_run_settled(&scope.run_directory).unwrap());
    let current = owner.verified_snapshot().unwrap();
    assert_eq!(fs::read(&current.value.scope.record_path).unwrap(), before);
    owner
        .update(&current.revision, |record| {
            record.phase = ResourcePhase::Stopped;
            record.process = None;
            Ok(())
        })
        .unwrap();
    assert!(observe_run_settled(&scope.run_directory).unwrap());
    drop(owner);
    let mut next = scope.clone();
    next.run_generation = Some("next".into());
    prepare(next.clone()).unwrap();
    stop(&next.ticket(), CloseMode::Explicit).unwrap();
    assert!(observe_run_settled(&scope.run_directory).unwrap());
}

#[test]
fn committed_revision_generation_and_helper_set_changes_cannot_release_occupancy() {
    let root = tempfile::tempdir().unwrap();
    let scope = scope(root.path());
    prepare(scope.clone()).unwrap();
    stop(&scope.ticket(), CloseMode::Explicit).unwrap();
    let before = read_run(&scope.run_directory).unwrap();
    let owner = open(&scope.ticket()).unwrap();
    let current = owner.verified_snapshot().unwrap();
    owner.update(&current.revision, |_| Ok(())).unwrap();
    assert!(!snapshots_settled(
        &before,
        &read_run(&scope.run_directory).unwrap()
    ));
    drop(owner);
    let before = read_run(&scope.run_directory).unwrap();
    let mut next = scope.clone();
    next.run_generation = Some("next".into());
    prepare(next.clone()).unwrap();
    stop(&next.ticket(), CloseMode::Explicit).unwrap();
    assert!(!snapshots_settled(
        &before,
        &read_run(&scope.run_directory).unwrap()
    ));
    let before = read_run(&scope.run_directory).unwrap();
    let helper = helper(&next, ResourcePhase::Stopped);
    assert!(!snapshots_settled(
        &before,
        &read_run(&scope.run_directory).unwrap()
    ));
    let before = read_run(&scope.run_directory).unwrap();
    let current = helper.verified_snapshot().unwrap();
    helper.update(&current.revision, |_| Ok(())).unwrap();
    assert!(!snapshots_settled(
        &before,
        &read_run(&scope.run_directory).unwrap()
    ));
    assert!(observe_run_settled(&scope.run_directory).unwrap());
}

#[test]
fn corrupt_missing_and_foreign_scope_records_remain_structured_failures() {
    let root = tempfile::tempdir().unwrap();
    let scope = scope(root.path());
    prepare(scope.clone()).unwrap();
    stop(&scope.ticket(), CloseMode::Explicit).unwrap();
    let main = fs::read(&scope.record_path).unwrap();
    fs::write(&scope.record_path, b"corrupt").unwrap();
    let error = observe_run_settled(&scope.run_directory).unwrap_err();
    assert_eq!(
        error
            .find_source::<sdable_core::error::ScopedError>()
            .unwrap()
            .code
            .get(),
        50518
    );
    fs::remove_file(&scope.record_path).unwrap();
    assert!(observe_run_settled(&scope.run_directory).is_err());
    fs::write(&scope.record_path, &main).unwrap();
    let owner = helper(&scope, ResourcePhase::Stopped);
    let current = owner.verified_snapshot().unwrap();
    owner
        .update(&current.revision, |record| {
            record.scope.project_id = "foreign".into();
            Ok(())
        })
        .unwrap();
    assert!(observe_run_settled(&scope.run_directory).is_err());
    drop(owner);
    fs::write(&current.value.scope.record_path, b"corrupt").unwrap();
    assert!(observe_run_settled(&scope.run_directory).is_err());
    fs::remove_file(&current.value.scope.record_path).unwrap();
    let owner = open(&scope.ticket()).unwrap();
    let current = owner.verified_snapshot().unwrap();
    owner
        .update(&current.revision, |record| {
            record.scope.record_path = protocol::helper_path(
                &record.scope,
                &ProcessIdentity {
                    supervisor_pid: 424243,
                    supervisor_started_at: "foreign".into(),
                },
            );
            Ok(())
        })
        .unwrap();
    assert!(observe_run_settled(&scope.run_directory).is_err());
}
