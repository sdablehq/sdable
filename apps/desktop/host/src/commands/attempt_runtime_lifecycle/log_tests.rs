#![cfg(test)]
use super::*;

#[test]
fn retained_binding_admission_does_not_require_current_configuration() {
    let root = tempfile::tempdir().unwrap();
    let binding = crate::preview_provider::tests::binding(root.path(), "retained");
    let mut store = sdable_core::runtime::RuntimeStore::default();
    store.put_binding(binding.clone());
    assert!(store.runtime_basis(&binding.attempt_id).is_none());
    assert!(
        log_binding(
            &store,
            &binding.project_id,
            &binding.attempt_id,
            &binding.service_id
        )
        .is_ok()
    );
    assert!(
        log_binding(
            &store,
            &ProjectId::from("other".to_string()),
            &binding.attempt_id,
            &binding.service_id
        )
        .is_err()
    );
    store.remove_bindings_for_attempt(&binding.attempt_id);
    assert!(
        log_binding(
            &store,
            &binding.project_id,
            &binding.attempt_id,
            &binding.service_id
        )
        .is_err()
    );
}

#[test]
fn persisted_selection_replacement_keeps_only_admitted_log_sources_readable() {
    use sdable_core::runtime::*;
    let root = tempfile::tempdir().unwrap();
    let seed = crate::preview_provider::tests::binding(root.path(), "persistent-logs");
    let project = seed.project_id.clone();
    let attempt = seed.attempt_id.clone();
    let path = root.path().join("project.sqlite3");
    sdable_core::project_storage::ProjectDatabase::create(&path, &project).unwrap();
    let runtime = control_plane::preview::PreviewController::new();
    runtime.register(&project, path.clone()).unwrap();
    let original = runtime
        .update_store(&project, |store| {
            let service = store.create_service(
                project.clone(),
                crate::preview_provider::tests::service().configuration,
            )?;
            let selection = ChangeRuntimeSelection {
                project_id: project.clone(),
                change_id: seed.change_id.clone(),
                inherit_project_defaults: false,
                selected_service_ids: vec![service.id.clone()],
                revision: 1,
                updated_at_ms: 1,
            };
            store.set_selection(selection.clone())?;
            let basis = store.adopt_runtime_basis(
                &selection,
                attempt.clone(),
                vec![service],
                Some("node".into()),
                1,
            )?;
            let mut binding = store
                .begin_runtime_services(&basis, &seed.worktree_path)?
                .remove(0);
            binding.state = ServiceRuntimeState::Stopped;
            store.put_binding(binding.clone());
            Ok(binding)
        })
        .unwrap();
    let providers = crate::preview_provider::PreviewProviderRegistry::new(
        root.path().join("missing-bundles"),
        crate::application_configuration::test_preview_configuration(),
    )
    .with_runtime_root(root.path().join("runtime"));
    let stream = root
        .path()
        .join("runtime/attempts")
        .join(format!(
            "{}::{}",
            attempt.as_str(),
            original.service_id.as_str()
        ))
        .join("runtime.log");
    std::fs::create_dir_all(stream.parent().unwrap()).unwrap();
    std::fs::write(&stream, "retained output").unwrap();
    for revision in 2..=3 {
        runtime
            .update_store(&project, |store| {
                let services = if revision == 2 {
                    Vec::new()
                } else {
                    let mut configuration = crate::preview_provider::tests::service().configuration;
                    configuration.name = "Replacement".into();
                    vec![store.create_service(project.clone(), configuration)?]
                };
                let selection = ChangeRuntimeSelection {
                    project_id: project.clone(),
                    change_id: seed.change_id.clone(),
                    inherit_project_defaults: false,
                    selected_service_ids: services.iter().map(|s| s.id.clone()).collect(),
                    revision,
                    updated_at_ms: revision,
                };
                store.set_selection(selection.clone())?;
                store.adopt_runtime_basis(
                    &selection,
                    attempt.clone(),
                    services,
                    Some("node".into()),
                    revision,
                )?;
                Ok(())
            })
            .unwrap();
        let snapshot = runtime.snapshot(&project).unwrap();
        assert!(!snapshot.binding_is_current(&original));
        assert!(
            preview_runtime::project_preview_binding(&snapshot, original.clone())
                .preview
                .is_none()
        );
        assert_eq!(
            snapshot.binding(&attempt, &original.service_id).unwrap(),
            original
        );
        let admitted = log_binding(&snapshot, &project, &attempt, &original.service_id).unwrap();
        assert_eq!(
            providers.logs(&admitted, &Default::default())[0].content,
            "retained output"
        );
    }
    runtime.remove(&project).unwrap();
    let reopened = control_plane::preview::PreviewController::new();
    reopened.register(&project, path).unwrap();
    let snapshot = reopened.snapshot(&project).unwrap();
    assert!(
        preview_runtime::project_preview_bindings(
            &snapshot,
            snapshot.bindings_for_project(&project)
        )
        .iter()
        .all(|binding| binding.preview.is_none())
    );
    assert_eq!(
        snapshot.binding(&attempt, &original.service_id).unwrap(),
        original
    );
    let admitted = log_binding(&snapshot, &project, &attempt, &original.service_id).unwrap();
    assert_eq!(
        providers.logs(&admitted, &Default::default())[0].content,
        "retained output"
    );
    reopened
        .update_store(&project, |store| {
            store.remove_bindings_for_attempt(&attempt);
            Ok(())
        })
        .unwrap();
    assert!(
        log_binding(
            &reopened.snapshot(&project).unwrap(),
            &project,
            &attempt,
            &original.service_id
        )
        .is_err()
    );
}
