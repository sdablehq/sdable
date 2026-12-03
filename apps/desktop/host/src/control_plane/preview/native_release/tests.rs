#![cfg(test)]
use super::*;
use std::sync::atomic::AtomicUsize;

struct Fixture {
    controller: Arc<PreviewController>,
    release: Arc<NativeRelease>,
    target: crate::control_plane::preview_target::PreviewControlTarget,
    root: tempfile::TempDir,
}
impl Fixture {
    fn new() -> Self {
        Self::with_controller(Arc::new(PreviewController::new()))
    }
    fn with_controller(controller: Arc<PreviewController>) -> Self {
        Self::with_service(controller, None)
    }
    fn with_service(controller: Arc<PreviewController>, service: Option<&str>) -> Self {
        let root = tempfile::tempdir().unwrap();
        let mut binding = crate::preview_provider::tests::binding(root.path(), "native-release");
        if let Some(service) = service {
            binding.service_id = sdable_core::runtime::ServiceId::parse(service).unwrap();
        }
        let instance =
            ServiceRuntimeRef::new(binding.attempt_id.clone(), binding.service_id.clone());
        let lease_id = controller
            .acquire_activity(
                root.path(),
                &binding.project_id,
                &instance,
                PreviewConsumerKind::AgentCapture,
            )
            .unwrap();
        let release = Arc::new(NativeRelease {
            provider: crate::preview_provider::PreviewProviderRegistry::new(
                root.path().to_owned(),
                crate::application_configuration::test_preview_configuration(),
            ),
            node: PathBuf::from("fixture-node"),
            instance: instance.clone(),
            project: binding.project_id.clone(),
            lease_id: lease_id.clone(),
            requested: AtomicBool::new(false),
            running: AtomicBool::new(false),
            completed: AtomicBool::new(false),
            provider_released: AtomicBool::new(false),
            failure: Mutex::new(None),
            #[cfg(feature = "definition-command-test-support")]
            probe: None,
        });
        controller
            .activities
            .lock()
            .unwrap()
            .get_mut(&instance)
            .unwrap()
            .native_releases
            .insert(lease_id.clone(), Arc::clone(&release));
        let target =
            crate::control_plane::preview_target::PreviewControlTarget::new(binding, lease_id);
        Self {
            controller,
            release,
            target,
            root,
        }
    }
    fn pending(&self) -> bool {
        self.controller
            .native_releases(None)
            .unwrap()
            .iter()
            .any(|release| Arc::ptr_eq(release, &self.release))
    }
}

#[test]
fn stop_revokes_control_but_failed_or_panicked_release_keeps_original_owner_for_retry() {
    for panic in [false, true] {
        let fixture = Fixture::new();
        fixture
            .controller
            .validate_control(&fixture.target)
            .unwrap();
        let stop = fixture
            .controller
            .begin_stop_lifecycle(&fixture.release.instance.attempt_id)
            .unwrap();
        assert!(
            fixture
                .controller
                .validate_control(&fixture.target)
                .is_err()
        );
        assert!(fixture.release.requested());
        let permit = fixture.release.begin().unwrap();
        let original =
            ErrorScope::named("previewResourceManagementFailed").message("Provider release failed");
        let id = original.error_id().unwrap().to_owned();
        let result = fixture.release.run_with(|| {
            if panic {
                panic!("Provider release unwound");
            }
            Err(original.into())
        });
        let error = fixture
            .controller
            .settle_native_release_state(&fixture.release, result)
            .unwrap_err();
        if !panic {
            assert_eq!(error.error_id(), Some(id.as_str()));
        } else {
            assert_eq!(
                error.code,
                ErrorScope::named("hostTaskPanicked").descriptor().code
            );
        }
        assert_eq!(
            fixture
                .release
                .failure
                .lock()
                .unwrap()
                .as_ref()
                .unwrap()
                .error_id(),
            error.error_id()
        );
        assert!(fixture.pending());
        assert!(!fixture.release.provider_released.load(Ordering::Acquire));
        drop(permit);
        drop(stop);
        assert!(
            fixture
                .controller
                .acquire_activity(
                    fixture.root.path(),
                    &fixture.release.project,
                    &fixture.release.instance,
                    PreviewConsumerKind::AgentCapture
                )
                .is_err()
        );
        let permit = fixture.release.begin().unwrap();
        fixture
            .controller
            .settle_native_release_state(&fixture.release, fixture.release.run_with(|| Ok(())))
            .unwrap();
        drop(permit);
        assert!(!fixture.pending());
        assert!(fixture.release.completed.load(Ordering::Acquire));
        assert!(
            fixture
                .controller
                .acquire_activity(
                    fixture.root.path(),
                    &fixture.release.project,
                    &fixture.release.instance,
                    PreviewConsumerKind::AgentCapture
                )
                .is_ok()
        );
    }
}

#[test]
fn provider_success_is_not_replayed_after_owner_settlement_failure() {
    let fixture = Fixture::new();
    let calls = AtomicUsize::new(0);
    let permit = fixture.release.begin().unwrap();
    let result = fixture.release.run_with(|| {
        calls.fetch_add(1, Ordering::AcqRel);
        Ok(())
    });
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let _locked = fixture.controller.activities.lock().unwrap();
        panic!("owner settlement unavailable");
    }));
    let error = fixture
        .controller
        .settle_native_release_state(&fixture.release, result)
        .unwrap_err();
    assert!(error.technical_detail.contains("activity lock"));
    assert!(!fixture.release.completed.load(Ordering::Acquire));
    drop(permit);
    fixture.controller.activities.clear_poison();
    assert!(fixture.pending());
    let permit = fixture.release.begin().unwrap();
    let result = fixture.release.run_with(|| {
        calls.fetch_add(1, Ordering::AcqRel);
        Ok(())
    });
    fixture
        .controller
        .settle_native_release_state(&fixture.release, result)
        .unwrap();
    drop(permit);
    assert_eq!(calls.load(Ordering::Acquire), 1);
    assert!(!fixture.pending());
}

#[test]
fn unavailable_receiver_retains_original_lease_and_returns_permit_for_explicit_retry() {
    let fixture = Fixture::new();
    fixture.release.request();
    let called = Arc::new(AtomicUsize::new(0));
    let calls = Arc::clone(&called);
    let refusal = ErrorScope::named("hostTaskAdmissionFailed")
        .message("App task result receiver is not installed");
    let id = refusal.error_id().unwrap().to_owned();
    let error = submit_native_release(
        Arc::clone(&fixture.release),
        Err(refusal),
        move || {
            calls.fetch_add(1, Ordering::AcqRel);
            Ok(())
        },
        |_| async { panic!("refused settlement must never execute") },
    )
    .unwrap_err();
    assert_eq!(error.error_id(), Some(id.as_str()));
    assert_eq!(called.load(Ordering::Acquire), 0);
    assert!(fixture.pending());
    assert!(!fixture.release.running.load(Ordering::Acquire));
    assert!(
        fixture
            .controller
            .validate_control(&fixture.target)
            .is_err()
    );
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .unwrap();
    let owner = Arc::new(task_supervisor::TaskSupervisor::new(
        runtime.handle().clone(),
        || {},
        |_| {},
    ));
    let worker = Arc::clone(&fixture.release);
    let settlement = Arc::clone(&fixture.release);
    let controller = Arc::clone(&fixture.controller);
    let calls = Arc::clone(&called);
    submit_native_release(
        Arc::clone(&fixture.release),
        Ok(Arc::clone(&owner)),
        move || {
            worker.run_with(|| {
                calls.fetch_add(1, Ordering::AcqRel);
                Ok(())
            })
        },
        move |result| async move {
            controller
                .settle_native_release_state(&settlement, result)
                .map(|_| ())
        },
    )
    .unwrap();
    runtime
        .block_on(owner.finish_all(Duration::from_secs(2)))
        .unwrap();
    assert_eq!(called.load(Ordering::Acquire), 1);
    assert!(!fixture.pending());
    assert!(!fixture.release.running.load(Ordering::Acquire));
}

#[test]
fn native_close_report_retains_pending_and_original_failure_until_owner_settles() {
    let fixture = Fixture::new();
    let source = ErrorScope::named("previewResourceManagementFailed").message("release failed");
    let id = source.error_id().unwrap().to_owned();
    fixture.release.record(source);
    let observation = NativeReleaseObservation {
        releases: vec![Arc::clone(&fixture.release)],
        failures: Vec::new(),
        progress: None,
    };
    let report = tauri::async_runtime::block_on(observation.wait_settled(Instant::now()));
    assert!(!report.pending.is_empty());
    assert_eq!(
        ErrorScope::named("resolve_app_exit")
            .capture(report.failures[0].error.clone())
            .error_id(),
        Some(id.as_str())
    );
    assert!(fixture.pending());
    let permit = fixture.release.begin().unwrap();
    let result = fixture.release.run_with(|| Ok(()));
    fixture
        .controller
        .settle_native_release_state(&fixture.release, result)
        .unwrap();
    drop(permit);
    let settled = NativeReleaseObservation {
        releases: vec![Arc::clone(&fixture.release)],
        failures: Vec::new(),
        progress: None,
    };
    assert!(tauri::async_runtime::block_on(settled.wait_settled(Instant::now())).settled());
}

#[test]
fn late_exit_batch_cannot_capture_a_native_lease_created_after_return() {
    let exit = crate::control_plane::exit::ExitCoordinator::default();
    let request = exit.review_exit().unwrap().0.unwrap();
    let round = exit
        .begin_owner_progress(&request.request_id)
        .unwrap()
        .unwrap();
    let controller = Arc::new(PreviewController::new());
    let late_batch = async {
        exit.with_owner_round(&request.request_id, round, || {
            controller.request_native_release_snapshot(None)
        })
    };
    exit.fail_with_report(&["return boundary".into()], &[], &[]).unwrap();
    assert!(exit.cancel(&request.request_id));
    let fixture = exit
        .admit(|| Ok(Fixture::with_controller(Arc::clone(&controller))))
        .unwrap();
    let new_request = exit.review_exit().unwrap().0.unwrap();
    exit.begin_owner_progress(&new_request.request_id).unwrap();
    assert!(
        tauri::async_runtime::block_on(late_batch)
            .unwrap()
            .is_none()
    );
    assert!(!fixture.release.requested());
    assert!(fixture.pending());
}

#[test]
fn native_mixed_failures_reach_attempt_consumer_with_original_service_scope() {
    use crate::control_plane::preview::stopping::AttemptStopOutcome;
    for phase in ["admission", "provider", "save"] {
        let controller = Arc::new(PreviewController::new());
        let a = Fixture::with_service(Arc::clone(&controller), Some("failed-a"));
        let b = Fixture::with_service(Arc::clone(&controller), Some("healthy-b"));
        let mut source =
            ErrorScope::named("previewResourceManagementFailed").message("A release failed");
        let handling = ErrorScope::named("errorHandlingFailed").message("A cleanup detail");
        let handling_id = handling.error_id().unwrap().to_owned();
        source.handling_failed(handling);
        let mut initial = Vec::new();
        let actual = if phase == "admission" {
            let error = submit_native_release(
                Arc::clone(&a.release),
                Err(source),
                || panic!("refused worker cannot execute"),
                |_| async { panic!("refused settlement cannot execute") },
            )
            .unwrap_err();
            initial.push(a.release.close_failure(error.clone().into()));
            error
        } else {
            let permit = a.release.begin().unwrap();
            let result = a.release.run_with(|| {
                if phase == "provider" {
                    Err(source.into())
                } else {
                    Ok(())
                }
            });
            if phase == "save" {
                let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    let _held = controller.activities.lock().unwrap();
                    panic!("injected required save failure");
                }));
            }
            let error = controller
                .settle_native_release_state(&a.release, result)
                .unwrap_err();
            controller.activities.clear_poison();
            drop(permit);
            error
        };
        let error_id = actual.error_id().unwrap().to_owned();
        let permit = b.release.begin().unwrap();
        let result = b.release.run_with(|| Ok(()));
        controller
            .settle_native_release_state(&b.release, result)
            .unwrap();
        drop(permit);
        let observation = NativeReleaseObservation {
            releases: vec![Arc::clone(&a.release), Arc::clone(&b.release)],
            failures: initial,
            progress: None,
        };
        let mut report = tauri::async_runtime::block_on(observation.wait_settled(Instant::now()));
        assert_eq!(
            report.failures.len(),
            1,
            "one original failure must not be multiplied"
        );
        assert_eq!(
            report.failures[0]
                .resource
                .as_ref()
                .unwrap()
                .service
                .as_deref(),
            Some("failed-a")
        );
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _held = controller.activities.lock().unwrap();
            panic!("injected overall inspection failure");
        }));
        let whole = controller
            .request_native_release_snapshot(None)
            .unwrap_err();
        controller.activities.clear_poison();
        let whole_id = ErrorScope::named("previewResourceManagementFailed")
            .capture(whole.clone())
            .error_id()
            .unwrap()
            .to_owned();
        report
            .failures
            .extend(crate::control_plane::shutdown::CloseReport::failed(whole).failures);
        let mut a_binding =
            crate::preview_provider::tests::binding(a.root.path(), "native-release");
        a_binding.service_id = a.release.instance.service_id.clone();
        let mut b_binding =
            crate::preview_provider::tests::binding(b.root.path(), "native-release");
        b_binding.service_id = b.release.instance.service_id.clone();
        let outcome = AttemptStopOutcome {
            settled: vec![a_binding, b_binding],
            ..Default::default()
        }
        .merge_native_report(
            &a.release.project,
            &a.release.instance.attempt_id,
            report,
            vec![a.release.instance.clone()],
        );
        assert_eq!(outcome.pending, vec![a.release.instance.clone()]);
        assert_eq!(outcome.failures.len(), 1);
        assert_eq!(outcome.failures[0].0, a.release.instance);
        let retained = ErrorScope::named("previewResourceManagementFailed")
            .capture(outcome.failures[0].1.clone());
        assert_eq!(retained.error_id(), Some(error_id.as_str()));
        if phase != "save" {
            assert_eq!(
                retained.diagnostic_data()["handlingErrors"][0]["data"]["errorId"],
                handling_id
            );
        }
        assert_eq!(outcome.settled.len(), 1);
        assert_eq!(outcome.settled[0].service_id, b.release.instance.service_id);
        assert_eq!(outcome.unscoped_failures.len(), 1);
        assert_eq!(
            ErrorScope::named("previewResourceManagementFailed")
                .capture(outcome.unscoped_failures[0].clone())
                .error_id(),
            Some(whole_id.as_str())
        );
        let rejected = ErrorScope::named("previewResourceManagementFailed")
            .capture(outcome.require_settled().unwrap_err());
        let diagnostic = rejected.diagnostic_data().to_string();
        assert_eq!(rejected.error_id(), Some(error_id.as_str()));
        assert!(diagnostic.contains(&whole_id));
        if phase != "save" {
            assert!(diagnostic.contains(&handling_id));
        }
    }
}
