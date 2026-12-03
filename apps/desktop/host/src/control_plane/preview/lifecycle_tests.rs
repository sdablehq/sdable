#![cfg(test)]
use super::*;

#[test]
fn attempt_lifecycle_excludes_automation_and_releases_for_retry() {
    let controller = PreviewController::new();
    let activity_root = tempfile::tempdir().unwrap();
    let instance = ServiceRuntimeRef::new(
        AttemptId::from("a".to_string()),
        ServiceId::parse("web").unwrap(),
    );
    let other = AttemptId::from("b".to_string());
    let lease = controller.begin_lifecycle(&instance.attempt_id).unwrap();
    assert!(controller.lifecycle_active(&instance.attempt_id));
    assert!(controller.begin_lifecycle(&instance.attempt_id).is_err());
    assert!(
        controller
            .acquire_activity(
                activity_root.path(),
                &ProjectId::from("p".to_string()),
                &instance,
                PreviewConsumerKind::AgentCapture
            )
            .is_err()
    );
    assert!(controller.begin_lifecycle(&other).is_ok());
    drop(lease);
    let automation = controller
        .acquire_activity(
            activity_root.path(),
            &ProjectId::from("p".to_string()),
            &instance,
            PreviewConsumerKind::AgentCapture,
        )
        .unwrap();
    assert!(controller.begin_lifecycle(&instance.attempt_id).is_err());
    assert_eq!(
        controller
            .with_runtime_observation(&instance.attempt_id, || Ok(true))
            .unwrap(),
        Some(true)
    );
    controller.release_activity(&instance, &automation);
    assert!(controller.begin_lifecycle(&instance.attempt_id).is_ok());
}

#[test]
fn stop_revokes_static_connections_without_changing_other_attempts() {
    let controller = PreviewController::new();
    let activity_root = tempfile::tempdir().unwrap();
    let root = tempfile::tempdir().unwrap();
    let binding = crate::preview_provider::tests::binding(root.path(), "stop");
    let instance = ServiceRuntimeRef::new(binding.attempt_id.clone(), binding.service_id.clone());
    let other = ServiceRuntimeRef::new(
        "another-attempt".to_string().into(),
        instance.service_id.clone(),
    );
    let viewer = controller
        .acquire_activity(
            activity_root.path(),
            &ProjectId::from("p".to_string()),
            &instance,
            PreviewConsumerKind::Viewer,
        )
        .unwrap();
    let automation = controller
        .acquire_activity(
            activity_root.path(),
            &ProjectId::from("p".to_string()),
            &instance,
            PreviewConsumerKind::AgentCapture,
        )
        .unwrap();
    let other_lease = controller
        .acquire_activity(
            activity_root.path(),
            &ProjectId::from("p".to_string()),
            &other,
            PreviewConsumerKind::AgentCapture,
        )
        .unwrap();
    let target = super::super::preview_target::PreviewControlTarget::new(
        binding.clone(),
        automation.clone(),
    );
    controller
        .activities
        .lock()
        .unwrap()
        .get_mut(&instance)
        .unwrap()
        .agent_owner = Some(PreviewAgentOwner {
        session_id: "active-session".to_string().into(),
        turn_id: "active-turn".to_string().into(),
    });
    controller
        .request_takeover(&instance, &viewer)
        .unwrap()
        .unwrap();
    assert!(controller.begin_lifecycle(&instance.attempt_id).is_err());

    let stop = controller
        .begin_stop_lifecycle(&instance.attempt_id)
        .unwrap();
    assert!(controller.validate_control(&target).is_err());
    assert!(
        controller
            .validate_viewer(&instance, &viewer, false)
            .is_err()
    );
    assert!(!controller.activity(&instance).takeover_pending);
    assert!(
        controller
            .acquire_activity(
                activity_root.path(),
                &ProjectId::from("p".to_string()),
                &instance,
                PreviewConsumerKind::AgentCapture
            )
            .is_err()
    );
    assert!(
        controller
            .acquire_activity(
                activity_root.path(),
                &ProjectId::from("p".to_string()),
                &instance,
                PreviewConsumerKind::Viewer
            )
            .is_err()
    );
    assert!(
        controller
            .begin_stop_lifecycle(&instance.attempt_id)
            .is_err()
    );
    assert!(controller.release_activity(&other, &other_lease));
    drop(stop);

    let next = controller
        .acquire_activity(
            activity_root.path(),
            &ProjectId::from("p".to_string()),
            &instance,
            PreviewConsumerKind::AgentCapture,
        )
        .unwrap();
    let current = super::super::preview_target::PreviewControlTarget::new(binding, next);
    assert!(!controller.release_activity(&instance, &automation));
    assert!(!controller.release_activity(&instance, &viewer));
    assert!(controller.validate_control(&target).is_err());
    controller.validate_control(&current).unwrap();
    assert!(
        controller
            .validate_viewer(&instance, &viewer, false)
            .is_err()
    );
}

#[test]
fn stop_revocation_does_not_mistake_inflight_operation_for_settlement() {
    use std::sync::mpsc;
    let controller = Arc::new(PreviewController::new());
    let activity_root = tempfile::tempdir().unwrap();
    let root = tempfile::tempdir().unwrap();
    let binding = crate::preview_provider::tests::binding(root.path(), "inflight");
    let instance = ServiceRuntimeRef::new(binding.attempt_id.clone(), binding.service_id.clone());
    let lease = controller
        .acquire_activity(
            activity_root.path(),
            &ProjectId::from("p".to_string()),
            &instance,
            PreviewConsumerKind::AgentCapture,
        )
        .unwrap();
    let target = super::super::preview_target::PreviewControlTarget::new(binding, lease);
    let (entered_tx, entered_rx) = mpsc::channel();
    let (settle_tx, settle_rx) = mpsc::channel();
    let worker_controller = controller.clone();
    let worker_instance = instance.clone();
    let worker = std::thread::spawn(move || {
        worker_controller.with_instance_operation(&worker_instance, || {
            worker_controller.validate_control(&target)?;
            entered_tx.send(()).unwrap();
            settle_rx
                .recv_timeout(std::time::Duration::from_secs(5))
                .unwrap();
            worker_controller.validate_control(&target)
        })
    });
    entered_rx
        .recv_timeout(std::time::Duration::from_secs(5))
        .unwrap();
    let stop = controller
        .begin_stop_lifecycle(&instance.attempt_id)
        .unwrap();
    assert_eq!(
        controller
            .try_with_instance_operation(&instance, || Ok(()))
            .unwrap(),
        None
    );
    settle_tx.send(()).unwrap();
    assert!(worker.join().unwrap().is_err());
    controller
        .with_instance_operation(&instance, || Ok(()))
        .unwrap();
    drop(stop);
    assert!(
        controller
            .begin_stop_lifecycle(&instance.attempt_id)
            .is_ok()
    );
}

#[test]
fn conditional_compensation_does_not_revoke_a_successor_or_unknown_source() {
    let root = tempfile::tempdir().unwrap();
    let controller = PreviewController::new();
    let binding = crate::preview_provider::tests::binding(root.path(), "new-generation");
    let instance = ServiceRuntimeRef::new(binding.attempt_id.clone(), binding.service_id.clone());
    let lease = controller
        .acquire_activity(
            root.path(),
            &binding.project_id,
            &instance,
            PreviewConsumerKind::AgentCapture,
        )
        .unwrap();
    let target = super::super::preview_target::PreviewControlTarget::new(binding.clone(), lease);
    assert!(
        controller
            .begin_stop_lifecycle_if(&binding.attempt_id, || Ok(false))
            .unwrap()
            .is_none()
    );
    controller.validate_control(&target).unwrap();
    assert!(
        controller
            .begin_stop_lifecycle_if(&binding.attempt_id, || Err(
                "Source generation could not be read".into()
            ))
            .is_err()
    );
    controller.validate_control(&target).unwrap();
    let close = controller
        .begin_stop_lifecycle_if(&binding.attempt_id, || Ok(true))
        .unwrap()
        .unwrap();
    assert!(controller.validate_control(&target).is_err());
    drop(close);
}

#[test]
fn retired_viewer_observation_and_release_do_not_touch_successor() {
    let controller = PreviewController::new();
    let root = tempfile::tempdir().unwrap();
    let project = ProjectId::from("p".to_owned());
    let instance = ServiceRuntimeRef::new("a".to_owned().into(), ServiceId::parse("web").unwrap());
    let lease = controller
        .acquire_activity(
            root.path(),
            &project,
            &instance,
            PreviewConsumerKind::Viewer,
        )
        .unwrap();
    assert!(controller.viewer_observable(&instance, &lease).unwrap());
    let stop = controller
        .begin_stop_lifecycle(&instance.attempt_id)
        .unwrap();
    assert!(!controller.viewer_observable(&instance, &lease).unwrap());
    assert!(
        controller
            .release_activity_by_lease(&instance.attempt_id, Some(&instance.service_id), &lease)
            .unwrap()
            .is_none()
    );
    drop(stop);
    let successor = controller
        .acquire_activity(
            root.path(),
            &project,
            &instance,
            PreviewConsumerKind::Viewer,
        )
        .unwrap();
    assert!(!controller.viewer_observable(&instance, &lease).unwrap());
    assert!(
        controller
            .release_activity_by_lease(&instance.attempt_id, Some(&instance.service_id), &lease)
            .unwrap()
            .is_none()
    );
    assert!(controller.viewer_observable(&instance, &successor).unwrap());
    assert_eq!(controller.activity(&instance).viewer_count, 1);
    assert!(controller.validate_viewer(&instance, &lease, true).is_err());
}
