#![cfg(test)]
use super::*;

#[test]
fn lifecycle_conflict_is_retryable_without_blocking_other_instances() {
    use std::sync::mpsc;
    let controller = Arc::new(PreviewController::new());
    let web = ServiceRuntimeRef::new(
        AttemptId::from("attempt:web".to_string()),
        ServiceId::parse("web").unwrap(),
    );
    let other = ServiceRuntimeRef::new(
        AttemptId::from("attempt:other".to_string()),
        ServiceId::parse("web").unwrap(),
    );
    let (entered_tx, entered_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    let input_controller = controller.clone();
    let input_instance = web.clone();
    let input = std::thread::spawn(move || {
        input_controller
            .with_instance_operation(&input_instance, || {
                entered_tx.send(()).unwrap();
                release_rx.recv().unwrap();
                Ok(())
            })
            .unwrap()
    });
    entered_rx
        .recv_timeout(std::time::Duration::from_secs(5))
        .unwrap();
    assert!(controller.with_instance_operation(&web, || Ok(())).is_err());
    assert_eq!(
        controller
            .try_with_instance_operation(&web, || Ok(()))
            .unwrap(),
        None
    );
    controller
        .with_instance_operation(&other, || Ok(()))
        .unwrap();
    release_tx.send(()).unwrap();
    input.join().unwrap();
    controller.with_instance_operation(&web, || Ok(())).unwrap();
}

#[test]
fn capture_owner_admits_one_writer_per_runtime_instance() {
    let controller = PreviewController::new();
    let activity_root = tempfile::tempdir().unwrap();
    let attempt = AttemptId::from("attempt:capture".to_string());
    let web = ServiceRuntimeRef::new(attempt.clone(), ServiceId::parse("web").unwrap());
    let desktop = ServiceRuntimeRef::new(attempt, ServiceId::parse("desktop").unwrap());
    let lease = controller
        .acquire_activity(
            activity_root.path(),
            &ProjectId::from("p".to_string()),
            &web,
            PreviewConsumerKind::AgentCapture,
        )
        .unwrap();
    assert_eq!(
        controller.activity(&web).automation,
        Some(PreviewConsumerKind::AgentCapture)
    );
    assert!(
        controller
            .acquire_activity(
                activity_root.path(),
                &ProjectId::from("p".to_string()),
                &web,
                PreviewConsumerKind::AgentCapture
            )
            .is_err()
    );
    assert!(
        controller
            .acquire_activity(
                activity_root.path(),
                &ProjectId::from("p".to_string()),
                &desktop,
                PreviewConsumerKind::AgentCapture
            )
            .is_ok()
    );
    let viewer = controller
        .acquire_activity(
            activity_root.path(),
            &ProjectId::from("p".to_string()),
            &web,
            PreviewConsumerKind::Viewer,
        )
        .unwrap();
    assert_eq!(controller.activity(&web).viewer_count, 1);
    assert!(controller.release_activity(&web, &lease));
    assert_eq!(controller.activity(&web).automation, None);
    assert!(controller.release_activity(&web, &viewer));
}
