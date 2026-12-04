#![cfg(feature = "definition-command-test-support")]
use super::*;
use crate::commands::{
    attempt_runtime_stop,
    project_execution_stop::{preview_progress::PreviewProgress, progress::ProjectProgress},
};
use crate::control_plane::{
    preview::stopping::{AttemptStopMode, AttemptStopOutcome},
    task_supervisor::TaskSupervisor,
};
use sdable_core::{
    authority::{AttemptRecord, AttemptState},
    error::ErrorScope,
    runtime::ServiceId,
    runtime_instance::ServiceRuntimeRef,
};
use serde_json::json;
use std::{
    collections::BTreeMap,
    future::Future,
    pin::Pin,
    time::{Duration, Instant},
};

fn frame(
    app: &tauri::AppHandle,
    project: &crate::ProjectId,
    attempt: &AttemptRecord,
) -> (ShutdownProgress, OwnerProgress, PreviewProgress) {
    let coordinator = app.state::<Arc<ExitCoordinator>>();
    let request = coordinator
        .request()
        .unwrap()
        .unwrap_or_else(|| coordinator.review_exit().unwrap().0.unwrap());
    let progress = ShutdownProgress::for_request(app, &request.request_id).unwrap();
    let parent = progress.owner_with_detail(
        format!("project:{}", project.as_str()),
        "停止「原生释放探针项目」中的工作".into(),
        Some(format!("项目 ID：{}", project.as_str())),
    );
    parent.started();
    let mut project_progress = ProjectProgress::new(Some(progress.project_steps(project.as_str())));
    project_progress
        .begin("previewScope", "核查项目 Preview 关闭范围", None)
        .completed("原项目运行存储已读取".into());
    let preview = PreviewProgress::new(
        project_progress.observer().unwrap(),
        attempt,
        Some("原生释放入口探针".into()),
        BTreeMap::from([("native-view".into(), "探针原生视图".into())]),
    );
    (progress, parent, preview)
}

async fn tick<F: Future>(
    future: &mut Pin<Box<F>>,
    owner: &Arc<TaskSupervisor>,
) -> Option<F::Output> {
    tokio::select! {
        result = future.as_mut() => Some(result),
        _ = tokio::time::sleep(Duration::from_millis(10)) => { owner.poll(); None }
    }
}
async fn finish<F: Future>(future: &mut Pin<Box<F>>, owner: &Arc<TaskSupervisor>) -> F::Output {
    let deadline = Instant::now() + Duration::from_secs(45);
    loop {
        if let Some(result) = tick(future, owner).await {
            return result;
        }
        assert!(
            Instant::now() < deadline,
            "original Attempt stop did not return within probe bound"
        );
    }
}
fn native_step(progress: &ShutdownProgress) -> Option<ActionStep> {
    progress
        .coordinator
        .request()
        .unwrap()
        .unwrap()
        .steps
        .into_iter()
        .find(|step| step.key.contains("/nativeRelease:"))
}
fn next_round(progress: &ShutdownProgress) {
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
}

async fn scenario(app: &tauri::AppHandle, project: &crate::ProjectId, scene: &str) {
    let state = app.state::<crate::RegistryState>();
    let runtime = state.project_preview_runtime(project).unwrap();
    let attempt = AttemptRecord {
        id: format!("test:native-observation-{scene}").into(),
        project_id: project.clone(),
        change_id: format!("change:probe-{scene}").into(),
        target_ref: "probe".into(),
        workspace_id: None,
        legacy_worktree_path: None,
        legacy_allocation_receipt_id: None,
        state: AttemptState::Bound,
    };
    let instance =
        ServiceRuntimeRef::new(attempt.id.clone(), ServiceId::parse("native-view").unwrap());
    let injected = (scene != "empty").then(|| {
        state.runtime.native_release_probe(
            &runtime,
            project,
            &instance,
            state.project_preview_providers(project).unwrap(),
        )
    });
    let effect_error = ErrorScope::named("previewResourceManagementFailed")
        .message("injected original Provider release error");
    let effect_error_id = effect_error.error_id().unwrap().to_owned();
    let (ready, mut release) = match &injected {
        Some(injected) => {
            let (ready, release) = injected.arm(
                if scene == "failure" {
                    Err(effect_error.into())
                } else {
                    Ok(())
                },
                scene == "settlement",
            );
            (Some(ready), Some(release))
        }
        None => (None, None),
    };
    if scene == "laterFailure" {
        let path = runtime
            .join("attempts")
            .join(format!("{}::other-service", attempt.id.as_str()));
        std::fs::create_dir_all(&path).unwrap();
        std::fs::write(path.join("resource-owner.json"), b"{partial").unwrap();
    }
    let (progress, parent, preview) = frame(app, project, &attempt);
    let owner = crate::control_plane::task_supervisor::supervisor(app).unwrap();
    let mut stop = Box::pin(attempt_runtime_stop::stop_attempt_services_observed(
        &state,
        project,
        &attempt.id,
        AttemptStopMode::Exit { force: false },
        Some(preview.observer()),
    ));
    if let Some(ready) = ready {
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            assert!(
                tick(&mut stop, &owner).await.is_none(),
                "entrance returned while original release was held"
            );
            if ready.try_recv().is_ok() {
                break;
            }
            assert!(
                Instant::now() < deadline,
                "original release worker was not reached"
            );
        }
        let active =
            native_step(&progress).expect("missing Native phase before release was allowed");
        assert_eq!(active.status, ActionStepStatus::Active);
        assert!(active.started_at_ms.is_some() && active.finished_at_ms.is_none());
        assert!(
            active
                .detail
                .as_ref()
                .unwrap()
                .contains(injected.as_ref().unwrap().lease_id())
        );
        assert!(active.detail.as_ref().unwrap().contains(project.as_str()));
        assert!(
            active
                .detail
                .as_ref()
                .unwrap()
                .contains(attempt.id.as_str())
        );
        assert!(
            active
                .detail
                .as_ref()
                .unwrap()
                .contains("用时范围：本轮等待与核查")
        );
        assert!(active.label.as_ref().unwrap().contains("原生预览控制权"));
        let snapshot = progress.coordinator.request().unwrap().unwrap();
        assert!(
            !snapshot
                .steps
                .iter()
                .any(|step| step.key.ends_with("/scope")),
            "later producer scope must not replace this waiting phase"
        );
        println!(
            "NATIVE_ATTEMPT_ACTIVE={}",
            json!({"scene":scene,"steps":snapshot.steps})
        );
        assert!(injected.as_ref().unwrap().pending());
        if scene == "pending" {
            let before = progress.coordinator.request().unwrap().unwrap();
            drop(
                state
                    .runtime
                    .request_stop_native_releases(app, None)
                    .unwrap(),
            );
            assert_eq!(injected.as_ref().unwrap().calls(), 1);
            assert_eq!(
                progress.coordinator.request().unwrap().unwrap().steps,
                before.steps
            );
        } else {
            release.take().unwrap().send(()).unwrap();
        }
    }
    let result = finish(&mut stop, &owner).await;
    drop(stop);
    preview.returned(&result);
    let diagnostic_ids = result
        .as_ref()
        .ok()
        .map(|outcome| {
            outcome
                .failures
                .iter()
                .map(|(_, error)| {
                    crate::response::diagnostic("stop_project_execution", error.clone())["data"]
                            ["errorId"]
                            .clone()
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    let report = crate::commands::app_exit::preview_close_report(
        project.clone(),
        attempt.id.clone(),
        result,
    );
    parent.returned(&Ok(report.clone()));
    let completed = native_step(&progress);
    if scene == "empty" {
        assert!(completed.is_none());
        assert!(report.settled());
    } else {
        let step = completed.unwrap();
        assert!(step.finished_at_ms.is_some());
        let expected = match scene {
            "failure" | "settlement" => ActionStepStatus::Failed,
            "pending" => ActionStepStatus::Pending,
            _ => ActionStepStatus::Completed,
        };
        assert_eq!(step.status, expected, "{scene}");
        if scene == "failure" {
            assert_eq!(
                step.diagnostic.as_ref().unwrap()["data"]["errorId"],
                effect_error_id
            );
        }
        if expected == ActionStepStatus::Failed {
            let id = injected.as_ref().unwrap().error_id().unwrap();
            assert_eq!(step.diagnostic.as_ref().unwrap()["data"]["errorId"], id);
            assert!(diagnostic_ids.contains(&serde_json::Value::String(id)));
            assert!(
                !progress
                    .coordinator
                    .request()
                    .unwrap()
                    .unwrap()
                    .steps
                    .iter()
                    .any(|step| step.key.contains("/check:native-view:")),
                "original native failure must not become a second resource-check failure"
            );
        }
        assert_eq!(injected.as_ref().unwrap().calls(), 1);
        if scene == "laterFailure" {
            assert!(!report.failures.is_empty());
        }
    }
    println!(
        "NATIVE_ATTEMPT_RETURNED={}",
        json!({"scene":scene,"steps":progress.coordinator.request().unwrap().unwrap().steps})
    );
    if matches!(scene, "pending" | "failure" | "settlement") {
        next_round(&progress);
        let (retry_progress, retry_parent, retry_preview) = frame(app, project, &attempt);
        let new_basis = retry_progress.coordinator.request().unwrap().unwrap();
        parent.returned(&Ok(report));
        preview.returned(&Ok(AttemptStopOutcome::default()));
        assert_eq!(
            retry_progress
                .coordinator
                .request()
                .unwrap()
                .unwrap()
                .revision,
            new_basis.revision
        );
        let next_effect = if scene == "failure" {
            Some(injected.as_ref().unwrap().arm(Ok(()), false))
        } else {
            None
        };
        let mut retry = Box::pin(attempt_runtime_stop::stop_attempt_services_observed(
            &state,
            project,
            &attempt.id,
            AttemptStopMode::Exit { force: false },
            Some(retry_preview.observer()),
        ));
        if let Some((ready, allow)) = next_effect {
            let deadline = Instant::now() + Duration::from_secs(5);
            loop {
                assert!(tick(&mut retry, &owner).await.is_none());
                if ready.try_recv().is_ok() {
                    break;
                }
                assert!(Instant::now() < deadline);
            }
            assert_eq!(
                native_step(&retry_progress).unwrap().status,
                ActionStepStatus::Active
            );
            allow.send(()).unwrap();
        } else if scene == "pending" {
            assert!(tick(&mut retry, &owner).await.is_none());
            assert_eq!(
                native_step(&retry_progress).unwrap().status,
                ActionStepStatus::Active
            );
            release.take().unwrap().send(()).unwrap();
        }
        let retried = finish(&mut retry, &owner).await;
        retry_preview.returned(&retried);
        let report = crate::commands::app_exit::preview_close_report(
            project.clone(),
            attempt.id.clone(),
            retried,
        );
        assert!(
            report.settled(),
            "explicit retry must finish only remaining responsibility"
        );
        retry_parent.returned(&Ok(report));
        assert_eq!(
            native_step(&retry_progress).unwrap().status,
            ActionStepStatus::Completed
        );
        assert!(!injected.as_ref().unwrap().pending());
        assert_eq!(
            injected.as_ref().unwrap().calls(),
            if scene == "failure" { 2 } else { 1 }
        );
        println!(
            "NATIVE_ATTEMPT_RETRY={}",
            json!({"scene":scene,"providerEffects":injected.as_ref().unwrap().calls(),"steps":retry_progress.coordinator.request().unwrap().unwrap().steps})
        );
    }
    progress
        .coordinator
        .fail_with_report(&["probe case finished".into()], &[], &[])
        .unwrap();
    assert!(progress.coordinator.cancel(&progress.request_id));
    println!("NATIVE_ATTEMPT_SCENARIO_PASSED={scene}");
}

fn request_failure_boundary(app: &tauri::AppHandle, project: &crate::ProjectId) {
    let state = app.state::<crate::RegistryState>();
    let attempt = AttemptRecord {
        id: "test:native-inventory-failure".to_string().into(),
        project_id: project.clone(),
        change_id: "change:native-inventory-failure".to_string().into(),
        target_ref: "probe".into(),
        workspace_id: None,
        legacy_worktree_path: None,
        legacy_allocation_receipt_id: None,
        state: AttemptState::Bound,
    };
    let (progress, parent, preview) = frame(app, project, &attempt);
    let fault = state.runtime.native_inventory_failure_probe();
    let result = state.runtime.request_stop_native_releases_observed(
        app,
        Some(&attempt.id),
        Some(preview.observer()),
    );
    drop(fault);
    let error = result.err().expect("the real inventory read must fail");
    let identity =
        crate::response::diagnostic("stop_project_execution", error.clone())["data"]["errorId"]
            .clone();
    let outcome = AttemptStopOutcome::default().merge_native_report(
        project,
        &attempt.id,
        CloseReport::failed(error),
        Vec::new(),
    );
    let result = Ok(outcome);
    preview.returned(&result);
    parent.returned(&Ok(crate::commands::app_exit::preview_close_report(
        project.clone(),
        attempt.id,
        result,
    )));
    let snapshot = progress.coordinator.request().unwrap().unwrap();
    let failed = snapshot
        .steps
        .iter()
        .find(|step| step.key.ends_with("/nativeReleaseScope"))
        .unwrap();
    assert_eq!(failed.status, ActionStepStatus::Failed);
    assert!(failed.started_at_ms.is_some() && failed.finished_at_ms.is_some());
    assert_eq!(
        failed.diagnostic.as_ref().unwrap()["data"]["errorId"],
        identity
    );
    assert_eq!(snapshot.steps[0].status, ActionStepStatus::Failed);
    assert_eq!(
        snapshot.steps[0].diagnostic.as_ref().unwrap()["data"]["errorId"],
        identity
    );
    assert!(
        !snapshot
            .steps
            .iter()
            .any(|step| step.key.contains("/checkScope:") || step.key.contains("/stop:"))
    );
    println!(
        "NATIVE_REQUEST_FAILURE_BOUNDARY_PASSED={}",
        json!({"steps":snapshot.steps})
    );
    progress
        .coordinator
        .fail_with_report(&["probe case finished".into()], &[], &[])
        .unwrap();
    assert!(progress.coordinator.cancel(&progress.request_id));
}

pub fn run() {
    let root = tempfile::tempdir().unwrap();
    println!("NATIVE_ATTEMPT_PROBE_ROOT={}", root.path().display());
    let resources = std::path::PathBuf::from(
        std::env::var("SDABLE_TEST_RESOURCES").expect("SDABLE_TEST_RESOURCES"),
    );
    let mut context = crate::app_bootstrap::application_context();
    context.config_mut().app.windows.clear();
    let app = tauri::Builder::default()
        .manage(Arc::new(ExitCoordinator::default()))
        .build(context)
        .unwrap();
    app.manage(crate::startup::StartupDiagnostics::default());
    crate::runtime_log::host_diagnostics::install(
        root.path().join("diagnostics"),
        "native-attempt-observation-probe",
    )
    .unwrap();
    let diagnostics = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        eprintln!("NATIVE_ATTEMPT_PROBE_PANIC={info}");
        diagnostics(info);
    }));
    crate::control_plane::task_supervisor::install(app.handle());
    let application = root.path().join("application");
    let git = crate::git::Git::application(
        crate::control_plane::process::command_executor_for_cleanup(),
        resources.clone(),
    );
    let opened = crate::application_storage::open_application_with_git(
        &application,
        &git,
        &mut |_| Ok(()),
        &mut |_| Ok(()),
    )
    .unwrap();
    let state = crate::app_initialization::initialize_at(
        app.handle(),
        &mut Vec::new(),
        opened,
        resources,
        git,
    )
    .unwrap();
    app.manage(state);
    let state = app.state::<crate::RegistryState>();
    let source = root.path().join("source");
    std::fs::create_dir_all(&source).unwrap();
    let project = state
        .git
        .execute_sync(|git| {
            crate::commands::project_semantics_registry::project_registration::prepare_registration_resources(
                git, &source, &state.management_root, true, true,
            )
            .map_err(sdable_core::error::ErrorInput::from)
        })
        .unwrap();
    crate::project_data::prepare_new(&project).unwrap();
    {
        let mut registry = state.registry.lock().unwrap();
        let mut next = registry.clone();
        next.register(project.clone()).unwrap();
        registry.commit(next).unwrap();
    }
    crate::project_data::activate(&state, &project).unwrap();
    for scene in [
        "empty",
        "success",
        "failure",
        "pending",
        "settlement",
        "laterFailure",
    ] {
        tauri::async_runtime::block_on(scenario(app.handle(), &project.id, scene));
    }
    request_failure_boundary(app.handle(), &project.id);
    println!(
        "NATIVE_ATTEMPT_PROBE_PASSED realAppHandle=true realAttemptEntrances=6 nativeRequestFailureBoundary=1 injectedProvider=true nativeWindows=0"
    );
}
