#![cfg(test)]
use super::*;

#[test]
fn takeover_revokes_tools_and_keeps_human_blocked_until_turn_and_operation_settle() {
    let controller = PreviewController::new();
    let activity_root = tempfile::tempdir().unwrap();
    let root = tempfile::tempdir().unwrap();
    let binding = crate::preview_provider::tests::binding(root.path(), "handoff");
    let instance = ServiceRuntimeRef::new(binding.attempt_id.clone(), binding.service_id.clone());
    let viewer = controller
        .acquire_activity(
            activity_root.path(),
            &ProjectId::from("p".to_string()),
            &instance,
            PreviewConsumerKind::Viewer,
        )
        .unwrap();
    controller
        .validate_viewer(&instance, &viewer, true)
        .unwrap();
    let agent = controller
        .acquire_activity(
            activity_root.path(),
            &ProjectId::from("p".to_string()),
            &instance,
            PreviewConsumerKind::AgentCapture,
        )
        .unwrap();
    let owner = PreviewAgentOwner {
        session_id: "session:actual".to_string().into(),
        turn_id: "turn:actual".to_string().into(),
    };
    controller
        .activities
        .lock()
        .unwrap()
        .get_mut(&instance)
        .unwrap()
        .agent_owner = Some(owner.clone());
    let target =
        super::super::super::preview_target::PreviewControlTarget::new(binding, agent.clone());
    controller.validate_control(&target).unwrap();
    let request = controller
        .request_takeover(&instance, &viewer)
        .unwrap()
        .unwrap();
    assert_eq!(request.owner, owner);
    assert!(controller.validate_control(&target).is_err());
    assert!(
        controller
            .validate_viewer(&instance, &viewer, true)
            .is_err()
    );
    assert!(!controller.finish_takeover(&instance, &request).unwrap());
    assert!(controller.release_activity(&instance, &agent));
    assert!(controller.activity(&instance).takeover_pending);
    assert!(
        controller
            .validate_viewer(&instance, &viewer, true)
            .is_err()
    );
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
    assert_eq!(
        controller.request_takeover(&instance, &viewer).unwrap(),
        Some(request.clone())
    );
    controller
        .with_instance_operation(&instance, || {
            assert!(controller.finish_takeover(&instance, &request)?);
            Ok(())
        })
        .unwrap();
    controller
        .validate_viewer(&instance, &viewer, true)
        .unwrap();
    assert!(!controller.activity(&instance).takeover_pending);
    assert!(
        controller
            .acquire_activity(
                activity_root.path(),
                &ProjectId::from("p".to_string()),
                &instance,
                PreviewConsumerKind::AgentCapture
            )
            .is_ok()
    );
}

#[test]
fn stale_viewers_and_capture_without_a_turn_cannot_issue_takeover() {
    let controller = PreviewController::new();
    let activity_root = tempfile::tempdir().unwrap();
    let instance = ServiceRuntimeRef::new(
        "attempt:view".to_string().into(),
        ServiceId::parse("web").unwrap(),
    );
    let viewer = controller
        .acquire_activity(
            activity_root.path(),
            &ProjectId::from("p".to_string()),
            &instance,
            PreviewConsumerKind::Viewer,
        )
        .unwrap();
    let capture = controller
        .acquire_activity(
            activity_root.path(),
            &ProjectId::from("p".to_string()),
            &instance,
            PreviewConsumerKind::AgentCapture,
        )
        .unwrap();
    assert!(controller.request_takeover(&instance, &viewer).is_err());
    assert!(!controller.activity(&instance).takeover_pending);
    controller.release_activity(&instance, &capture);
    assert!(
        controller
            .request_takeover(&instance, &viewer)
            .unwrap()
            .is_none()
    );
    controller.release_activity(&instance, &viewer);
    assert!(
        controller
            .validate_viewer(&instance, &viewer, true)
            .is_err()
    );
    assert!(controller.request_takeover(&instance, &viewer).is_err());
}
