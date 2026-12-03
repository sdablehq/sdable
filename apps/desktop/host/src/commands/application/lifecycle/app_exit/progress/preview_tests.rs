#![cfg(test)]
use super::*;
use crate::{
    commands::{
        app_exit::OwnerCloseResult,
        project_execution_stop::{preview_progress::PreviewProgress, progress::ProjectProgress},
    },
    control_plane::{
        create_test_project_file,
        preview::{
            PreviewController,
            stopping::{self, AttemptStopMode},
        },
    },
    preview_provider::PreviewProviderRegistry,
    resource_owner,
};
use sdable_core::{
    authority::{AttemptRecord, AttemptState},
    runtime::{RuntimeStore, ServiceRuntimeState},
    runtime_instance::ServiceRuntimeRef,
};
use std::collections::BTreeMap;

fn progress() -> ShutdownProgress {
    let coordinator = Arc::new(ExitCoordinator::default());
    let request = coordinator.review_exit().unwrap().0.unwrap();
    let round = coordinator
        .begin_owner_progress(&request.request_id)
        .unwrap()
        .unwrap();
    ShutdownProgress {
        coordinator,
        request_id: request.request_id,
        round,
        publish: Arc::new(|_| {}),
    }
}

#[test]
fn actual_preview_producer_projects_success_failure_pending_and_empty_scope() {
    for scene in [
        "success",
        "failure",
        "pending",
        "empty",
        "unavailable",
        "tiltFailure",
        "generationConflict",
    ] {
        let root = tempfile::tempdir().unwrap();
        let mut binding = crate::preview_provider::tests::binding(root.path(), scene);
        binding.attempt_id = sdable_core::authority::AttemptId::from(format!("test:{scene}"));
        binding.state = ServiceRuntimeState::Ready;
        let attempt = AttemptRecord {
            id: binding.attempt_id.clone(),
            project_id: binding.project_id.clone(),
            change_id: binding.change_id.clone(),
            target_ref: "test".into(),
            workspace_id: None,
            legacy_worktree_path: None,
            legacy_allocation_receipt_id: None,
            state: AttemptState::Bound,
        };
        let mut store = RuntimeStore::default();
        if scene != "empty" && scene != "tiltFailure" {
            store.put_binding(binding.clone());
        }
        let database = root.path().join("project.sqlite3");
        create_test_project_file(&database, &binding.project_id, store);
        let controller = Arc::new(PreviewController::new());
        if scene != "unavailable" {
            controller.register(&binding.project_id, database).unwrap();
        }
        let providers = PreviewProviderRegistry::new(
            root.path().into(),
            crate::application_configuration::test_preview_configuration(),
        );
        let mut scope = crate::service_bundle::resource_scope(root.path(), &binding);
        if scene == "generationConflict" {
            scope.runtime_revision += 1;
        }
        if scene != "empty" && scene != "tiltFailure" {
            resource_owner::prepare(scope.clone()).unwrap();
        }
        if scene == "failure" {
            std::fs::write(&scope.record_path, b"{partial").unwrap();
        }
        if scene == "tiltFailure" {
            let owner = root
                .path()
                .join("tilt")
                .join(crate::workspace_tilt::attempt_scope(
                    &binding.project_id,
                    &attempt.id,
                ))
                .join("owner.json");
            std::fs::create_dir_all(owner.parent().unwrap()).unwrap();
            std::fs::write(owner, b"{partial").unwrap();
        }
        let progress = progress();
        let project = binding.project_id.as_str();
        let parent = progress.owner_with_detail(
            format!("project:{project}"),
            "停止「测试项目」中的工作".into(),
            Some(format!("项目 ID：{project}")),
        );
        parent.started();
        let mut project_progress = ProjectProgress::new(Some(progress.project_steps(project)));
        project_progress
            .begin("previewScope", "核查项目 Preview 关闭范围", None)
            .completed("已读取实际范围".into());
        let preview = PreviewProgress::new(
            project_progress.observer().unwrap(),
            &attempt,
            Some("测试变更".into()),
            BTreeMap::from([(binding.service_id.as_str().into(), "测试服务".into())]),
        );
        let (release, wait) = std::sync::mpsc::channel();
        let worker = if scene == "pending" {
            let (ready, entered) = std::sync::mpsc::channel();
            let controller = Arc::clone(&controller);
            let instance = ServiceRuntimeRef::new(attempt.id.clone(), binding.service_id.clone());
            let worker = std::thread::spawn(move || {
                controller
                    .with_instance_operation(&instance, || {
                        ready.send(()).unwrap();
                        wait.recv().unwrap();
                        Ok(())
                    })
                    .unwrap();
            });
            entered
                .recv_timeout(std::time::Duration::from_secs(2))
                .unwrap();
            Some(worker)
        } else {
            None
        };
        let observer = preview.observer();
        let lease = controller.begin_stop_lifecycle(&attempt.id).unwrap();
        let result = stopping::close_attempt_services_observed(
            &controller,
            &providers,
            root.path(),
            &binding.project_id,
            &attempt.id,
            AttemptStopMode::Exit { force: false },
            None,
            Some(observer.as_ref()),
        );
        let discovered_failure = result
            .as_ref()
            .ok()
            .and_then(|outcome| outcome.failures.first())
            .map(|(_, error)| crate::response::diagnostic("stop_project_execution", error.clone()));
        preview.returned(&result);
        let report =
            OwnerCloseResult::Preview(binding.project_id.clone(), attempt.id.clone(), result)
                .report();
        let expected_parent = if !report.failures.is_empty() {
            ActionStepStatus::Failed
        } else if !report.pending.is_empty() {
            ActionStepStatus::Pending
        } else {
            ActionStepStatus::Completed
        };
        parent.returned(&Ok(report));
        let snapshot = progress.coordinator.request().unwrap().unwrap();
        assert_eq!(snapshot.steps[0].status, expected_parent, "{scene}");
        let resource_steps = snapshot
            .steps
            .iter()
            .filter(|step| step.key.starts_with(&format!("project:{project}/preview:")))
            .collect::<Vec<_>>();
        if scene == "empty" || scene == "tiltFailure" {
            assert_eq!(resource_steps.len(), 2);
            let scope = resource_steps
                .iter()
                .find(|step| step.key.ends_with("/scope"))
                .unwrap();
            assert_eq!(scope.label.as_deref(), Some("核查 Preview 资源与停止结果"));
            let tilt = resource_steps
                .iter()
                .find(|step| step.key.ends_with("/stop:tilt"))
                .unwrap();
            assert!(tilt.key.ends_with("/stop:tilt"));
            assert_eq!(tilt.label.as_deref(), Some("核查并收尾 Preview 控制进程"));
            assert!(tilt.detail.as_ref().unwrap().contains("控制进程：Tilt"));
            assert!(!tilt.detail.as_ref().unwrap().contains("Service "));
            assert!(tilt.started_at_ms.is_some() && tilt.finished_at_ms.is_some());
            if scene == "empty" {
                assert_eq!(tilt.status, ActionStepStatus::Completed);
                assert!(tilt.diagnostic.is_none());
            } else {
                assert_eq!(tilt.status, ActionStepStatus::Failed);
                assert_eq!(
                    tilt.diagnostic.as_ref().unwrap()["data"]["errorId"],
                    snapshot.steps[0].diagnostic.as_ref().unwrap()["data"]["errorId"]
                );
            }
        } else if scene == "generationConflict" {
            assert_eq!(expected_parent, ActionStepStatus::Failed);
            let checked = resource_steps
                .iter()
                .find(|step| step.key.contains("/check:"))
                .unwrap();
            assert_eq!(checked.status, ActionStepStatus::Failed);
            assert!(checked.label.as_ref().unwrap().starts_with("核查"));
            assert!(
                checked
                    .detail
                    .as_ref()
                    .unwrap()
                    .contains(binding.service_id.as_str())
            );
            assert!(checked.started_at_ms.is_none());
            assert!(checked.finished_at_ms.is_some());
            assert_eq!(
                checked.diagnostic.as_ref().unwrap()["data"]["errorId"],
                discovered_failure.as_ref().unwrap()["data"]["errorId"]
            );
            assert_eq!(
                snapshot.steps[0].diagnostic.as_ref().unwrap()["data"]["errorId"],
                discovered_failure.as_ref().unwrap()["data"]["errorId"]
            );
            assert!(
                !resource_steps
                    .iter()
                    .any(|step| step.key.contains(&format!("/stop:{}", binding.service_id)))
            );
            assert!(!resource_owner::run_settled(&scope.run_directory).unwrap());
        } else if scene == "unavailable" {
            assert_eq!(resource_steps.len(), 1);
            assert_eq!(resource_steps[0].status, ActionStepStatus::Failed);
            assert!(resource_steps[0].started_at_ms.is_some());
            assert!(resource_steps[0].finished_at_ms.is_some());
            assert_eq!(
                resource_steps[0].diagnostic.as_ref().unwrap()["data"]["errorId"],
                snapshot.steps[0].diagnostic.as_ref().unwrap()["data"]["errorId"]
            );
        } else {
            assert!(!resource_steps.is_empty());
            assert!(resource_steps.iter().all(|step| {
                step.detail
                    .as_ref()
                    .unwrap()
                    .contains(attempt.change_id.as_str())
            }));
            assert!(
                resource_steps
                    .iter()
                    .filter(
                        |step| !step.key.ends_with("/stop:tilt") && !step.key.ends_with("/scope")
                    )
                    .all(|step| {
                        step.detail
                            .as_ref()
                            .unwrap()
                            .contains(binding.service_id.as_str())
                    })
            );
            if scene == "success" {
                assert!(
                    resource_steps
                        .iter()
                        .all(|step| step.status == ActionStepStatus::Completed)
                );
                assert!(
                    resource_steps
                        .iter()
                        .all(|step| step.started_at_ms.is_some() && step.finished_at_ms.is_some())
                );
                assert!(resource_owner::run_settled(&scope.run_directory).unwrap());
            } else if scene == "pending" {
                assert!(
                    resource_steps
                        .iter()
                        .any(|step| step.status == ActionStepStatus::Pending
                            && step.finished_at_ms.is_some())
                );
                assert!(!resource_owner::run_settled(&scope.run_directory).unwrap());
                let tilt = resource_steps
                    .iter()
                    .find(|step| step.key.ends_with("/stop:tilt"))
                    .unwrap();
                assert_eq!(tilt.status, ActionStepStatus::Pending);
                assert!(tilt.diagnostic.is_none());
                assert!(tilt.started_at_ms.is_some() && tilt.finished_at_ms.is_some());
                assert!(tilt.detail.as_ref().unwrap().contains("本次尚未确认"));
            } else {
                assert!(resource_steps.iter().any(
                    |step| step.status == ActionStepStatus::Failed && step.diagnostic.is_some()
                ));
                assert!(snapshot.steps[0].diagnostic.is_some());
            }
        }
        assert!(resource_steps.iter().all(|step| step.depends_on.is_none()));
        assert_eq!(
            progress.coordinator.request().unwrap().unwrap().steps,
            snapshot.steps
        );
        progress
            .coordinator
            .await_decision(
                &progress.request_id,
                super::super::AppExitRequest::empty(
                    crate::control_plane::exit::AppExitPhase::AwaitingDecision,
                ),
                vec![],
            )
            .unwrap();
        progress.coordinator.retry(&progress.request_id).unwrap();
        progress
            .coordinator
            .begin_owner_progress(&progress.request_id)
            .unwrap();
        preview.returned(&Ok(Default::default()));
        assert!(
            progress
                .coordinator
                .request()
                .unwrap()
                .unwrap()
                .steps
                .is_empty()
        );
        if let Some(worker) = worker {
            release.send(()).unwrap();
            worker.join().unwrap();
        }
        drop(lease);
    }
}

#[test]
fn sequential_real_attempts_keep_unknown_relationships_and_independent_observations() {
    let root = tempfile::tempdir().unwrap();
    let progress = progress();
    let mut bindings = ["first", "second"].map(|name| {
        let mut binding = crate::preview_provider::tests::binding(root.path(), name);
        binding.attempt_id = sdable_core::authority::AttemptId::from(format!("test:{name}"));
        binding.state = ServiceRuntimeState::Ready;
        binding
    });
    let project = bindings[0].project_id.clone();
    let mut store = RuntimeStore::default();
    for binding in &bindings {
        store.put_binding(binding.clone());
    }
    let database = root.path().join("project.sqlite3");
    create_test_project_file(&database, &project, store);
    let controller = Arc::new(PreviewController::new());
    controller.register(&project, database).unwrap();
    let providers = PreviewProviderRegistry::new(
        root.path().into(),
        crate::application_configuration::test_preview_configuration(),
    );
    let scopes = bindings
        .each_ref()
        .map(|binding| crate::service_bundle::resource_scope(root.path(), binding));
    for scope in &scopes {
        resource_owner::prepare(scope.clone()).unwrap();
    }
    let parent = progress.owner_with_detail(
        format!("project:{}", project.as_str()),
        "停止「多 Attempt 项目」中的工作".into(),
        Some(format!("项目 ID：{}", project.as_str())),
    );
    parent.started();
    let mut project_progress = ProjectProgress::new(Some(progress.project_steps(project.as_str())));
    project_progress
        .begin("previewScope", "核查项目 Preview 关闭范围", None)
        .completed("实际范围包含两个 Attempt".into());
    let (ready, entered) = std::sync::mpsc::channel();
    let (release, wait) = std::sync::mpsc::channel();
    let worker_controller = Arc::clone(&controller);
    let instance = ServiceRuntimeRef::new(
        bindings[0].attempt_id.clone(),
        bindings[0].service_id.clone(),
    );
    let worker = std::thread::spawn(move || {
        worker_controller
            .with_instance_operation(&instance, || {
                ready.send(()).unwrap();
                wait.recv().unwrap();
                Ok(())
            })
            .unwrap();
    });
    entered
        .recv_timeout(std::time::Duration::from_secs(2))
        .unwrap();
    let mut old_observers = Vec::new();
    let mut total = CloseReport::default();
    for binding in &mut bindings {
        let attempt = AttemptRecord {
            id: binding.attempt_id.clone(),
            project_id: project.clone(),
            change_id: binding.change_id.clone(),
            target_ref: "test".into(),
            workspace_id: None,
            legacy_worktree_path: None,
            legacy_allocation_receipt_id: None,
            state: AttemptState::Bound,
        };
        let preview = PreviewProgress::new(
            project_progress.observer().unwrap(),
            &attempt,
            Some("真实生产者测试变更".into()),
            BTreeMap::from([(binding.service_id.as_str().into(), "测试服务".into())]),
        );
        let observer = preview.observer();
        let _lease = controller.begin_stop_lifecycle(&attempt.id).unwrap();
        let result = stopping::close_attempt_services_observed(
            &controller,
            &providers,
            root.path(),
            &project,
            &attempt.id,
            AttemptStopMode::Exit { force: false },
            None,
            Some(observer.as_ref()),
        );
        preview.returned(&result);
        let report = OwnerCloseResult::Preview(project.clone(), attempt.id, result).report();
        total.pending.extend(report.pending);
        total.failures.extend(report.failures);
        old_observers.push(preview);
    }
    parent.returned(&Ok(total));
    release.send(()).unwrap();
    worker.join().unwrap();
    let snapshot = progress.coordinator.request().unwrap().unwrap();
    println!(
        "SDABLE_MULTI_ATTEMPT_EXIT_SNAPSHOT_JSON={}",
        serde_json::to_string(&snapshot.steps).unwrap()
    );
    assert_eq!(snapshot.steps[0].status, ActionStepStatus::Pending);
    for (index, binding) in bindings.iter().enumerate() {
        let prefix = format!(
            "project:{}/preview:{}",
            project.as_str(),
            binding.attempt_id.as_str()
        );
        let steps = snapshot
            .steps
            .iter()
            .filter(|step| step.key.starts_with(&prefix))
            .collect::<Vec<_>>();
        assert!(!steps.is_empty());
        assert!(steps.iter().all(|step| step.depends_on.is_none()));
        assert!(
            steps
                .iter()
                .all(|step| step.started_at_ms.is_some() && step.finished_at_ms.is_some())
        );
        let scope = steps
            .iter()
            .find(|step| step.key.ends_with("/scope"))
            .unwrap();
        let service = steps
            .iter()
            .find(|step| step.key.ends_with(&format!("/stop:{}", binding.service_id)))
            .unwrap();
        let expected = if index == 0 {
            ActionStepStatus::Pending
        } else {
            ActionStepStatus::Completed
        };
        assert_eq!(scope.status, expected);
        assert_eq!(service.status, expected);
    }
    assert!(!resource_owner::run_settled(&scopes[0].run_directory).unwrap());
    assert!(resource_owner::run_settled(&scopes[1].run_directory).unwrap());
    assert_eq!(
        progress.coordinator.request().unwrap().unwrap().steps,
        snapshot.steps
    );
    progress
        .coordinator
        .await_decision(
            &progress.request_id,
            super::super::AppExitRequest::empty(
                crate::control_plane::exit::AppExitPhase::AwaitingDecision,
            ),
            vec![],
        )
        .unwrap();
    progress.coordinator.retry(&progress.request_id).unwrap();
    progress
        .coordinator
        .begin_owner_progress(&progress.request_id)
        .unwrap();
    let current = progress.coordinator.request().unwrap().unwrap();
    for preview in old_observers {
        preview.returned(&Ok(Default::default()));
    }
    let after = progress.coordinator.request().unwrap().unwrap();
    assert_eq!(after.revision, current.revision);
    assert!(after.steps.is_empty());
}

#[test]
fn unscoped_and_preproducer_errors_keep_their_original_failure_without_start_invention() {
    for early in [false, true] {
        let progress = progress();
        let project_progress = ProjectProgress::new(Some(progress.project_steps("p")));
        let attempt = AttemptRecord {
            id: "test:early".to_string().into(),
            project_id: "p".to_string().into(),
            change_id: "c".to_string().into(),
            target_ref: "test".into(),
            workspace_id: None,
            legacy_worktree_path: None,
            legacy_allocation_receipt_id: None,
            state: AttemptState::Bound,
        };
        let preview = PreviewProgress::new(
            project_progress.observer().unwrap(),
            &attempt,
            None,
            BTreeMap::new(),
        );
        let error = sdable_core::error::ErrorScope::named("stop_change_execution")
            .message("owner result unavailable");
        let id = error.error_id().unwrap().to_owned();
        let result = if early {
            Err(error.into())
        } else {
            Ok(crate::commands::attempt_runtime_stop::AttemptStopOutcome {
                unscoped_failures: vec![error.into()],
                ..Default::default()
            })
        };
        preview.returned(&result);
        let snapshot = progress.coordinator.request().unwrap().unwrap();
        assert_eq!(snapshot.steps.len(), 1);
        let failed = &snapshot.steps[0];
        assert_eq!(failed.status, ActionStepStatus::Failed);
        assert!(failed.started_at_ms.is_none());
        assert!(failed.finished_at_ms.is_some());
        assert_eq!(failed.diagnostic.as_ref().unwrap()["data"]["errorId"], id);
        assert!(!failed.key.contains("/stop:"));
        assert!(failed.depends_on.is_none());
    }
}
