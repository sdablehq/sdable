#![cfg(test)]
use super::*;
use sdable_core::{ProjectId, authority::ChangeId, runtime::*};

fn binding() -> AttemptServiceBinding {
    AttemptServiceBinding {
        project_id: ProjectId::from("project:test".to_string()),
        change_id: ChangeId::from("change:test".to_string()),
        attempt_id: AttemptId::from("attempt:test".to_string()),
        service_id: ServiceId::parse("web").unwrap(),
        runtime_revision: 1,
        runtime_basis_digest: "basis".into(),
        runtime_instance_name: "instance".into(),
        worktree_path: "/tmp/worktree".into(),
        state: ServiceRuntimeState::Ready,
        failure_kind: None,
        orchestration_directory: None,
        phase: None,
        resource_ref: Some("process:1".into()),
        endpoint: Some("http://localhost:3000".into()),
        last_error: None,
        diagnostic: None,
        observations: Vec::new(),
        preview: Some(AttemptPreviewState {
            capabilities: Default::default(),
            kind: AttemptPreviewStateKind::Web,
            state: AttemptPreviewStatus::Ready,
            presentation: Default::default(),
            endpoint: None,
            native_surface_ref: None,
            error: None,
            diagnostic: None,
        }),
    }
}

#[test]
fn old_target_rejects_restart_even_when_configuration_and_endpoint_match() {
    let mut current = binding();
    let target = PreviewControlTarget::new(current.clone(), "lease".into());
    assert!(target.validate(&current.attempt_id, &current).is_ok());
    current.runtime_revision += 1;
    assert!(target.validate(&current.attempt_id, &current).is_err());
    let reconnected = PreviewControlTarget::new(current.clone(), "new-lease".into());
    assert!(reconnected.validate(&current.attempt_id, &current).is_ok());
}

#[test]
fn active_attempt_and_resource_changes_cannot_redirect_a_target() {
    let original = binding();
    let target = PreviewControlTarget::new(original.clone(), "lease".into());
    assert!(
        target
            .validate(&AttemptId::from("attempt:other".to_string()), &original)
            .is_err()
    );
    for mutate in [
        |b: &mut AttemptServiceBinding| b.project_id = ProjectId::from("other".to_owned()),
        |b: &mut AttemptServiceBinding| b.change_id = ChangeId::from("other".to_owned()),
        |b: &mut AttemptServiceBinding| b.attempt_id = AttemptId::from("other".to_owned()),
        |b: &mut AttemptServiceBinding| b.runtime_basis_digest.push('2'),
        |b: &mut AttemptServiceBinding| b.orchestration_directory = Some("/tmp/next".into()),
        |b: &mut AttemptServiceBinding| b.preview.as_mut().unwrap().endpoint = Some("other".into()),
        |b: &mut AttemptServiceBinding| b.runtime_instance_name.push('2'),
        |b: &mut AttemptServiceBinding| b.resource_ref = Some("process:2".into()),
        |b: &mut AttemptServiceBinding| b.service_id = ServiceId::parse("desktop").unwrap(),
        |b: &mut AttemptServiceBinding| b.state = ServiceRuntimeState::Stopped,
        |b: &mut AttemptServiceBinding| b.preview = None,
        |b: &mut AttemptServiceBinding| b.endpoint = Some("http://localhost:4000".into()),
    ] {
        let mut current = original.clone();
        mutate(&mut current);
        assert!(target.validate(&current.attempt_id, &current).is_err());
    }
}

#[test]
fn native_window_identity_is_required_even_at_the_same_address() {
    let mut current = binding();
    let preview = current.preview.as_mut().unwrap();
    preview.kind = AttemptPreviewStateKind::Tauri;
    preview.presentation = sdable_core::runtime_instance::RuntimePresentationKind::NativeWindow;
    let missing = PreviewControlTarget::new(current.clone(), "lease".into());
    assert!(missing.validate(&current.attempt_id, &current).is_err());
    current.preview.as_mut().unwrap().native_surface_ref = Some("pid:123".into());
    let target = PreviewControlTarget::new(current.clone(), "lease".into());
    target.validate(&current.attempt_id, &current).unwrap();
    current.preview.as_mut().unwrap().native_surface_ref = Some("pid:456".into());
    assert!(target.validate(&current.attempt_id, &current).is_err());
}

#[test]
fn released_lease_cannot_capture_or_release_a_new_owner() {
    use crate::control_plane::preview::{PreviewConsumerKind, PreviewController};
    let root = tempfile::tempdir().unwrap();
    let current = binding();
    let mut store = RuntimeStore::default();
    store.put_binding(current.clone());
    let path = root.path().join("runtime.json");
    crate::control_plane::project_files::create_test_project_file(
        &path,
        &current.project_id,
        store,
    );
    let controller = PreviewController::new();
    let activity_root = tempfile::tempdir().unwrap();
    controller.register(&current.project_id, path).unwrap();
    let instance = ServiceRuntimeRef::new(current.attempt_id.clone(), current.service_id.clone());
    let lease = controller
        .acquire_activity(
            activity_root.path(),
            &ProjectId::from("p".to_string()),
            &instance,
            PreviewConsumerKind::AgentCapture,
        )
        .unwrap();
    let target = PreviewControlTarget::new(current.clone(), lease.clone());
    assert!(controller.validate_control(&target).is_ok());
    assert!(controller.release_activity(&instance, &lease));
    assert!(controller.validate_control(&target).is_err());
    let next = controller
        .acquire_activity(
            activity_root.path(),
            &ProjectId::from("p".to_string()),
            &instance,
            PreviewConsumerKind::AgentCapture,
        )
        .unwrap();
    let reconnected = PreviewControlTarget::new(current, next);
    assert!(!controller.release_activity(&instance, &lease));
    assert!(controller.validate_control(&reconnected).is_ok());
}

#[test]
fn capture_appends_to_current_store_and_rejects_replaced_runtime() {
    use crate::control_plane::preview::{PreviewConsumerKind, PreviewController};
    let root = tempfile::tempdir().unwrap();
    let mut current = binding();
    let mut store = RuntimeStore::default();
    let service = crate::preview_provider::tests::service();
    let selection = ChangeRuntimeSelection {
        project_id: current.project_id.clone(),
        change_id: current.change_id.clone(),
        inherit_project_defaults: false,
        selected_service_ids: vec![service.id.clone()],
        revision: 1,
        updated_at_ms: 1,
    };
    let basis = store
        .adopt_runtime_basis(
            &selection,
            current.attempt_id.clone(),
            vec![service.clone()],
            Some("node".into()),
            1,
        )
        .unwrap();
    current.runtime_basis_digest = basis.digest.clone();
    store.put_binding(current.clone());
    let path = root.path().join("runtime.json");
    crate::control_plane::project_files::create_test_project_file(
        &path,
        &current.project_id,
        store,
    );
    let controller = PreviewController::new();
    let activity_root = tempfile::tempdir().unwrap();
    controller
        .register(&current.project_id, path.clone())
        .unwrap();
    let instance = ServiceRuntimeRef::new(current.attempt_id.clone(), current.service_id.clone());
    let lease = controller
        .acquire_activity(
            activity_root.path(),
            &ProjectId::from("p".to_string()),
            &instance,
            PreviewConsumerKind::AgentCapture,
        )
        .unwrap();
    let target = PreviewControlTarget::new(current.clone(), lease);
    let capture = PreviewCapture {
        target_observation: None,
        window_state_error: None,
        verification_basis: None,
        image_sha256: None,
        webview_window_state: None,
        id: "capture:test".into(),
        source_turn_id: None,
        route: "/".into(),
        file_path: root.path().join("capture.png"),
        created_at_ms: 1,
        requirement_keys: vec!["requirement:test".into()],
        evidence_rationale: Some("visible result".into()),
        observation_revision: Some(1),
    };
    let mut other = current.clone();
    other.attempt_id = AttemptId::from("attempt:other".to_string());
    controller
        .update_store(&current.project_id, |store| {
            store.put_binding(other.clone());
            Ok(())
        })
        .unwrap();
    controller
        .append_control_capture(&target, &current.attempt_id, capture.clone())
        .unwrap();
    let persisted: RuntimeStore =
        crate::control_plane::project_files::read_test_project_file(&path, &current.project_id);
    assert!(
        persisted
            .binding(&other.attempt_id, &other.service_id)
            .is_some()
    );
    assert_eq!(
        persisted
            .captures_for_attempt(&current.project_id, &current.attempt_id)
            .len(),
        1
    );
    let mut restarted = current.clone();
    restarted.runtime_revision += 1;
    controller
        .update_store(&current.project_id, |store| {
            store.put_binding(restarted);
            Ok(())
        })
        .unwrap();
    assert!(
        controller
            .append_control_capture(&target, &current.attempt_id, capture)
            .is_err()
    );
    let persisted = controller.snapshot(&current.project_id).unwrap();
    let records = persisted.captures_for_attempt(&current.project_id, &current.attempt_id);
    assert_eq!(
        records.len(),
        1,
        "rejected stale capture must preserve existing history"
    );
    assert_eq!(
        records[0].source_runtime_revision,
        Some(basis.runtime_revision)
    );
    assert_eq!(
        records[0].source_runtime_basis_digest.as_deref(),
        Some(basis.digest.as_str())
    );
    assert_eq!(records[0].source_bundle, Some(service.bundle.clone()));
}
