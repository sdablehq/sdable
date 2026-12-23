#![cfg(test)]
use super::*;

#[test]
fn completed_close_ticket_cannot_observe_or_mutate_a_new_activation() {
    let owner = StartupPreparation::default();
    let registry = Mutex::new(ExecutionRegistry::default());
    let id = ProjectId::from("project".to_owned());
    let mut snapshot = PreparationSnapshot::new("project:test".into(), Some(id.clone()), 0);
    snapshot.lifecycle("Active");
    snapshot.status = "ready";
    let old_lifecycle = snapshot.project_lifecycle.clone().unwrap();
    owner.projects.lock().unwrap().insert(id.clone(), snapshot);
    let (ticket, _) = owner
        .admit_project_close(&registry, &id, "close:old", false, None)
        .unwrap();
    assert!(owner.project_close_closing(&registry, &ticket).unwrap());
    assert!(owner.retain_close_owner(&ticket, None).unwrap());
    assert!(owner.complete_project_close(&registry, &ticket).unwrap());
    let replacement = project::new_project_snapshot(&owner.projects.lock().unwrap(), &id);
    assert!(!Arc::ptr_eq(
        &old_lifecycle,
        replacement.project_lifecycle.as_ref().unwrap()
    ));
    owner
        .projects
        .lock()
        .unwrap()
        .insert(id.clone(), replacement);
    assert_eq!(
        owner
            .project_close_view_for_ticket(&registry, &ticket)
            .unwrap()
            .unwrap()
            .state,
        CloseState::Completed
    );
    assert!(
        !owner
            .project_close_failed(&ticket, PROJECT_SCOPE.message("late result"))
            .unwrap()
    );
    assert_ne!(
        owner.project(&id).unwrap().unwrap().lifecycle_phase,
        "Inactive"
    );
}

#[test]
fn close_waits_for_an_already_admitted_stop() {
    let owner = StartupPreparation::default();
    let registry = Mutex::new(ExecutionRegistry::default());
    let id = ProjectId::from("project".to_owned());
    let mut snapshot = PreparationSnapshot::new("project:test".into(), Some(id.clone()), 0);
    snapshot.lifecycle("Active");
    snapshot.status = "ready";
    owner.projects.lock().unwrap().insert(id.clone(), snapshot);
    registry.lock().unwrap().begin_stop(&id).unwrap();
    let (ticket, _) = owner
        .admit_project_close(&registry, &id, "close", false, None)
        .unwrap();
    assert!(
        owner
            .project_close_view(&registry, &id)
            .unwrap()
            .unwrap()
            .other_stop_pending
    );
    assert!(!owner.project_close_closing(&registry, &ticket).unwrap());
    registry.lock().unwrap().finish_stop(&id);
    assert!(owner.project_close_closing(&registry, &ticket).unwrap());
}

#[test]
fn concurrent_close_callers_join_one_activation_record() {
    let owner = Arc::new(StartupPreparation::default());
    let registry = Arc::new(Mutex::new(ExecutionRegistry::default()));
    let id = ProjectId::from("project".to_owned());
    let mut snapshot = PreparationSnapshot::new("project:test".into(), Some(id.clone()), 0);
    snapshot.lifecycle("Active");
    snapshot.status = "ready";
    owner.projects.lock().unwrap().insert(id.clone(), snapshot);
    let barrier = Arc::new(std::sync::Barrier::new(3));
    let joins: Vec<_> = ["close:a", "close:b"]
        .into_iter()
        .map(|request| {
            let (owner, registry, id, barrier) =
                (owner.clone(), registry.clone(), id.clone(), barrier.clone());
            std::thread::spawn(move || {
                barrier.wait();
                owner
                    .admit_project_close(&registry, &id, request, false, None)
                    .unwrap()
            })
        })
        .collect();
    barrier.wait();
    let results: Vec<_> = joins.into_iter().map(|join| join.join().unwrap()).collect();
    assert_eq!(results.iter().filter(|(_, created)| *created).count(), 1);
    assert_eq!(results[0].0.request_id(), results[1].0.request_id());
    assert!(Arc::ptr_eq(
        results[0].0.lifecycle(),
        results[1].0.lifecycle()
    ));
}

#[test]
fn application_close_cannot_steal_an_admitted_removal() {
    let owner = StartupPreparation::default();
    let registry = Mutex::new(ExecutionRegistry::default());
    let id = ProjectId::from("project".to_owned());
    let mut snapshot = PreparationSnapshot::new("project:test".into(), Some(id.clone()), 0);
    snapshot.lifecycle("Active");
    snapshot.status = "ready";
    snapshot.phase = "Remove".into();
    owner.projects.lock().unwrap().insert(id.clone(), snapshot);
    registry.lock().unwrap().mark_removing(&id);
    assert!(
        owner
            .admit_project_close(&registry, &id, "exit", false, None)
            .is_err()
    );
    let (ticket, created) = owner
        .admit_project_close(&registry, &id, "remove", true, None)
        .unwrap();
    assert!(created);
    assert!(ticket.is_removal());
    let (observer, created) = owner
        .admit_project_close(&registry, &id, "exit", false, None)
        .unwrap();
    assert!(!created);
    assert!(observer.is_removal());
    assert_eq!(observer.request_id(), "remove");
}

#[test]
fn removal_receives_the_original_writer_lease_and_a_failed_tail_can_reacquire_it() {
    let fixture = crate::commands::project_semantics_registry::project_registration::tests::IntakeFixture::new();
    let project = fixture.register(true).unwrap();
    let owner = StartupPreparation::default();
    let registry = Mutex::new(ExecutionRegistry::default());
    let mut snapshot = PreparationSnapshot::new("project:test".into(), Some(project.id.clone()), 0);
    snapshot.lifecycle("Active");
    snapshot.status = "ready";
    let lifecycle = snapshot.project_lifecycle.clone().unwrap();
    let data = project_data::test_active_owner(&project, lifecycle);
    owner
        .projects
        .lock()
        .unwrap()
        .insert(project.id.clone(), snapshot);
    let (ticket, _) = owner
        .admit_project_close(&registry, &project.id, "removal:one", true, None)
        .unwrap();
    assert!(owner.project_close_closing(&registry, &ticket).unwrap());
    assert!(owner.retain_close_owner(&ticket, Some(data)).unwrap());
    assert!(owner.project_close_handoff(&ticket).unwrap());
    assert_eq!(
        owner.project(&project.id).unwrap().unwrap().lifecycle_phase,
        "Closing"
    );
    let path = sdable_core::project_storage::project_lease_path(&project).unwrap();
    assert!(sdable_core::managed_storage::WriterLease::try_acquire(&path).is_err());
    let (_, tail) = owner
        .take_removal_close(&registry, &project.id, "removal:one")
        .unwrap();
    assert_eq!(
        owner.project(&project.id).unwrap().unwrap().lifecycle_phase,
        "Inactive"
    );
    assert!(sdable_core::managed_storage::WriterLease::try_acquire(&path).is_err());
    drop(tail);
    let retry = sdable_core::managed_storage::WriterLease::try_acquire(&path).unwrap();
    drop(retry);
    owner
        .release_removal_lease(&project.id, "removal:one")
        .unwrap();
    assert!(sdable_core::managed_storage::WriterLease::try_acquire(&path).is_ok());
}

#[test]
fn close_without_activation_data_has_no_lease_to_hand_off_and_retry_can_acquire_it() {
    let fixture = crate::commands::project_semantics_registry::project_registration::tests::IntakeFixture::new();
    let project = fixture.register(true).unwrap();
    let owner = StartupPreparation::default();
    let registry = Mutex::new(ExecutionRegistry::default());
    let mut snapshot = PreparationSnapshot::new("project:test".into(), Some(project.id.clone()), 0);
    snapshot.lifecycle("Quiescing");
    snapshot.status = "preparing";
    let opening_request = snapshot.request_id.clone();
    let lifecycle = snapshot.project_lifecycle.clone().unwrap();
    owner
        .projects
        .lock()
        .unwrap()
        .insert(project.id.clone(), snapshot);
    let (ticket, created) = owner
        .admit_project_close(&registry, &project.id, "removal:none", true, None)
        .unwrap();
    assert!(created);
    owner
        .close_preparation_settled(&project.id, &opening_request, &lifecycle)
        .unwrap();
    assert!(owner.project_close_closing(&registry, &ticket).unwrap());
    assert!(owner.mark_close_retirement_without_owner(&ticket).unwrap());
    assert!(owner.project_close_handoff(&ticket).unwrap());
    let (_, tail) = owner
        .take_removal_close(&registry, &project.id, "removal:none")
        .unwrap();
    assert!(tail.is_none());
    let path = sdable_core::project_storage::project_lease_path(&project).unwrap();
    assert!(sdable_core::managed_storage::WriterLease::try_acquire(&path).is_ok());
}

#[test]
fn one_close_fences_starts_and_preserves_failure_across_retry() {
    let owner = StartupPreparation::default();
    let registry = Mutex::new(ExecutionRegistry::default());
    let id = ProjectId::from("project".to_owned());
    let mut opening = PreparationSnapshot::new("project:test".into(), Some(id.clone()), 0);
    opening.lifecycle("Active");
    opening.status = "ready";
    owner.projects.lock().unwrap().insert(id.clone(), opening);
    registry.lock().unwrap().begin_start(&id).unwrap();
    let (first, created) = owner
        .admit_project_close(&registry, &id, "close:one", false, None)
        .unwrap();
    assert!(created);
    let (joined, created) = owner
        .admit_project_close(&registry, &id, "close:two", false, None)
        .unwrap();
    assert!(!created);
    assert_eq!(joined.request_id, "close:one");
    assert!(registry.lock().unwrap().begin_start(&id).is_err());
    assert!(!owner.project_close_closing(&registry, &first).unwrap());
    assert!(!owner.complete_project_close(&registry, &first).unwrap());
    registry.lock().unwrap().finish_start(&id);
    assert!(owner.project_close_closing(&registry, &first).unwrap());
    let error = PROJECT_SCOPE.message("remaining resource failed");
    let error_id = error.error_id().unwrap().to_owned();
    assert!(owner.project_close_failed(&first, error).unwrap());
    let projected = serde_json::to_value(owner.project(&id).unwrap().unwrap()).unwrap();
    assert_eq!(projected["projectClose"]["requestId"], "close:one");
    assert_eq!(projected["projectClose"]["state"], "failed");
    assert_eq!(projected["projectClose"]["failedPhase"], "closing");
    assert_eq!(projected["status"], "blocked");
    assert!(projected["projectClose"]["error"].is_object());
    let retry = owner.retry_project_close(&joined).unwrap().unwrap();
    assert_eq!(
        owner
            .project_close_view_for_ticket(&registry, &first)
            .unwrap()
            .unwrap()
            .state,
        CloseState::Failed
    );
    assert!(
        owner
            .project_close_view_for_ticket(&registry, &retry)
            .unwrap()
            .is_some()
    );
    assert!(!owner.project_close_closing(&registry, &first).unwrap());
    assert_eq!(
        owner
            .project_close_view(&registry, &id)
            .unwrap()
            .unwrap()
            .error
            .unwrap()
            .error_id(),
        Some(error_id.as_str())
    );
    assert_eq!(
        owner
            .project_close_view(&registry, &id)
            .unwrap()
            .unwrap()
            .state,
        CloseState::Closing
    );
    assert!(owner.retain_close_owner(&retry, None).unwrap());
    assert!(owner.complete_project_close(&registry, &retry).unwrap());
    assert_eq!(
        owner.project(&id).unwrap().unwrap().lifecycle_phase,
        "Inactive"
    );
    assert!(registry.lock().unwrap().begin_start(&id).is_ok());
}

#[test]
fn late_activation_cannot_publish_after_close_admission() {
    let owner = StartupPreparation::default();
    let registry = Mutex::new(ExecutionRegistry::default());
    let id = ProjectId::from("project".to_owned());
    let mut opening = PreparationSnapshot::new("project:test".into(), Some(id.clone()), 0);
    opening.lifecycle("Activating");
    let request = opening.request_id.clone();
    let lifecycle = opening.project_lifecycle.clone().unwrap();
    owner.projects.lock().unwrap().insert(id.clone(), opening);
    let (ticket, _) = owner
        .admit_project_close(&registry, &id, "close", false, None)
        .unwrap();
    assert!(!owner.project_close_closing(&registry, &ticket).unwrap());
    owner
        .close_preparation_settled(&id, &request, &lifecycle)
        .unwrap();
    assert!(owner.project_close_closing(&registry, &ticket).unwrap());
    assert!(
        !owner
            .retain_project_activation(
                &id,
                &request,
                &lifecycle,
                project_data::PostActivationRecoveryOutcome::Complete,
            )
            .unwrap()
    );
    let mut projects = owner.projects.lock().unwrap();
    let snapshot = projects.get_mut(&id).unwrap();
    snapshot.lifecycle("Activating");
    snapshot.finish(None);
    assert_eq!(snapshot.lifecycle_phase, "Closing");
    assert_eq!(lifecycle.phase(), "Closing");
}

#[test]
fn activation_scoped_close_accepts_only_the_current_active_instance() {
    let owner = StartupPreparation::default();
    let registry = Mutex::new(ExecutionRegistry::default());
    let id = ProjectId::from("project".to_owned());
    let mut snapshot = PreparationSnapshot::new("project:test".into(), Some(id.clone()), 0);
    snapshot.lifecycle("Active");
    snapshot.status = "ready";
    let activation = snapshot.request_id.clone();
    owner.projects.lock().unwrap().insert(id.clone(), snapshot);

    assert!(
        owner
            .admit_project_close(&registry, &id, "close:stale", false, Some("activation:old"))
            .is_err()
    );
    assert!(
        owner
            .project(&id)
            .unwrap()
            .unwrap()
            .project_close
            .is_none()
    );
    let (first, created) = owner
        .admit_project_close(&registry, &id, "close:one", false, Some(&activation))
        .unwrap();
    assert!(created);
    assert_eq!(first.request_id(), "close:one");
    let current = owner.project(&id).unwrap().unwrap();
    assert_eq!(current.lifecycle_phase, "Quiescing");
    assert_eq!(current.status, "ready");
    assert_eq!(current.project_close.as_ref().unwrap().state, CloseState::Quiescing);

    let (joined, created) = owner
        .admit_project_close(&registry, &id, "close:two", false, Some(&activation))
        .unwrap();
    assert!(!created);
    assert_eq!(joined.request_id(), "close:one");
    assert!(Arc::ptr_eq(
        joined.lifecycle(),
        &owner
            .project(&id)
            .unwrap()
            .unwrap()
            .project_close
            .unwrap()
            .lifecycle
    ));
}

#[test]
fn old_activation_receipt_cannot_close_or_retry_a_new_instance() {
    let owner = StartupPreparation::default();
    let registry = Mutex::new(ExecutionRegistry::default());
    let id = ProjectId::from("project".to_owned());
    let mut snapshot = PreparationSnapshot::new("project:test".into(), Some(id.clone()), 0);
    snapshot.lifecycle("Active");
    snapshot.status = "ready";
    let old_activation = snapshot.request_id.clone();
    owner.projects.lock().unwrap().insert(id.clone(), snapshot);
    let (ticket, _) = owner
        .admit_project_close(&registry, &id, "close:old", false, Some(&old_activation))
        .unwrap();
    assert!(owner.project_close_closing(&registry, &ticket).unwrap());
    assert!(owner.retain_close_owner(&ticket, None).unwrap());
    assert!(owner.complete_project_close(&registry, &ticket).unwrap());
    assert_eq!(
        owner.project(&id).unwrap().unwrap().status,
        "closed"
    );

    let mut replacement = project::new_project_snapshot(&owner.projects.lock().unwrap(), &id);
    replacement.request_id = "activation:new".into();
    replacement.lifecycle("Active");
    replacement.status = "ready";
    owner
        .projects
        .lock()
        .unwrap()
        .insert(id.clone(), replacement);
    for request in ["close:old", "close:new"] {
        assert!(
            owner
                .admit_project_close(
                    &registry,
                    &id,
                    request,
                    false,
                    Some(&old_activation)
                )
                .is_err()
        );
    }
    let current = owner.project(&id).unwrap().unwrap();
    assert_eq!(current.request_id, "activation:new");
    assert_eq!(current.lifecycle_phase, "Active");
    assert_eq!(current.status, "ready");
    assert!(current.project_close.is_none());
}

#[test]
fn activation_scoped_close_rejects_removal_ownership() {
    let owner = StartupPreparation::default();
    let registry = Mutex::new(ExecutionRegistry::default());
    let id = ProjectId::from("project".to_owned());
    let mut snapshot = PreparationSnapshot::new("project:test".into(), Some(id.clone()), 0);
    snapshot.lifecycle("Active");
    snapshot.status = "ready";
    let activation = snapshot.request_id.clone();
    snapshot.pending_removal = Some(("removal:one".into(), true));
    owner.projects.lock().unwrap().insert(id.clone(), snapshot);
    assert!(
        owner
            .admit_project_close(&registry, &id, "close:one", false, Some(&activation))
            .is_err()
    );
    let current = owner.project(&id).unwrap().unwrap();
    assert_eq!(current.lifecycle_phase, "Active");
    assert!(current.project_close.is_none());
}
