#![cfg(test)]
use super::*;

fn store() -> (RuntimeStore, ProjectId, ChangeId) {
    let project = ProjectId::from("project".to_string());
    let change = ChangeId::from("change".to_string());
    let mut store = RuntimeStore::default();
    store.services_by_project.insert(
        project.clone(),
        [super::super::tests::backend(), super::super::tests::web()]
            .into_iter()
            .map(|service| (service.id.clone(), service))
            .collect(),
    );
    for service in store.services(&project) {
        store.put_setup_qualification(ProjectSetupQualification {
            project_id: project.clone(),
            service_id: service.id.clone(),
            target_ref: "main".into(),
            service_digest: service.qualification_digest().unwrap(),
            setup_basis: "setup".into(),
            node_runtime_basis: "node".into(),
            test_run_id: "passed".into(),
            passed_at_ms: 1,
        });
    }
    (store, project, change)
}

#[test]
fn preview_targets_follow_configuration_until_attempt_is_frozen() {
    let (mut store, project, change) = store();
    let attempt = AttemptId::from("preview-attempt".to_string());
    assert!(
        !store
            .has_preview_start_targets(&project, &change, &attempt)
            .unwrap()
    );
    let web = ServiceId::parse("web").unwrap();
    store
        .set_default_service_ids(&project, vec![web.clone()])
        .unwrap();
    assert!(store.bindings_for_attempt(&attempt).is_empty());
    assert!(
        store
            .has_preview_start_targets(&project, &change, &attempt)
            .unwrap()
    );
    store
        .set_selection(ChangeRuntimeSelection {
            project_id: project.clone(),
            change_id: change.clone(),
            inherit_project_defaults: false,
            selected_service_ids: vec![],
            revision: 0,
            updated_at_ms: 1,
        })
        .unwrap();
    assert!(
        !store
            .has_preview_start_targets(&project, &change, &attempt)
            .unwrap()
    );
    let basis = store
        .create_runtime_basis(&project, &change, attempt.clone(), Some("node".into()), 1)
        .unwrap();
    assert!(basis.effective_services.is_empty());
    store
        .set_selection(ChangeRuntimeSelection {
            project_id: project.clone(),
            change_id: change.clone(),
            inherit_project_defaults: false,
            selected_service_ids: vec![web],
            revision: 1,
            updated_at_ms: 2,
        })
        .unwrap();
    assert!(
        !store
            .has_preview_start_targets(&project, &change, &attempt)
            .unwrap()
    );
    let next_attempt = AttemptId::from("next-preview-attempt".to_string());
    assert!(
        store
            .has_preview_start_targets(&project, &change, &next_attempt)
            .unwrap()
    );
    assert!(
        store
            .has_preview_start_targets(&ProjectId::from("foreign".to_string()), &change, &attempt)
            .is_err()
    );
}

#[test]
fn default_selection_requires_ready_dependency_closure_and_recovers() {
    let (mut store, project, change) = store();
    let web = ServiceId::parse("web").unwrap();
    store
        .set_default_service_ids(&project, vec![web.clone()])
        .unwrap();
    assert_eq!(
        store
            .effective_selection(&project, &change, Some("node"))
            .unwrap()
            .selected_service_ids,
        vec![web.clone()]
    );
    assert!(
        store
            .effective_selection(&project, &change, None)
            .unwrap()
            .selected_service_ids
            .is_empty()
    );
    assert!(
        store
            .effective_selection(&project, &change, Some("changed-node"))
            .unwrap()
            .selected_service_ids
            .is_empty()
    );
    let backend = ServiceId::parse("backend").unwrap();
    let qualification = store.setup_qualification(&project, &backend).unwrap();
    let mut invalid = qualification.clone();
    invalid.service_digest = "stale".into();
    store.put_setup_qualification(invalid);
    assert!(
        store
            .resolve_change_services(&project, &change, Some("node"))
            .unwrap()
            .is_empty()
    );
    assert_eq!(store.default_service_ids(&project), vec![web.clone()]);
    store.put_setup_qualification(qualification);
    assert_eq!(
        store
            .resolve_change_services(&project, &change, Some("node"))
            .unwrap()
            .len(),
        2
    );
    let qualification = store.setup_qualification(&project, &web).unwrap();
    let mut invalid = qualification.clone();
    invalid.node_runtime_basis = "old-node".into();
    store.put_setup_qualification(invalid);
    assert!(
        store
            .effective_selection(&project, &change, Some("node"))
            .unwrap()
            .selected_service_ids
            .is_empty()
    );
    store.put_setup_qualification(qualification);
    assert_eq!(
        store
            .effective_selection(&project, &change, Some("node"))
            .unwrap()
            .selected_service_ids,
        vec![web]
    );
}

#[test]
fn explicit_selection_is_not_rewritten_when_readiness_changes() {
    let (mut store, project, change) = store();
    let mut selection = store
        .effective_selection(&project, &change, Some("node"))
        .unwrap();
    selection.inherit_project_defaults = false;
    selection.selected_service_ids = vec![ServiceId::parse("backend").unwrap()];
    store.set_selection(selection.clone()).unwrap();
    assert_eq!(
        store
            .effective_selection(&project, &change, None)
            .unwrap()
            .selected_service_ids,
        selection.selected_service_ids
    );
    selection.selected_service_ids.clear();
    selection.revision += 1;
    store.set_selection(selection).unwrap();
    store
        .set_default_service_ids(&project, vec![ServiceId::parse("web").unwrap()])
        .unwrap();
    assert!(
        store
            .effective_selection(&project, &change, Some("node"))
            .unwrap()
            .selected_service_ids
            .is_empty()
    );
}

#[test]
fn defaults_expand_dependencies_and_explicit_empty_does_not_inherit() {
    let (mut store, project, change) = store();
    store
        .set_default_service_ids(&project, vec![ServiceId::parse("web").unwrap()])
        .unwrap();
    assert_eq!(
        store
            .resolve_change_services(&project, &change, Some("node"))
            .unwrap()
            .iter()
            .map(|service| service.id.as_str())
            .collect::<Vec<_>>(),
        ["backend", "web"]
    );
    let mut selection = store
        .effective_selection(&project, &change, Some("node"))
        .unwrap();
    selection.inherit_project_defaults = false;
    selection.selected_service_ids.clear();
    selection.revision = 1;
    store.set_selection(selection.clone()).unwrap();
    assert!(
        store
            .resolve_change_services(&project, &change, Some("node"))
            .unwrap()
            .is_empty()
    );
    selection.inherit_project_defaults = true;
    selection.revision = 2;
    store.set_selection(selection).unwrap();
    assert_eq!(
        store
            .resolve_change_services(&project, &change, Some("node"))
            .unwrap()
            .len(),
        2
    );
}

#[test]
fn attempt_snapshot_survives_default_changes_and_store_roundtrip() {
    let (mut store, project, change) = store();
    let web = ServiceId::parse("web").unwrap();
    store
        .set_default_service_ids(&project, vec![web.clone()])
        .unwrap();
    let attempt = AttemptId::from("attempt".to_string());
    let basis = store
        .create_runtime_basis(&project, &change, attempt.clone(), Some("node".into()), 1)
        .unwrap();
    store.set_default_service_ids(&project, vec![]).unwrap();
    let restored: RuntimeStore =
        serde_json::from_str(&serde_json::to_string(&store).unwrap()).unwrap();
    let mut store = restored;
    assert_eq!(
        basis.digest,
        store
            .create_runtime_basis(&project, &change, attempt.clone(), Some("node".into()), 2)
            .unwrap()
            .digest
    );
    assert!(
        store
            .create_runtime_basis(&project, &change, attempt, Some("different-node".into()), 3)
            .is_err()
    );
    assert!(
        store
            .create_runtime_basis(
                &project,
                &change,
                AttemptId::from("next".to_string()),
                Some("node".into()),
                3
            )
            .unwrap()
            .effective_services
            .is_empty()
    );
}

#[test]
fn invalid_defaults_and_cross_project_selection_are_rejected_atomically() {
    let (mut store, project, change) = store();
    let web = ServiceId::parse("web").unwrap();
    store
        .set_default_service_ids(&project, vec![web.clone()])
        .unwrap();
    assert!(
        store
            .set_default_service_ids(&project, vec![web.clone(), web.clone()])
            .is_err()
    );
    assert!(
        store
            .set_default_service_ids(&project, vec![ServiceId::parse("missing").unwrap()])
            .is_err()
    );
    assert_eq!(store.default_service_ids(&project), vec![web.clone()]);
    assert!(store.remove_service(&project, &web).is_err());
    let mut selection = store
        .effective_selection(&project, &change, Some("node"))
        .unwrap();
    selection.inherit_project_defaults = false;
    store.set_selection(selection).unwrap();
    assert!(
        store
            .effective_selection(&ProjectId::from("other".to_string()), &change, Some("node"))
            .is_err()
    );
}
#[test]
fn project_defaults_require_configured_services() {
    let (mut store, project, _) = store();
    store
        .set_default_service_ids(&project, vec![ServiceId::parse("web").unwrap()])
        .unwrap();
    store.services_by_project.clear();
    assert!(store.validate_workspace_defaults().is_err());
}

#[test]
fn configured_change_graph_is_readonly_and_independent_of_default_qualification() {
    let (mut store, project, change) = store();
    let web = ServiceId::parse("web").unwrap();
    store
        .create_service(
            project.clone(),
            ProjectServiceConfiguration {
                name: "Unselected Service".into(),
                ..super::super::tests::backend().configuration
            },
        )
        .unwrap();
    store
        .set_default_service_ids(&project, vec![web.clone()])
        .unwrap();
    let original = serde_json::to_value(&store).unwrap();
    assert!(
        store
            .resolve_change_services(&project, &change, None)
            .unwrap()
            .is_empty()
    );
    let configured = store.configured_change_services(&project, &change).unwrap();
    assert_eq!(
        configured
            .iter()
            .map(|service| service.id.as_str())
            .collect::<Vec<_>>(),
        ["backend", "web"]
    );
    assert!(
        store
            .has_preview_start_targets(&project, &change, &AttemptId::from("unfrozen".to_string()))
            .unwrap()
    );
    assert_eq!(serde_json::to_value(&store).unwrap(), original);

    store
        .set_selection(ChangeRuntimeSelection {
            project_id: project.clone(),
            change_id: change.clone(),
            inherit_project_defaults: false,
            selected_service_ids: vec![],
            revision: 1,
            updated_at_ms: 1,
        })
        .unwrap();
    assert!(
        store
            .configured_change_services(&project, &change)
            .unwrap()
            .is_empty()
    );
    assert!(
        !store
            .has_preview_start_targets(&project, &change, &AttemptId::from("unfrozen".to_string()))
            .unwrap()
    );
    assert!(
        store
            .configured_change_services(&ProjectId::from("foreign".to_string()), &change)
            .is_err()
    );
}
