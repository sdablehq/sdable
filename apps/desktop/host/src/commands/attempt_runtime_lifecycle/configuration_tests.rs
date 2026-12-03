#![cfg(test)]
use super::create_empty_runtime_basis;
use crate::commands::preview_runtime::binding_retains_only_history;
use crate::control_plane::preview::PreviewController;
use sdable_core::{
    ProjectId,
    authority::{AttemptId, ChangeId},
    runtime::*,
};
use std::path::Path;

#[test]
fn restart_preserves_captures_of_removed_dependencies_and_removed_presentation() {
    let project = ProjectId::from("preview".to_string());
    let change = ChangeId::from("change".to_string());
    let attempt = AttemptId::from("attempt".to_string());
    let mut store = RuntimeStore::default();
    let dependency = store
        .create_service(
            project.clone(),
            crate::preview_provider::tests::service().configuration,
        )
        .unwrap();
    let mut configured = dependency.configuration.clone();
    configured
        .depends_on_service_ids
        .push(dependency.id.clone());
    let target = store.create_service(project.clone(), configured).unwrap();
    store
        .set_selection(ChangeRuntimeSelection {
            project_id: project.clone(),
            change_id: change.clone(),
            inherit_project_defaults: false,
            selected_service_ids: vec![target.id.clone()],
            revision: 1,
            updated_at_ms: 1,
        })
        .unwrap();
    let before = store
        .create_runtime_basis(&project, &change, attempt.clone(), Some("node".into()), 2)
        .unwrap();
    let bindings = store
        .begin_runtime_services(&before, Path::new("/workspace"))
        .unwrap();
    for mut binding in bindings {
        binding.state = ServiceRuntimeState::Stopped;
        binding.preview.as_mut().unwrap().state = AttemptPreviewStatus::Stopped;
        store.register_capture(crate::preview_capture_files::test_capture(&binding, serde_json::from_value(serde_json::json!({
            "id":binding.service_id.to_string(),"route":"/","filePath":"/capture.png","createdAtMs":1,
            "verificationBasis":before.digest
        })).unwrap())).unwrap();
        store.put_binding(binding);
    }
    let mut configured = target.configuration.clone();
    configured.presentation = None;
    let disconnected = store
        .disconnect_service_dependency(&project, &target.id, dependency.id.clone(), target.revision)
        .unwrap();
    store
        .update_service_configuration(
            project.clone(),
            target.id.clone(),
            configured,
            disconnected.revision,
        )
        .unwrap();
    let after = store
        .create_runtime_basis(&project, &change, attempt.clone(), Some("node".into()), 3)
        .unwrap();
    let started = store
        .begin_runtime_services(&after, Path::new("/workspace"))
        .unwrap();
    assert_eq!(started.len(), 1);
    assert_eq!(started[0].service_id, target.id);
    assert!(
        started[0].preview.is_none(),
        "worker must not revive a historical surface"
    );
    let stored = store.binding(&attempt, &target.id).unwrap();
    assert!(
        stored.preview.is_none(),
        "historical captures must not recreate a Preview surface"
    );
    let captures = store.captures_for_attempt(&project, &attempt);
    assert_eq!(captures.len(), 2);
    assert!(
        captures
            .iter()
            .all(|record| record.capture.verification_basis.as_deref()
                == Some(before.digest.as_str()))
    );
    let removed = store.binding(&attempt, &dependency.id).unwrap();
    assert!(binding_retains_only_history(&store, &removed));
    assert!(!binding_retains_only_history(&store, &started[0]));
    let mut unconfirmed = removed.clone();
    unconfirmed.state = ServiceRuntimeState::Unknown;
    assert!(!binding_retains_only_history(&store, &unconfirmed));
    let restored: RuntimeStore =
        serde_json::from_value(serde_json::to_value(store).unwrap()).unwrap();
    assert_eq!(restored.binding(&attempt, &dependency.id), Some(removed));
}

#[test]
fn empty_basis_sqlite_failure_retries_with_same_owner_and_survives_restart() {
    let project = ProjectId::from("empty-basis".to_string());
    let change = ChangeId::from("change".to_string());
    let attempt = AttemptId::from("attempt".to_string());
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("project.sqlite3");
    sdable_core::project_storage::ProjectDatabase::create(&path, &project).unwrap();
    let runtime = PreviewController::new();
    runtime.register(&project, path.clone()).unwrap();
    runtime
        .update_store(&project, |store| {
            store.set_selection(ChangeRuntimeSelection {
                project_id: project.clone(),
                change_id: change.clone(),
                inherit_project_defaults: false,
                selected_service_ids: Vec::new(),
                revision: 1,
                updated_at_ms: 1,
            })?;
            Ok(())
        })
        .unwrap();
    let fault = rusqlite::Connection::open(&path).unwrap();
    fault.execute_batch("CREATE TRIGGER fail_empty_basis BEFORE UPDATE ON configuration_values BEGIN SELECT RAISE(ABORT, 'injected runtime basis failure'); END;").unwrap();
    let before = runtime.snapshot(&project).unwrap();
    let failure =
        create_empty_runtime_basis(&runtime, &project, &change, &attempt, before).unwrap_err();
    assert!(failure.find_source::<rusqlite::Error>().is_some());
    assert!(
        runtime
            .snapshot(&project)
            .unwrap()
            .runtime_basis(&attempt)
            .is_none()
    );
    fault
        .execute_batch("DROP TRIGGER fail_empty_basis;")
        .unwrap();

    let basis = create_empty_runtime_basis(
        &runtime,
        &project,
        &change,
        &attempt,
        runtime.snapshot(&project).unwrap(),
    )
    .unwrap();
    assert_eq!(basis.node_runtime_basis, None);
    assert!(basis.selected_service_ids.is_empty());
    assert!(basis.effective_services.is_empty());
    assert!(
        runtime
            .snapshot(&project)
            .unwrap()
            .bindings_for_attempt(&attempt)
            .is_empty()
    );

    runtime
        .update_store(&project, |store| {
            let service = store.create_service(
                project.clone(),
                crate::preview_provider::tests::service().configuration,
            )?;
            store.set_default_service_ids(&project, vec![service.id.clone()])?;
            store.set_selection(ChangeRuntimeSelection {
                project_id: project.clone(),
                change_id: change.clone(),
                inherit_project_defaults: false,
                selected_service_ids: vec![service.id],
                revision: 2,
                updated_at_ms: 2,
            })?;
            Ok(())
        })
        .unwrap();
    runtime.remove(&project).unwrap();
    let reopened = PreviewController::new();
    reopened.register(&project, path).unwrap();
    let stored = reopened.snapshot(&project).unwrap();
    assert_eq!(stored.runtime_basis(&attempt), Some(basis.clone()));
    assert!(
        stored
            .services_for_runtime_start(&project, &change, &attempt, None)
            .unwrap()
            .is_empty()
    );
    let resumed =
        create_empty_runtime_basis(&reopened, &project, &change, &attempt, stored).unwrap();
    assert_eq!(resumed, basis);
    assert!(
        reopened
            .snapshot(&project)
            .unwrap()
            .bindings_for_attempt(&attempt)
            .is_empty()
    );
}
