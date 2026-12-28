#![cfg(test)]
use super::*;
use crate::{control_plane::create_test_project_file, resource_owner};

#[test]
fn exit_candidate_stops_original_service_without_opening_business() {
    let root = tempfile::tempdir().unwrap();
    let (controller, providers, binding, scope) = fixture(root.path(), true);
    controller.remove(&binding.project_id).unwrap();
    let lifecycle = crate::control_plane::project_handle::ProjectLifecycle::preparing();
    lifecycle.set("Activating");
    controller
        .register_with_lifecycle(
            &binding.project_id,
            root.path().join("project.sqlite3"),
            lifecycle.clone(),
        )
        .unwrap();
    let old = crate::control_plane::project_handle::ProjectLifecycle::preparing();
    let _lease = controller
        .begin_stop_lifecycle(&binding.attempt_id)
        .unwrap();
    assert!(
        close_attempt_services_with_recovery(
            &controller,
            &providers,
            root.path(),
            &binding.project_id,
            &binding.attempt_id,
            AttemptStopMode::Exit { force: false },
            None,
            None,
            Some(&old),
            None,
        )
        .is_err()
    );
    assert!(!resource_owner::run_settled(&scope.run_directory).unwrap());
    close_attempt_services_with_recovery(
        &controller,
        &providers,
        root.path(),
        &binding.project_id,
        &binding.attempt_id,
        AttemptStopMode::Exit { force: false },
        None,
        None,
        Some(&lifecycle),
        None,
    )
    .unwrap()
    .require_settled()
    .unwrap();
    assert!(resource_owner::run_settled(&scope.run_directory).unwrap());
    assert!(controller.snapshot(&binding.project_id).is_err());
}

#[test]
fn exit_candidate_discovers_unbound_durable_owner_before_closing() {
    let root = tempfile::tempdir().unwrap();
    let (controller, providers, binding, scope) = fixture(root.path(), false);
    controller.remove(&binding.project_id).unwrap();
    let lifecycle = crate::control_plane::project_handle::ProjectLifecycle::preparing();
    lifecycle.set("Activating");
    controller
        .register_with_lifecycle(
            &binding.project_id,
            root.path().join("project.sqlite3"),
            lifecycle.clone(),
        )
        .unwrap();
    let old = crate::control_plane::project_handle::ProjectLifecycle::preparing();
    assert!(
        controller
            .recovery_snapshot(&binding.project_id, &old)
            .is_err()
    );
    assert!(!resource_owner::run_settled(&scope.run_directory).unwrap());
    let runtime = controller
        .recovery_snapshot(&binding.project_id, &lifecycle)
        .unwrap();
    let attempts = crate::commands::project_execution_stop::residual::discover_attempts(
        &runtime,
        root.path(),
        &binding.project_id,
        [],
    )
    .unwrap();
    assert_eq!(attempts.len(), 1);
    for attempt in attempts {
        let _lease = controller.begin_stop_lifecycle(&attempt).unwrap();
        close_attempt_services_with_recovery(
            &controller,
            &providers,
            root.path(),
            &binding.project_id,
            &attempt,
            AttemptStopMode::Exit { force: false },
            None,
            None,
            Some(&lifecycle),
            None,
        )
        .unwrap()
        .require_settled()
        .unwrap();
    }
    assert!(resource_owner::run_settled(&scope.run_directory).unwrap());
}

#[test]
fn exit_candidate_unreadable_durable_owner_blocks_candidate_close() {
    let root = tempfile::tempdir().unwrap();
    let (controller, _providers, binding, scope) = fixture(root.path(), false);
    controller.remove(&binding.project_id).unwrap();
    let lifecycle = crate::control_plane::project_handle::ProjectLifecycle::preparing();
    lifecycle.set("Activating");
    controller
        .register_with_lifecycle(
            &binding.project_id,
            root.path().join("project.sqlite3"),
            lifecycle.clone(),
        )
        .unwrap();
    let bad = root.path().join("attempts").join(native_filesystem::run_component("test:bad::broken"));
    std::fs::create_dir_all(&bad).unwrap();
    std::fs::write(bad.join("resource-owner.json"), b"{}").unwrap();
    let runtime = controller
        .recovery_snapshot(&binding.project_id, &lifecycle)
        .unwrap();
    assert!(
        crate::commands::project_execution_stop::residual::discover_attempts(
            &runtime,
            root.path(),
            &binding.project_id,
            []
        )
        .is_err()
    );
    assert!(!resource_owner::run_settled(&scope.run_directory).unwrap());
    assert!(
        controller
            .recovery_snapshot(&binding.project_id, &lifecycle)
            .is_ok()
    );
    assert_eq!(
        std::fs::read(bad.join("resource-owner.json")).unwrap(),
        b"{}"
    );
}

fn fixture(
    root: &Path,
    keep_binding: bool,
) -> (
    PreviewController,
    PreviewProviderRegistry,
    AttemptServiceBinding,
    resource_owner::ResourceScope,
) {
    fixture_for_project(root, keep_binding, None)
}
fn fixture_for_project(
    root: &Path,
    keep_binding: bool,
    project: Option<&ProjectId>,
) -> (
    PreviewController,
    PreviewProviderRegistry,
    AttemptServiceBinding,
    resource_owner::ResourceScope,
) {
    let mut binding = crate::preview_provider::tests::binding(root, "common-close");
    if let Some(project) = project {
        binding.project_id = project.clone();
    }
    binding.attempt_id = sdable_core::authority::AttemptId::from("test:common-close".to_string());
    binding.state = RuntimeState::Ready;
    let mut store = sdable_core::runtime::RuntimeStore::default();
    if keep_binding {
        store.put_binding(binding.clone());
    }
    let path = root.join("project.sqlite3");
    create_test_project_file(&path, &binding.project_id, store);
    let controller = PreviewController::new();
    controller.register(&binding.project_id, path).unwrap();
    let scope = crate::service_bundle::resource_scope(root, &binding);
    resource_owner::prepare(scope.clone()).unwrap();
    (
        controller,
        PreviewProviderRegistry::new(
            root.into(),
            crate::application_configuration::test_preview_configuration(),
        ),
        binding,
        scope,
    )
}

#[test]
fn removal_candidate_closes_original_preview_owner_without_business_admission() {
    let root = tempfile::tempdir().unwrap();
    let (controller, providers, binding, scope) = fixture(root.path(), false);
    controller.remove(&binding.project_id).unwrap();
    let lifecycle = crate::control_plane::project_handle::ProjectLifecycle::preparing();
    lifecycle.set("Activating");
    controller
        .register_with_lifecycle(
            &binding.project_id,
            root.path().join("project.sqlite3"),
            lifecycle.clone(),
        )
        .unwrap();
    assert!(controller.snapshot(&binding.project_id).is_err());
    assert!(
        close_targets_with_recovery(
            &controller,
            root.path(),
            &binding.project_id,
            &binding.attempt_id,
            Some(&crate::control_plane::project_handle::ProjectLifecycle::preparing())
        )
        .is_err()
    );
    let _lease = controller
        .begin_stop_lifecycle(&binding.attempt_id)
        .unwrap();
    let outcome = close_attempt_services_with_recovery(
        &controller,
        &providers,
        root.path(),
        &binding.project_id,
        &binding.attempt_id,
        AttemptStopMode::Explicit,
        None,
        None,
        Some(&lifecycle),
        None,
    )
    .unwrap();
    assert!(outcome.pending.is_empty() && outcome.failures.is_empty());
    assert!(resource_owner::run_settled(&scope.run_directory).unwrap());
    assert!(controller.snapshot(&binding.project_id).is_err());
}

#[test]
fn removal_candidate_preserves_inflight_preview_until_original_owner_settles() {
    let root = tempfile::tempdir().unwrap();
    let (controller, providers, binding, scope) = fixture(root.path(), true);
    controller.remove(&binding.project_id).unwrap();
    let lifecycle = crate::control_plane::project_handle::ProjectLifecycle::preparing();
    lifecycle.set("Activating");
    controller
        .register_with_lifecycle(
            &binding.project_id,
            root.path().join("project.sqlite3"),
            lifecycle.clone(),
        )
        .unwrap();
    let controller = Arc::new(controller);
    let instance = ServiceRuntimeRef::new(binding.attempt_id.clone(), binding.service_id.clone());
    let (entered_tx, entered_rx) = std::sync::mpsc::channel();
    let (release_tx, release_rx) = std::sync::mpsc::channel();
    let worker_controller = controller.clone();
    let worker_instance = instance.clone();
    let worker = std::thread::spawn(move || {
        worker_controller
            .with_instance_operation(&worker_instance, || {
                entered_tx.send(()).unwrap();
                release_rx.recv().unwrap();
                Ok(())
            })
            .unwrap()
    });
    entered_rx.recv_timeout(Duration::from_secs(5)).unwrap();
    let _lease = controller
        .begin_stop_lifecycle(&binding.attempt_id)
        .unwrap();
    let pending = close_attempt_services_with_recovery(
        &controller,
        &providers,
        root.path(),
        &binding.project_id,
        &binding.attempt_id,
        AttemptStopMode::Explicit,
        None,
        None,
        Some(&lifecycle),
        None,
    )
    .unwrap();
    assert_eq!(pending.pending, vec![instance]);
    assert!(!resource_owner::run_settled(&scope.run_directory).unwrap());
    release_tx.send(()).unwrap();
    worker.join().unwrap();
    let settled = close_attempt_services_with_recovery(
        &controller,
        &providers,
        root.path(),
        &binding.project_id,
        &binding.attempt_id,
        AttemptStopMode::Explicit,
        None,
        None,
        Some(&lifecycle),
        None,
    )
    .unwrap()
    .require_settled()
    .unwrap();
    assert_eq!(settled.len(), 1);
    assert!(resource_owner::run_settled(&scope.run_directory).unwrap());
    assert!(controller.snapshot(&binding.project_id).is_err());
}

#[test]
fn common_stop_closes_real_durable_owner_without_a_binding() {
    let root = tempfile::tempdir().unwrap();
    let (controller, providers, binding, scope) = fixture(root.path(), false);
    let _lease = controller
        .begin_stop_lifecycle(&binding.attempt_id)
        .unwrap();
    let outcome = close_attempt_services_admitted(
        &controller,
        &providers,
        root.path(),
        &binding.project_id,
        &binding.attempt_id,
        AttemptStopMode::Explicit,
        None,
    )
    .unwrap();
    assert!(
        outcome.pending.is_empty() && outcome.failures.is_empty() && outcome.settled.is_empty()
    );
    assert!(resource_owner::run_settled(&scope.run_directory).unwrap());
    assert!(
        controller
            .snapshot(&binding.project_id)
            .unwrap()
            .bindings_for_attempt(&binding.attempt_id)
            .is_empty()
    );
}

#[test]
fn bad_owner_does_not_prevent_other_real_owners_from_closing() {
    let root = tempfile::tempdir().unwrap();
    let (controller, providers, binding, scope) = fixture(root.path(), false);
    let bad = root
        .path()
        .join("attempts")
        .join(native_filesystem::run_component(&format!("{}::a-broken", binding.attempt_id.as_str())));
    std::fs::create_dir_all(&bad).unwrap();
    std::fs::write(bad.join("resource-owner.json"), b"{}").unwrap();
    let _lease = controller
        .begin_stop_lifecycle(&binding.attempt_id)
        .unwrap();
    assert!(
        close_attempt_services_admitted(
            &controller,
            &providers,
            root.path(),
            &binding.project_id,
            &binding.attempt_id,
            AttemptStopMode::Explicit,
            None
        )
        .is_err()
    );
    assert!(resource_owner::run_settled(&scope.run_directory).unwrap());
    assert_eq!(
        std::fs::read(bad.join("resource-owner.json")).unwrap(),
        b"{}"
    );
}

#[test]
fn real_inflight_gate_remains_pending_and_preserves_latest_capture() {
    let root = tempfile::tempdir().unwrap();
    let (controller, providers, binding, scope) = fixture(root.path(), true);
    let controller = Arc::new(controller);
    let instance = ServiceRuntimeRef::new(binding.attempt_id.clone(), binding.service_id.clone());
    let (entered_tx, entered_rx) = std::sync::mpsc::channel();
    let (release_tx, release_rx) = std::sync::mpsc::channel();
    let operation_controller = controller.clone();
    let operation_instance = instance.clone();
    let worker = std::thread::spawn(move || {
        operation_controller
            .with_instance_operation(&operation_instance, || {
                entered_tx.send(()).unwrap();
                release_rx.recv().unwrap();
                Ok(())
            })
            .unwrap()
    });
    entered_rx.recv_timeout(Duration::from_secs(5)).unwrap();
    let _lease = controller
        .begin_stop_lifecycle(&binding.attempt_id)
        .unwrap();
    let outcome = close_attempt_services_admitted(
        &controller,
        &providers,
        root.path(),
        &binding.project_id,
        &binding.attempt_id,
        AttemptStopMode::Explicit,
        None,
    )
    .unwrap();
    assert_eq!(outcome.pending, vec![instance.clone()]);
    assert!(outcome.settled.is_empty() && outcome.failures.is_empty());
    assert!(!resource_owner::run_settled(&scope.run_directory).unwrap());
    release_tx.send(()).unwrap();
    worker.join().unwrap();
    controller.update_store(&binding.project_id, |store| {
        store.register_capture(crate::preview_captures::test_capture(&binding,
            serde_json::from_value(serde_json::json!({"id":"capture-latest","route":"/","filePath":root.path().join("image.png"),"createdAtMs":1})).unwrap()))?;
        Ok(())
    }).unwrap();
    let settled = close_attempt_services_admitted(
        &controller,
        &providers,
        root.path(),
        &binding.project_id,
        &binding.attempt_id,
        AttemptStopMode::Explicit,
        None,
    )
    .unwrap()
    .require_settled()
    .unwrap();
    assert_eq!(settled.len(), 1);
    let captures = controller
        .snapshot(&binding.project_id)
        .unwrap()
        .captures_for_attempt(&binding.project_id, &binding.attempt_id);
    assert_eq!(captures.len(), 1);
    assert_eq!(captures[0].capture.id, "capture-latest");
}

#[expect(
    clippy::disallowed_methods,
    reason = "The test owns and joins the actual finite Preview producer and its existing SQLite receipt consumer"
)]
#[test]
fn real_preview_stop_children_are_admitted_before_effect_and_record_actual_results() {
    use crate::control_plane::{
        action_dispatch_tests::Fixture,
        domain_progress::{self, DomainProgress},
    };
    use sdable_core::action::{ActionKey, ActionStep};
    for refuse in [false, true] {
        let root = tempfile::tempdir().unwrap();
        let action_fixture = Fixture::new(vec![]);
        let mut receipt = action_fixture.begin_key(ActionKey::StopPreview).unwrap();
        let id = receipt.id().clone();
        let project = action_fixture.current(&id).project_id;
        let (controller, providers, binding, scope) =
            fixture_for_project(root.path(), true, Some(&project));
        let parent = format!("stop:{}", binding.service_id);
        receipt
            .dependency_plan(vec![
                ActionStep {
                    key: parent.clone(),
                    ..Default::default()
                },
                ActionStep {
                    key: "stop:tilt".into(),
                    ..Default::default()
                },
            ])
            .unwrap();
        let (producer, mut receiver) = domain_progress::channel();
        let path = root.path().to_owned();
        let worker_binding = binding.clone();
        let worker = std::thread::spawn(move || {
            let _lease = controller
                .begin_stop_lifecycle(&worker_binding.attempt_id)
                .unwrap();
            close_attempt_services_admitted(
                &controller,
                &providers,
                &path,
                &worker_binding.project_id,
                &worker_binding.attempt_id,
                AttemptStopMode::Explicit,
                Some(&producer),
            )
        });
        tauri::async_runtime::block_on(async {
            while let Some(event) = receiver.recv().await {
                match event {
                    DomainProgress::AdmitChildren {
                        parent_key,
                        steps,
                        accepted,
                    } => {
                        assert!(!resource_owner::run_settled(&scope.run_directory).unwrap());
                        let result = if refuse {
                            Err(ErrorInput::from("injected plan rejection"))
                        } else {
                            receipt.admit_children(&parent_key, steps)
                        };
                        let _ = accepted.send(result);
                    }
                    DomainProgress::Step {
                        key,
                        status,
                        detail,
                        diagnostic,
                        started_at_ms,
                        finished_at_ms,
                    } => {
                        receipt
                            .dependency_fact(
                                &key,
                                status,
                                detail,
                                diagnostic.as_ref(),
                                started_at_ms,
                                finished_at_ms,
                            )
                            .unwrap();
                    }
                }
            }
        });
        let outcome = worker.join().unwrap();
        if refuse {
            assert!(outcome.is_err());
            assert!(!resource_owner::run_settled(&scope.run_directory).unwrap());
            assert_eq!(action_fixture.current(&id).steps.len(), 2);
        } else {
            assert!(outcome.unwrap().require_settled().is_ok());
            assert!(resource_owner::run_settled(&scope.run_directory).unwrap());
            let stored = action_fixture.current(&id);
            for suffix in ["closeOwner", "recordBinding"] {
                let child = stored
                    .steps
                    .iter()
                    .find(|step| step.key == format!("{parent}/{suffix}"))
                    .unwrap();
                assert_eq!(child.parent_key.as_deref(), Some(parent.as_str()));
                assert_eq!(child.status, Step::Completed);
                assert!(child.started_at_ms.is_some() && child.finished_at_ms.is_some());
            }
        }
    }
}

#[test]
fn admitted_accept_stop_retains_real_owner_across_failure_and_retry() {
    let root = tempfile::tempdir().unwrap();
    let (controller, providers, binding, scope) = fixture(root.path(), true);
    controller.remove(&binding.project_id).unwrap();
    let lifecycle = crate::control_plane::project_handle::ProjectLifecycle::active_for_test();
    controller
        .register_with_lifecycle(
            &binding.project_id,
            root.path().join("project.sqlite3"),
            lifecycle.clone(),
        )
        .unwrap();
    let handle = crate::control_plane::project_handle::ProjectHandle::with_lifecycle(
        &binding.project_id,
        (),
        lifecycle.clone(),
    );
    let permit = handle.lock().unwrap().continuation().unwrap();
    let bad = root
        .path()
        .join("attempts")
        .join(native_filesystem::run_component(&format!("{}::broken", binding.attempt_id.as_str())));
    std::fs::create_dir_all(&bad).unwrap();
    std::fs::write(bad.join("resource-owner.json"), b"{}").unwrap();
    lifecycle.set("Quiescing");
    let _lease = controller
        .begin_stop_lifecycle(&binding.attempt_id)
        .unwrap();
    assert!(controller.snapshot(&binding.project_id).is_err());
    assert!(
        close_attempt_services_admitted(
            &controller,
            &providers,
            root.path(),
            &binding.project_id,
            &binding.attempt_id,
            AttemptStopMode::Explicit,
            None
        )
        .is_err()
    );
    assert!(
        close_attempt_services_with_continuation(
            &controller,
            &providers,
            root.path(),
            &binding.project_id,
            &binding.attempt_id,
            AttemptStopMode::Explicit,
            None,
            &permit
        )
        .is_err()
    );
    assert!(resource_owner::run_settled(&scope.run_directory).unwrap());
    std::fs::remove_dir_all(&bad).unwrap();
    close_attempt_services_with_continuation(
        &controller,
        &providers,
        root.path(),
        &binding.project_id,
        &binding.attempt_id,
        AttemptStopMode::Explicit,
        None,
        &permit,
    )
    .unwrap()
    .require_settled()
    .unwrap();
    assert!(resource_owner::run_settled(&scope.run_directory).unwrap());
    assert!(
        controller
            .snapshot_with_continuation(&binding.project_id, &permit)
            .is_ok()
    );
    permit.revoke();
    assert!(
        controller
            .snapshot_with_continuation(&binding.project_id, &permit)
            .is_err()
    );
}
