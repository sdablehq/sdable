#![cfg(test)]
use super::*;
use crate::commands::project_semantics_registry::project_registration::tests::IntakeFixture;

#[test]
fn removal_admitted_during_preparation_waits_for_original_identity() {
    let fixture = IntakeFixture::new();
    let project = fixture.register(true).unwrap();
    let receipt = fixture
        .removals
        .lock()
        .unwrap()
        .begin(&project, "removal:pending")
        .unwrap();
    let owner = StartupPreparation::default();
    let registry = Mutex::new(crate::ExecutionRegistry::default());
    let mut snapshot = PreparationSnapshot::new("project:test".into(), Some(project.id.clone()), 0);
    snapshot.lifecycle("Preparing");
    let opening = snapshot.request_id.clone();
    let lifecycle = snapshot.project_lifecycle.clone().unwrap();
    owner
        .projects
        .lock()
        .unwrap()
        .insert(project.id.clone(), snapshot);
    assert!(
        owner
            .admit_removal(&registry, &project, &receipt, true)
            .unwrap()
    );
    assert!(registry.lock().unwrap().blocks_project_starts(&project.id));
    assert_eq!(lifecycle.phase(), "Quiescing");
    assert!(
        !owner
            .handoff_pending_removal(&project.id, &receipt.request_id)
            .unwrap()
    );
    assert!(
        !owner
            .retain_project_activation(
                &project.id,
                &opening,
                &lifecycle,
                project_data::PostActivationRecoveryOutcome::Complete,
            )
            .unwrap()
    );
    owner
        .close_preparation_settled(&project.id, &opening, &lifecycle)
        .unwrap();
    assert!(
        owner
            .handoff_pending_removal(&project.id, &receipt.request_id)
            .unwrap()
    );
    let next = owner.project(&project.id).unwrap().unwrap();
    assert_eq!(next.request_id, receipt.request_id);
    assert_eq!(next.lifecycle_phase, "Quiescing");
    assert!(Arc::ptr_eq(
        next.project_lifecycle.as_ref().unwrap(),
        &lifecycle
    ));
}

#[test]
fn removal_tail_retry_reuses_the_original_close_record_and_can_reacquire_the_lease() {
    let fixture = IntakeFixture::new();
    let project = fixture.register(true).unwrap();
    let receipt = fixture
        .removals
        .lock()
        .unwrap()
        .begin(&project, "original-removal")
        .unwrap();
    let owner = StartupPreparation::default();
    let registry = Mutex::new(crate::ExecutionRegistry::default());
    let mut snapshot = PreparationSnapshot::new("project:test".into(), Some(project.id.clone()), 0);
    snapshot.request_id = receipt.request_id.clone();
    snapshot.phase = "Remove".into();
    snapshot.status = "preparing";
    snapshot.lifecycle("Active");
    let lifecycle = snapshot.project_lifecycle.clone().unwrap();
    let data = project_data::test_active_owner(&project, lifecycle);
    owner
        .projects
        .lock()
        .unwrap()
        .insert(project.id.clone(), snapshot);
    registry.lock().unwrap().mark_removing(&project.id);
    let (ticket, _) = owner
        .admit_project_close(&registry, &project.id, &receipt.request_id, true, None)
        .unwrap();
    assert!(owner.project_close_closing(&registry, &ticket).unwrap());
    assert!(owner.retain_close_owner(&ticket, Some(data)).unwrap());
    assert!(owner.project_close_handoff(&ticket).unwrap());
    let (_, tail) = owner
        .take_removal_close(&registry, &project.id, &receipt.request_id)
        .unwrap();
    drop(tail);
    assert!(
        owner
            .admit_removal(&registry, &project, &receipt, true)
            .unwrap()
    );
    let (_, retried) = owner
        .take_removal_close(&registry, &project.id, &receipt.request_id)
        .unwrap();
    assert!(retried.is_none());
    let path = sdable_core::project_storage::project_lease_path(&project).unwrap();
    let reacquired = sdable_core::managed_storage::WriterLease::try_acquire(&path).unwrap();
    drop(reacquired);
    owner
        .release_removal_lease(&project.id, &receipt.request_id)
        .unwrap();
    assert!(sdable_core::managed_storage::WriterLease::try_acquire(&path).is_ok());
}

#[test]
fn removal_snapshot_deduplicates_observation_retries_original_and_invalidates_removed_cache() {
    let fixture = IntakeFixture::new();
    let project = fixture.register(true).unwrap();
    let receipt = fixture
        .removals
        .lock()
        .unwrap()
        .begin(&project, "original-removal")
        .unwrap();
    let owner = StartupPreparation::default();
    let registry = Mutex::new(crate::ExecutionRegistry::default());
    assert!(
        owner
            .admit_removal(&registry, &project, &receipt, false)
            .unwrap()
    );
    assert!(
        !owner
            .admit_removal(&registry, &project, &receipt, false)
            .unwrap()
    );
    let before = owner.project(&project.id).unwrap().unwrap();
    assert_eq!(before.phase, "Remove");
    let submission_owner = StartupPreparation::default();
    submission_owner
        .admit_removal(&registry, &project, &receipt, false)
        .unwrap();
    let rejected = submission_owner
        .finish_removal(
            &project.id,
            &receipt.request_id,
            Some(PROJECT_SCOPE.message("submission rejected")),
        )
        .unwrap()
        .unwrap();
    assert_eq!(rejected.status, "blocked");
    assert_eq!(rejected.phase, "Remove");
    let primary = PROJECT_SCOPE.source(std::io::Error::other("original recovery failure"));
    let diagnostic = serde_json::to_value(CommandError::Failure(primary.clone())).unwrap();
    let failed = owner
        .finish_removal(&project.id, &receipt.request_id, Some(primary))
        .unwrap()
        .unwrap();
    assert_eq!(failed.status, "blocked");
    assert_eq!(failed.phase, "Remove");
    assert_eq!(
        serde_json::to_value(failed.error.clone()).unwrap(),
        diagnostic
    );
    assert!(
        !owner
            .admit_removal(&registry, &project, &receipt, false)
            .unwrap()
    );
    assert_eq!(
        owner.project(&project.id).unwrap().unwrap().revision,
        failed.revision
    );
    assert!(
        owner
            .admit_removal(&registry, &project, &receipt, true)
            .unwrap()
    );
    let retry = owner.project(&project.id).unwrap().unwrap();
    assert_eq!(retry.request_id, receipt.request_id);
    assert!(Arc::ptr_eq(
        before.project_lifecycle.as_ref().unwrap(),
        retry.project_lifecycle.as_ref().unwrap()
    ));
    assert!(retry.revision > failed.revision);
    assert!(retry.error.is_none());
    assert_eq!(retry.phase, "Remove");
    assert!(
        !removal::completed_and_unregistered(
            &fixture.registry,
            &fixture.removals,
            &project.id,
            &receipt.request_id
        )
        .unwrap()
    );
    fixture
        .removals
        .lock()
        .unwrap()
        .confirm_quiesced(&project.id, &receipt.request_id)
        .unwrap();
    fixture
        .removals
        .lock()
        .unwrap()
        .remove_data(&project.id, &receipt.request_id)
        .unwrap();
    let mut registry = fixture.registry.lock().unwrap();
    let mut next = registry.clone();
    next.unregister(&project.id).unwrap();
    registry.commit(next).unwrap();
    drop(registry);
    fixture
        .removals
        .lock()
        .unwrap()
        .complete(&project.id, &receipt.request_id)
        .unwrap();
    assert!(
        removal::completed_and_unregistered(
            &fixture.registry,
            &fixture.removals,
            &project.id,
            &receipt.request_id
        )
        .unwrap()
    );
    let removed = owner
        .finish_removal(&project.id, &receipt.request_id, None)
        .unwrap()
        .unwrap();
    assert_eq!(removed.status, "removed");
    assert_eq!(removed.phase, "Removed");
    assert_eq!(removed.request_id, receipt.request_id);
    assert_eq!(removed.project_source_path, before.project_source_path);
    assert_eq!(
        removed.project_management_path,
        before.project_management_path
    );
    assert!(removed.revision > retry.revision);
    assert!(removed.error.is_none());
    assert!(!reuse_prepared_project(&removed, &project, false));
    assert!(!reuse_prepared_project(&removed, &project, true));
    assert!(completed_removal_snapshot(&fixture.removals, &project.id, &retry).unwrap());
    assert!(completed_removal_snapshot(&fixture.removals, &project.id, &removed).unwrap());
    let registered_again = fixture.register(true).unwrap();
    let mut fresh = PreparationSnapshot::new(
        format!("project:{}", project.id.as_str()),
        Some(project.id.clone()),
        removed.revision + 1,
    );
    fresh.project_source_path = removed.project_source_path.clone();
    fresh.project_management_path = removed.project_management_path.clone();
    owner
        .projects
        .lock()
        .unwrap()
        .insert(project.id.clone(), fresh.clone());
    assert!(
        owner
            .finish_removal(&project.id, &receipt.request_id, None)
            .unwrap()
            .is_none()
    );
    let current = owner.project(&project.id).unwrap().unwrap();
    assert_eq!(current.request_id, fresh.request_id);
    assert_eq!(current.revision, fresh.revision);
    assert!(!completed_removal_snapshot(&fixture.removals, &project.id, &current).unwrap());
    assert!(reuse_prepared_project(&current, &registered_again, false));
}

#[test]
fn removal_worker_failure_settles_original_snapshot_and_releases_active() {
    use crate::control_plane::task_supervisor::TaskSupervisor;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let fixture = IntakeFixture::new();
    let project = fixture.register(true).unwrap();
    let receipt = fixture
        .removals
        .lock()
        .unwrap()
        .begin(&project, "original-removal")
        .unwrap();
    for panics in [false, true] {
        let owner = Arc::new(StartupPreparation::default());
        let registry = Mutex::new(crate::ExecutionRegistry::default());
        owner
            .admit_removal(&registry, &project, &receipt, false)
            .unwrap();
        owner.active.fetch_add(1, Ordering::AcqRel);
        let settled = Arc::clone(&owner);
        let request_id = receipt.request_id.clone();
        let id = project.id.clone();
        let primary = PROJECT_SCOPE.message("original recovery worker failure");
        let error_id = primary.error_id().unwrap().to_owned();
        let supervisor = TaskSupervisor::new(runtime.handle().clone(), || {}, |_| {});
        supervisor
            .submit(
                "removalWorkerFailureTest",
                TaskLifetime::Work,
                async move {
                    if panics {
                        panic!("removal worker unwind");
                    }
                    TaskOutcome::from_scoped_result(Err::<(), _>(primary))
                },
                move |outcome| async move {
                    let _active = ActivePreparation(&settled.active);
                    let _ = settled.finish_removal(
                        &id,
                        &request_id,
                        outcome.and_then(std::convert::identity).err(),
                    )?;
                    Ok(())
                },
            )
            .unwrap();
        runtime
            .block_on(supervisor.finish_work(std::time::Duration::from_secs(3)))
            .unwrap();
        let snapshot = owner.project(&project.id).unwrap().unwrap();
        assert_eq!(snapshot.status, "blocked");
        assert_eq!(snapshot.phase, "Remove");
        assert_eq!(snapshot.request_id, receipt.request_id);
        assert!(!owner.is_preparing());
        if !panics {
            assert_eq!(
                snapshot.error.unwrap().failure().error_id(),
                Some(error_id.as_str())
            );
        }
        assert!(
            !owner
                .admit_removal(&registry, &project, &receipt, false)
                .unwrap()
        );
        assert!(
            owner
                .admit_removal(&registry, &project, &receipt, true)
                .unwrap()
        );
    }
}
