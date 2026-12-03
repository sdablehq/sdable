#![cfg(test)]
use super::*;

fn start(store: &mut RuntimeStore, suffix: &str) -> (AttemptRuntimeBasis, AttemptServiceBinding) {
    let service = super::super::tests::backend();
    let selection = ChangeRuntimeSelection {
        project_id: ProjectId::from("project".to_string()),
        change_id: ChangeId::from(format!("change:{suffix}")),
        inherit_project_defaults: false,
        selected_service_ids: vec![service.id.clone()],
        revision: 1,
        updated_at_ms: 1,
    };
    let basis = store
        .adopt_runtime_basis(
            &selection,
            AttemptId::from(suffix.to_string()),
            vec![service],
            Some("node".into()),
            1,
        )
        .unwrap();
    let mut binding = store
        .begin_runtime_services(&basis, Path::new("/workspace"))
        .unwrap()
        .remove(0);
    binding.orchestration_directory = Some(PathBuf::from(format!("/runs/{suffix}/1")));
    binding.state = ServiceRuntimeState::Ready;
    store
        .publish_runtime_services(&basis, &[binding.clone()])
        .unwrap();
    (basis, binding)
}

#[test]
fn interleaved_attempts_commit_only_their_own_runtime_facts() {
    let mut store = RuntimeStore::default();
    let (first_basis, first) = start(&mut store, "first");
    let (second_basis, second) = start(&mut store, "second");
    store
        .set_workspace_command(first.project_id.clone(), "prepare latest".into())
        .unwrap();
    let mut observed_second = second.clone();
    observed_second.endpoint = Some("http://second".into());
    assert!(store.apply_runtime_observation(&second, &observed_second));
    let mut observed_first = first.clone();
    observed_first.endpoint = Some("http://first".into());
    assert!(store.apply_runtime_observation(&first, &observed_first));
    assert_eq!(
        store.binding(&second.attempt_id, &second.service_id),
        Some(observed_second)
    );
    assert_eq!(store.runtime_basis(&first.attempt_id), Some(first_basis));
    assert_eq!(store.runtime_basis(&second.attempt_id), Some(second_basis));
    assert_eq!(store.workspace_command(&first.project_id), "prepare latest");
}

#[test]
fn late_observation_cannot_undo_stop_or_recreate_deleted_binding() {
    let mut store = RuntimeStore::default();
    let (_, original) = start(&mut store, "stop");
    for state in [
        ServiceRuntimeState::Stopping,
        ServiceRuntimeState::Stopped,
        ServiceRuntimeState::Failed,
    ] {
        let mut settled = original.clone();
        settled.state = state;
        settled.phase = Some(ServiceRuntimePhase::Stop);
        if state == ServiceRuntimeState::Failed {
            settled.failure_kind = Some(ServiceFailureKind::CleanupFailed);
        }
        store
            .settle_runtime_binding(&original, settled.clone())
            .unwrap();
        assert!(!store.apply_runtime_observation(&original, &original));
        let mut refreshed = settled.clone();
        refreshed.state = ServiceRuntimeState::Ready;
        assert!(!store.apply_runtime_observation(&settled, &refreshed));
        assert_eq!(
            store.binding(&original.attempt_id, &original.service_id),
            Some(settled)
        );
    }
    store.remove_bindings_for_attempt(&original.attempt_id);
    assert!(!store.apply_runtime_observation(&original, &original));
    assert!(
        store
            .binding(&original.attempt_id, &original.service_id)
            .is_none()
    );
}

#[test]
fn same_basis_restart_discards_old_instance_and_accepts_current_observation() {
    let mut store = RuntimeStore::default();
    let (basis, old) = start(&mut store, "restart");
    let mut stopped = old.clone();
    stopped.state = ServiceRuntimeState::Stopped;
    store.settle_runtime_binding(&old, stopped).unwrap();
    let mut current = store
        .begin_runtime_services(&basis, Path::new("/workspace"))
        .unwrap()
        .remove(0);
    current.state = ServiceRuntimeState::Ready;
    current.orchestration_directory = Some(PathBuf::from("/runs/restart/2"));
    store
        .publish_runtime_services(&basis, &[current.clone()])
        .unwrap();
    let mut late = old.clone();
    late.endpoint = Some("http://old".into());
    assert!(!store.apply_runtime_observation(&old, &late));
    assert!(store.settle_runtime_binding(&old, late).is_err());
    let mut failed = current.clone();
    failed.state = ServiceRuntimeState::Unknown;
    failed.last_error = Some("current observation unavailable".into());
    assert!(store.apply_runtime_observation(&current, &failed));
    assert!(store.apply_runtime_observation(&failed, &current));
    assert_eq!(
        store.binding(&old.attempt_id, &old.service_id),
        Some(current)
    );
}

#[test]
fn startup_publication_validates_all_targets_before_modifying_any() {
    let mut store = RuntimeStore::default();
    let (basis, current) = start(&mut store, "atomic");
    let before = serde_json::to_value(&store).unwrap();
    let mut valid = current.clone();
    valid.endpoint = Some("http://new".into());
    let mut foreign = current;
    foreign.change_id = ChangeId::from("other".to_string());
    assert!(
        store
            .publish_runtime_services(&basis, &[valid, foreign])
            .is_err()
    );
    assert_eq!(serde_json::to_value(&store).unwrap(), before);
}
