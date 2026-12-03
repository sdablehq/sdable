#![cfg(test)]
use super::*;
use crate::runtime::tests::{backend, web};

fn fixture() -> (RuntimeStore, AttemptRuntimeBasis) {
    let project = ProjectId::from("preview-project".to_string());
    let change = ChangeId::from("preview-change".to_string());
    let mut store = RuntimeStore::default();
    store
        .create_service(project.clone(), backend().configuration)
        .unwrap();
    store
        .create_service(project.clone(), web().configuration)
        .unwrap();
    store
        .set_selection(ChangeRuntimeSelection {
            project_id: project.clone(),
            change_id: change.clone(),
            inherit_project_defaults: false,
            selected_service_ids: vec![web().id],
            revision: 1,
            updated_at_ms: 1,
        })
        .unwrap();
    let basis = store
        .create_runtime_basis(
            &project,
            &change,
            AttemptId::from("preview-attempt".to_string()),
            Some("node".into()),
            2,
        )
        .unwrap();
    set_state(&mut store, &basis, ServiceRuntimeState::Ready);
    (store, basis)
}

fn set_state(store: &mut RuntimeStore, basis: &AttemptRuntimeBasis, state: ServiceRuntimeState) {
    for service in &basis.effective_services {
        let mut binding = AttemptServiceBinding::new(basis, service, PathBuf::from("/workspace"));
        binding.state = state;
        store.put_binding(binding);
    }
}

fn freeze(store: &mut RuntimeStore, basis: &AttemptRuntimeBasis) -> AttemptRuntimeBasis {
    store
        .create_runtime_basis(
            &basis.project_id,
            &basis.change_id,
            basis.attempt_id.clone(),
            Some("node".into()),
            3,
        )
        .unwrap()
}

#[test]
fn changed_dependency_warns_and_only_confirmed_stop_allows_new_configuration() {
    let (mut store, basis) = fixture();
    let mut configuration = backend().configuration;
    configuration.configuration = serde_json::json!({"start":"pnpm new-dev"});
    store
        .update_service(basis.project_id.clone(), backend().id, configuration)
        .unwrap();
    assert!(store.preview_configuration_changed(&basis.attempt_id, |bundle| Some(bundle.clone())));
    assert_eq!(freeze(&mut store, &basis), basis);
    assert_eq!(
        store
            .services_for_runtime_start(
                &basis.project_id,
                &basis.change_id,
                &basis.attempt_id,
                None,
            )
            .unwrap(),
        basis.effective_services
    );
    for state in [
        ServiceRuntimeState::Unknown,
        ServiceRuntimeState::Failed,
        ServiceRuntimeState::Stopping,
    ] {
        set_state(&mut store, &basis, state);
        assert_eq!(freeze(&mut store, &basis), basis);
    }
    set_state(&mut store, &basis, ServiceRuntimeState::Stopped);
    let mut pending = store.binding(&basis.attempt_id, &backend().id).unwrap();
    pending.state = ServiceRuntimeState::Failed;
    pending.failure_kind = Some(ServiceFailureKind::CleanupFailed);
    store.put_binding(pending);
    assert_eq!(freeze(&mut store, &basis), basis);
    set_state(&mut store, &basis, ServiceRuntimeState::Stopped);
    assert!(!store.preview_configuration_changed(&basis.attempt_id, |_| None));
    let mut store: RuntimeStore =
        serde_json::from_value(serde_json::to_value(store).unwrap()).unwrap();
    let planned = store
        .services_for_runtime_start(&basis.project_id, &basis.change_id, &basis.attempt_id, None)
        .unwrap();
    let next = freeze(&mut store, &basis);
    assert_eq!(planned, next.effective_services);
    assert_eq!(next.runtime_revision, basis.runtime_revision + 1);
    assert_ne!(next.digest, basis.digest);
    assert_eq!(next.attempt_id, basis.attempt_id);
    assert_eq!(next.selected_service_ids, basis.selected_service_ids);
    assert_eq!(
        next.effective_services[0].configuration.configuration["start"],
        "pnpm new-dev"
    );
    set_state(&mut store, &next, ServiceRuntimeState::Ready);
    assert!(!store.preview_configuration_changed(&next.attempt_id, |bundle| Some(bundle.clone())));
}

#[test]
fn display_metadata_is_not_drift_and_installed_bundle_is_the_execution_input() {
    let (mut store, basis) = fixture();
    let mut renamed = backend().configuration;
    renamed.name = "Renamed".into();
    store
        .update_service(basis.project_id.clone(), backend().id, renamed)
        .unwrap();
    assert!(!store.preview_configuration_changed(&basis.attempt_id, |bundle| Some(bundle.clone())));
    let upgraded = |bundle: &ServiceBundleReference| {
        let mut current = bundle.clone();
        current.version = "3.0.0".into();
        current.digest = "b".repeat(64);
        Some(current)
    };
    assert!(store.preview_configuration_changed(&basis.attempt_id, upgraded));
    set_state(&mut store, &basis, ServiceRuntimeState::Stopped);
    assert_eq!(freeze(&mut store, &basis), basis);
    let next = store
        .create_runtime_basis_with::<RuntimeStoreError>(
            &basis.project_id,
            &basis.change_id,
            basis.attempt_id.clone(),
            Some("node".into()),
            4,
            |mut services| {
                for service in &mut services {
                    service.bundle = upgraded(&service.bundle).unwrap();
                }
                Ok(services)
            },
        )
        .unwrap();
    set_state(&mut store, &next, ServiceRuntimeState::Ready);
    assert!(!store.preview_configuration_changed(&next.attempt_id, upgraded));
}

#[test]
fn missing_bindings_are_not_proof_of_cleanup_and_other_attempts_are_independent() {
    let (mut store, basis) = fixture();
    let mut configuration = backend().configuration;
    configuration.configuration = serde_json::json!({"start":"new"});
    store
        .update_service(basis.project_id.clone(), backend().id, configuration)
        .unwrap();
    store.remove_bindings_for_attempt(&basis.attempt_id);
    assert_eq!(freeze(&mut store, &basis), basis);
    let mut binding = AttemptServiceBinding::new(&basis, &web(), PathBuf::from("/workspace"));
    binding.state = ServiceRuntimeState::Stopped;
    store.put_binding(binding);
    assert_eq!(freeze(&mut store, &basis), basis);
    let other = store
        .create_runtime_basis(
            &basis.project_id,
            &basis.change_id,
            AttemptId::from("other-attempt".to_string()),
            Some("node".into()),
            3,
        )
        .unwrap();
    set_state(&mut store, &other, ServiceRuntimeState::Ready);
    set_state(&mut store, &basis, ServiceRuntimeState::Stopped);
    let next = freeze(&mut store, &basis);
    assert_ne!(next.digest, basis.digest);
    assert_eq!(store.runtime_basis(&other.attempt_id), Some(other.clone()));
    assert!(
        store
            .bindings_for_attempt(&other.attempt_id)
            .iter()
            .all(|binding| binding.state == ServiceRuntimeState::Ready)
    );
}

#[test]
fn unavailable_current_configuration_is_informational_until_next_start() {
    let (mut store, basis) = fixture();
    assert!(store.preview_configuration_changed(&basis.attempt_id, |_| None));
    let mut selection = store.selection(&basis.change_id).unwrap();
    selection.selected_service_ids.clear();
    store.set_selection(selection).unwrap();
    store.remove_service(&basis.project_id, &web().id).unwrap();
    assert!(store.preview_configuration_changed(&basis.attempt_id, |bundle| Some(bundle.clone())));
    assert_eq!(freeze(&mut store, &basis), basis);
    set_state(&mut store, &basis, ServiceRuntimeState::Stopped);
    assert!(
        store
            .create_runtime_basis(
                &basis.project_id,
                &basis.change_id,
                basis.attempt_id.clone(),
                Some("node".into()),
                4,
            )
            .is_err()
    );
    assert_eq!(store.runtime_basis(&basis.attempt_id), Some(basis));
}

#[test]
fn explicit_run_adopts_captured_graph_after_cleanup_while_preview_keeps_frozen_selection() {
    let (mut store, original) = fixture();
    let mut empty = store.selection(&original.change_id).unwrap();
    empty.selected_service_ids.clear();
    empty.revision += 1;
    store.set_selection(empty.clone()).unwrap();
    assert_eq!(freeze(&mut store, &original), original);
    assert!(
        store
            .adopt_runtime_basis(&empty, original.attempt_id.clone(), vec![], None, 4)
            .is_err()
    );
    assert_eq!(store.runtime_basis(&original.attempt_id).unwrap(), original);
    set_state(&mut store, &original, ServiceRuntimeState::Stopped);
    let empty_basis = store
        .adopt_runtime_basis(&empty, original.attempt_id.clone(), vec![], None, 5)
        .unwrap();
    assert!(empty_basis.effective_services.is_empty());
    assert!(empty_basis.node_runtime_basis.is_none());
    assert_eq!(empty_basis.runtime_revision, original.runtime_revision + 1);

    let mut next = empty.clone();
    next.selected_service_ids = vec![web().id];
    next.revision += 1;
    store.set_selection(next.clone()).unwrap();
    assert_eq!(freeze(&mut store, &empty_basis), empty_basis);
    let captured = store.resolve_selection(&next).unwrap();
    let mut later = next.clone();
    later.selected_service_ids = vec![backend().id];
    later.revision += 1;
    store.set_selection(later.clone()).unwrap();
    let resumed = store
        .adopt_runtime_basis(
            &next,
            original.attempt_id.clone(),
            captured.clone(),
            Some("node".into()),
            6,
        )
        .unwrap();
    assert_eq!(resumed.selected_service_ids, next.selected_service_ids);
    assert_eq!(resumed.effective_services, captured);
    assert_eq!(
        resumed.effective_services.len(),
        2,
        "captured dependency closure is retained"
    );
    assert_eq!(store.selection(&original.change_id).unwrap(), later);
    set_state(&mut store, &resumed, ServiceRuntimeState::Stopped);
    let backend_graph = store.resolve_selection(&later).unwrap();
    let replaced = store
        .adopt_runtime_basis(
            &later,
            original.attempt_id.clone(),
            backend_graph,
            Some("node".into()),
            7,
        )
        .unwrap();
    assert_eq!(replaced.effective_services.len(), 1);
    assert_eq!(replaced.selected_service_ids, later.selected_service_ids);
    assert_eq!(
        store
            .binding(&original.attempt_id, &web().id)
            .unwrap()
            .runtime_basis_digest,
        resumed.digest,
        "old binding history keeps its previous basis"
    );
    let reopened: RuntimeStore =
        serde_json::from_value(serde_json::to_value(&store).unwrap()).unwrap();
    assert_eq!(
        reopened.runtime_basis(&original.attempt_id).unwrap(),
        replaced
    );
}

#[test]
fn explicit_adoption_preserves_captured_selection_revision_when_graph_returns_to_a() {
    let (mut store, original) = fixture();
    let mut selection = store.selection(&original.change_id).unwrap();
    selection.selected_service_ids = vec![backend().id];
    selection.revision = 2;
    store.set_selection(selection.clone()).unwrap();
    selection.selected_service_ids = original.selected_service_ids.clone();
    selection.revision = 3;
    store.set_selection(selection.clone()).unwrap();
    set_state(&mut store, &original, ServiceRuntimeState::Stopped);
    let graph = store.resolve_selection(&selection).unwrap();
    let adopted = store
        .adopt_runtime_basis(
            &selection,
            original.attempt_id.clone(),
            graph.clone(),
            Some("node".into()),
            8,
        )
        .unwrap();
    assert_eq!(adopted.selection_revision, 3);
    assert_eq!(adopted.runtime_revision, original.runtime_revision + 1);
    assert_ne!(adopted.digest, original.digest);
    assert_eq!(
        store
            .adopt_runtime_basis(
                &selection,
                original.attempt_id.clone(),
                graph,
                Some("node".into()),
                9
            )
            .unwrap(),
        adopted,
        "same complete input reuses its basis"
    );
}
