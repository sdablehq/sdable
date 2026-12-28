#![cfg(test)]
use super::*;

#[test]
fn turn_end_closes_retained_handlers_and_does_not_acquire_a_lease() {
    let session = Arc::new(PreviewSession::default());
    let guard = PreviewTurnGuard(session.clone());
    assert!(session.with_state(|slot| Ok(slot.is_none())).unwrap());
    drop(guard);
    let mut invoked = false;
    assert!(
        session
            .with_state(|_| {
                invoked = true;
                Ok(())
            })
            .is_err()
    );
    assert!(!invoked);
}

#[test]
fn turn_end_during_operation_does_not_block_and_rejects_next_call() {
    let session = Arc::new(PreviewSession::default());
    let guard = PreviewTurnGuard(session.clone());
    session
        .with_state(|_| {
            assert!(session.with_state(|_| Ok(())).is_err());
            drop(guard);
            Ok(())
        })
        .unwrap();
    assert!(session.with_state(|_| Ok(())).is_err());
}

#[test]
fn split_connection_tools_accept_only_their_own_arguments() {
    assert!(
        serde_json::from_value::<ConnectArguments>(serde_json::json!({"serviceId":"web"})).is_ok()
    );
    assert!(serde_json::from_value::<EmptyArguments>(serde_json::json!({})).is_ok());
    for value in [
        serde_json::json!({"action": "connect", "serviceId": "web"}),
        serde_json::json!({"serviceId": "web", "attemptId": "attempt:other"}),
        serde_json::json!({"serviceId": "web", "projectId": "project:other"}),
    ] {
        assert!(serde_json::from_value::<ConnectArguments>(value).is_err());
    }
    for value in [
        serde_json::json!({"action": "list"}),
        serde_json::json!({"serviceId": "web"}),
        serde_json::json!({"executionId": "execution"}),
    ] {
        assert!(serde_json::from_value::<EmptyArguments>(value).is_err());
    }
}
#[test]
fn reconnect_releases_old_control_before_observation_and_failure_stays_disconnected() {
    struct Lease(Arc<AtomicBool>);
    impl Drop for Lease {
        fn drop(&mut self) {
            self.0.store(true, Ordering::Release);
        }
    }
    let old_released = Arc::new(AtomicBool::new(false));
    let new_released = Arc::new(AtomicBool::new(false));
    let mut slot = Some(Lease(old_released.clone()));
    let observation = replace_connection(&mut slot, || {
        assert!(old_released.load(Ordering::Acquire));
        Ok((Lease(new_released.clone()), "fresh screenshot"))
    })
    .unwrap();
    assert_eq!(observation, "fresh screenshot");
    assert!(!new_released.load(Ordering::Acquire));
    let result: Result<(), sdable_core::error::ErrorInput> = replace_connection(&mut slot, || {
        assert!(new_released.load(Ordering::Acquire));
        Err("new target unavailable".into())
    });
    assert!(result.is_err());
    assert!(slot.is_none());
}

#[test]
fn selection_is_automatic_only_for_one_preview_and_cannot_cross_attempts() {
    use sdable_core::{
        authority::AttemptId,
        runtime::{AttemptServiceBinding, RuntimeStore},
    };
    fn binding(attempt: &str, service: &str, digest: &str) -> AttemptServiceBinding {
        serde_json::from_value(serde_json::json!({
            "projectId": "project:test", "changeId": "change:test", "attemptId": attempt,
            "serviceId": service, "runtimeRevision": 1, "runtimeBasisDigest": digest,
            "runtimeInstanceName": format!("{attempt}:{service}"), "worktreePath": "/tmp/test",
            "state": "ready", "preview": {"kind": "web", "state": "ready", "presentation": "embeddedWeb"}
        })).unwrap()
    }
    let attempt = AttemptId::from("attempt:current".to_string());
    let mut runtime = RuntimeStore::default();
    let web = crate::preview_provider::tests::service();
    let mut desktop = web.clone();
    desktop.id = sdable_core::runtime::ServiceId::parse("desktop").unwrap();
    let selection = sdable_core::runtime::ChangeRuntimeSelection {
        project_id: ProjectId::from("project:test".to_string()),
        change_id: sdable_core::authority::ChangeId::from("change:test".to_string()),
        inherit_project_defaults: false,
        selected_service_ids: vec![web.id.clone(), desktop.id.clone()],
        revision: 1,
        updated_at_ms: 1,
    };
    let basis = runtime
        .adopt_runtime_basis(
            &selection,
            attempt.clone(),
            vec![web, desktop],
            Some("node".into()),
            1,
        )
        .unwrap();
    runtime.put_binding(binding(attempt.as_str(), "web", &basis.digest));
    runtime.put_binding(binding("attempt:other", "foreign", &basis.digest));
    assert_eq!(
        resolve_preview_binding(&runtime, &attempt, None)
            .unwrap()
            .service_id
            .as_str(),
        "web"
    );
    runtime.put_binding(binding(attempt.as_str(), "desktop", &basis.digest));
    assert!(resolve_preview_binding(&runtime, &attempt, None).is_err());
    assert_eq!(
        resolve_preview_binding(&runtime, &attempt, Some("desktop"))
            .unwrap()
            .service_id
            .as_str(),
        "desktop"
    );
    assert!(resolve_preview_binding(&runtime, &attempt, Some("foreign")).is_err());
}

#[test]
fn new_run_targets_current_b_while_removed_a_capture_remains_accessible() {
    use sdable_core::{
        authority::{AttemptId, ChangeId},
        runtime::*,
    };
    let project = ProjectId::from("preview-history".to_string());
    let change = ChangeId::from("change".to_string());
    let attempt = AttemptId::from("attempt".to_string());
    let mut runtime = RuntimeStore::default();
    let service = crate::preview_provider::tests::service();
    let a = runtime
        .create_service(project.clone(), service.configuration.clone())
        .unwrap();
    let b = runtime
        .create_service(project.clone(), service.configuration)
        .unwrap();
    let mut selection = ChangeRuntimeSelection {
        project_id: project,
        change_id: change,
        inherit_project_defaults: false,
        selected_service_ids: vec![a.id.clone()],
        revision: 1,
        updated_at_ms: 1,
    };
    let graph = runtime.resolve_selection(&selection).unwrap();
    let previous = runtime
        .adopt_runtime_basis(&selection, attempt.clone(), graph, Some("node".into()), 1)
        .unwrap();
    let mut history = AttemptServiceBinding::new(&previous, &a, "/tmp/test".into());
    history.state = ServiceRuntimeState::Stopped;
    runtime.register_capture(crate::preview_captures::test_capture(&history, serde_json::from_value(serde_json::json!({
        "id":"old-capture","route":"/","filePath":"/capture.png","createdAtMs":1,"verificationBasis":previous.digest
    })).unwrap())).unwrap();
    runtime.put_binding(history.clone());
    let controller = control_plane::preview::PreviewController::new();
    let activity_root = tempfile::tempdir().unwrap();
    let a_instance = sdable_core::runtime::ServiceRuntimeRef::new(attempt.clone(), a.id.clone());
    let viewer = controller
        .acquire_activity(
            activity_root.path(),
            &selection.project_id,
            &a_instance,
            control_plane::preview::PreviewConsumerKind::Viewer,
        )
        .unwrap();
    let lifecycle = controller.begin_lifecycle(&attempt).unwrap();

    selection.selected_service_ids = vec![b.id.clone()];
    selection.revision = 2;
    let graph = runtime.resolve_selection(&selection).unwrap();
    let current = runtime
        .adopt_runtime_basis(&selection, attempt.clone(), graph, Some("node".into()), 2)
        .unwrap();
    let mut binding = AttemptServiceBinding::new(&current, &b, "/tmp/test".into());
    binding.state = ServiceRuntimeState::Ready;
    runtime.put_binding(binding);
    drop(lifecycle);
    assert!(
        controller
            .release_activity_by_lease(&attempt, Some(&b.id), &viewer)
            .unwrap()
            .is_none()
    );
    assert_eq!(
        controller
            .release_activity_by_lease(&attempt, None, &viewer)
            .unwrap(),
        Some(a_instance.clone())
    );
    assert_eq!(
        controller.activity(&a_instance).viewer_count,
        0,
        "omitted-service release follows the old lease owner, not current B"
    );

    assert_eq!(
        resolve_preview_binding(&runtime, &attempt, None)
            .unwrap()
            .service_id,
        b.id
    );
    assert!(resolve_preview_binding(&runtime, &attempt, Some(a.id.as_str())).is_err());
    assert_eq!(
        preview_runtime::current_preview_bindings(&runtime, &attempt).len(),
        1,
        "Agent list and default routing share the current-run filter"
    );
    let projected =
        preview_runtime::project_preview_bindings(&runtime, runtime.bindings_for_attempt(&attempt));
    assert!(
        projected
            .iter()
            .find(|item| item.service_id == a.id)
            .unwrap()
            .preview
            .is_none()
    );
    assert!(
        projected
            .iter()
            .find(|item| item.service_id == b.id)
            .unwrap()
            .preview
            .is_some()
    );
    assert_eq!(runtime.binding(&attempt, &a.id).unwrap(), history);
    let retained = runtime
        .capture(&selection.project_id, &attempt, "old-capture")
        .unwrap();
    assert_eq!(retained.source_service_id, a.id);
    assert_eq!(retained.capture.id, "old-capture");
    assert_eq!(
        runtime.bindings_for_attempt(&attempt).len(),
        2,
        "cleanup retains both raw bindings; Capture history is independent"
    );
}

#[test]
fn migrated_old_preview_projection_cannot_grant_current_surface_capability() {
    use sdable_core::{
        authority::{AttemptId, ChangeId},
        runtime::*,
    };
    let project = ProjectId::from("history-no-surface".to_owned());
    let attempt = AttemptId::from("attempt".to_owned());
    let change = ChangeId::from("change".to_owned());
    let mut runtime = RuntimeStore::default();
    let mut service = crate::preview_provider::tests::service();
    let old_preview = AttemptServiceBinding::new(
        &AttemptRuntimeBasis {
            project_id: project.clone(),
            change_id: change.clone(),
            attempt_id: attempt.clone(),
            runtime_revision: 1,
            selection_revision: 1,
            selected_service_ids: vec![service.id.clone()],
            effective_services: vec![service.clone()],
            node_runtime_basis: Some("node".into()),
            digest: "old".into(),
            created_at_ms: 1,
        },
        &service,
        "/tmp/history".into(),
    )
    .preview;
    service.presentation = None;
    let selection = ChangeRuntimeSelection {
        project_id: project.clone(),
        change_id: change,
        inherit_project_defaults: false,
        selected_service_ids: vec![service.id.clone()],
        revision: 1,
        updated_at_ms: 1,
    };
    let basis = runtime
        .adopt_runtime_basis(
            &selection,
            attempt.clone(),
            vec![service.clone()],
            Some("node".into()),
            2,
        )
        .unwrap();
    let mut binding = AttemptServiceBinding::new(&basis, &service, "/tmp/history".into());
    binding.state = ServiceRuntimeState::Stopped;
    binding.preview = old_preview;
    runtime.register_capture(crate::preview_captures::test_capture(&binding,
        serde_json::from_value(serde_json::json!({"id":"old","route":"/","filePath":"/capture.png","createdAtMs":1})).unwrap())).unwrap();
    runtime.put_binding(binding);
    assert!(preview_runtime::current_preview_bindings(&runtime, &attempt).is_empty());
    assert!(resolve_preview_binding(&runtime, &attempt, None).is_err());
    assert_eq!(
        runtime
            .capture(&project, &attempt, "old")
            .unwrap()
            .capture
            .id,
        "old"
    );
}
#[test]
fn closing_the_turn_interrupts_native_calls_before_the_session_lock_is_released() {
    let session = Arc::new(PreviewSession::default());
    let guard = PreviewTurnGuard(session.clone());
    let interrupted = Arc::new(AtomicBool::new(false));
    let signal = interrupted.clone();
    *session.interrupt.lock().unwrap() =
        Some(Box::new(move || signal.store(true, Ordering::Release)));
    let result = session.with_state(|_| {
        drop(guard);
        assert!(interrupted.load(Ordering::Acquire));
        Ok("stale native result")
    });
    assert!(result.is_err());
}

#[test]
fn closing_the_turn_preserves_the_dispatched_result_without_a_cancel_hook() {
    let session = Arc::new(PreviewSession::default());
    let guard = PreviewTurnGuard(session.clone());
    let result = session.with_state(|_| {
        drop(guard);
        Ok("completed")
    });
    assert_eq!(result.unwrap(), "completed");
    assert!(session.with_state(|_| Ok(())).is_err());
}
