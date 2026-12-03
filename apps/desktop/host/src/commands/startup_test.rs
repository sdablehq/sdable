use super::preview_runtime::{ensure_registered_project, now_ms};
use super::startup_test_resources::{TestLease, cleanup};
use super::*;
use sdable_core::error::ErrorInput;
use sdable_core::runtime::{
    ProjectStartupTestRun, SetupTestPhase, SetupTestStatus, StartupTestNode,
};

#[path = "startup_test_run.rs"]
mod execution;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StartupVersionWarning {
    service_id: String,
    tested_version: String,
    current_version: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StartupTestView {
    run: Option<ProjectStartupTestRun>,
    configuration_current: bool,
    running: bool,
    cancelling: bool,
    warnings: Vec<StartupVersionWarning>,
    blocked_reason: Option<String>,
    blocked_diagnostic: Option<serde_json::Value>,
}

fn diagnostic(error: &sdable_core::error::ErrorInput) -> serde_json::Value {
    let scoped = crate::response::transport_error(
        sdable_core::error::ErrorScope::named("test_project_startup"),
        error.clone(),
    );
    let response = crate::response::AppResponse::failure(
        sdable_core::session_context::OutputLocale::EnUs,
        scoped,
    );
    serde_json::json!(response)
}

pub(super) fn persist(
    state: &RegistryState,
    run: &ProjectStartupTestRun,
) -> Result<(), sdable_core::error::ErrorInput> {
    state.runtime.update_store(&run.project_id, |store| {
        store.put_startup_test_run(run.clone());
        Ok(())
    })?;
    emit_preview_projection_invalidation(state, &run.project_id);
    Ok(())
}

#[tauri::command(root = "crate")]
pub fn cancel_project_startup_test(
    state: State<'_, RegistryState>,
    project_id: String,
    run_id: String,
) -> Result<(), crate::response::CommandError> {
    crate::command_error_scope!("cancel_project_startup_test", {
        let project = ProjectId::from(project_id.clone());
        ensure_registered_project(&state, &project)?;
        let run = state
            .runtime
            .snapshot(&project)?
            .startup_test_run(&project)
            .ok_or("Startup test is not running")?;
        if run.id != run_id || run.status != SetupTestStatus::Running {
            return Err("Startup test is no longer running; refresh its result".into());
        }
        TestLease::request_cancel(&project_id, &run_id)
    })
}

#[tauri::command(root = "crate")]
pub fn get_project_startup_test(
    state: State<'_, RegistryState>,
    project_id: String,
    target_ref: String,
) -> Result<StartupTestView, crate::response::CommandError> {
    crate::command_error_scope!("get_project_startup_test", {
        let project = ProjectId::from(project_id);
        ensure_registered_project(&state, &project)?;
        let store = state.runtime.snapshot(&project)?;
        let run = store.startup_test_run(&project);
        let node = node_execution_basis_blocking(&state);
        let _ = target_ref;
        let configuration_current = run.as_ref().is_some_and(|run| {
            node.as_ref()
                .is_ok_and(|node| store.startup_test_configuration_matches(run, &node.digest))
        });
        let mut warnings = Vec::new();
        let mut blocked_diagnostic = node.as_ref().err().map(diagnostic);
        let mut blocked_reason = node.err().map(|error| error.as_error().to_string());
        match store.startup_services(&project) {
            Ok(services) => {
                for service in services {
                    let current = crate::preview_bundle::PreviewBundleId::parse(&service.bundle.id)
                        .and_then(|id| state.preview_providers.bundles().service_reference(id));
                    match current {
                        Ok(current) => {
                            if let Some(tested) = run.as_ref().and_then(|run| {
                                run.nodes.iter().find(|node| {
                                    node.service.id == service.id
                                        && node.service.bundle.id == service.bundle.id
                                })
                            }) {
                                if current != tested.service.bundle {
                                    warnings.push(StartupVersionWarning {
                                        service_id: service.id.to_string(),
                                        tested_version: tested.service.bundle.version.clone(),
                                        current_version: current.version,
                                    });
                                }
                            }
                        }
                        Err(error) => {
                            blocked_diagnostic = Some(diagnostic(&error));
                            blocked_reason = Some(error.as_error().to_string());
                        }
                    }
                }
            }
            Err(error) => {
                let input = ErrorInput::from(error);
                blocked_diagnostic = Some(diagnostic(&input));
                blocked_reason = Some(input.as_error().to_string());
            }
        }
        Ok(StartupTestView {
            run,
            configuration_current,
            running: TestLease::active(project.as_str()),
            cancelling: TestLease::cancelling(project.as_str()),
            warnings,
            blocked_reason,
            blocked_diagnostic,
        })
    })
}

#[tauri::command(root = "crate")]
#[expect(
    clippy::disallowed_methods,
    reason = "The admitted Host caller retains this bounded blocking step and receives its typed completion before owner settlement."
)]
pub async fn test_project_startup(
    app: tauri::AppHandle,
    project_id: String,
    target_ref: String,
) -> Result<ProjectStartupTestRun, crate::response::CommandError> {
    crate::command_error_scope!("test_project_startup", async {
        let lease = TestLease::acquire(&project_id)?;
        let project = ProjectId::from(project_id);
        let state = app.state::<RegistryState>();
        ensure_registered_project(&state, &project)?;
        let materials_app = app.clone();
        let _materials =
            crate::control_plane::blocking::run("Startup test component guard", move || {
                materials_app
                    .state::<RegistryState>()
                    .preview_providers
                    .bundles()
                    .service_guard(false)
            })
            .await?;
        let source = registered_project_source(&state, &project)?;
        let snapshot_app = app.clone();
        let snapshot_project = project.clone();
        let previous =
            crate::control_plane::blocking::run("Startup test prior run observation", move || {
                snapshot_app
                    .state::<RegistryState>()
                    .runtime
                    .snapshot(&snapshot_project)
                    .map(|runtime| runtime.startup_test_run(&snapshot_project))
            })
            .await?;
        if let Some(mut previous) = previous {
            if !previous.cleanup_complete {
                let old = previous.clone();
                let git = state.git.clone();
                let path = source.clone();
                let cleanup_app = app.clone();
                let cleanup_project = project.clone();
                let result = tauri::async_runtime::spawn_blocking(move || {
                    let providers = cleanup_app
                        .state::<RegistryState>()
                        .project_preview_providers(&cleanup_project)
                        .map_err(sdable_core::error::ErrorInput::message)?;
                    git.execute_sync(|git| cleanup(git, &providers, &old, &path))
                })
                .await
                .map_err(|error| {
                    ErrorInput::from(crate::response::unwind::tauri_join_failure(
                        "test_project_startup",
                        error,
                    ))
                })?;
                previous.status = SetupTestStatus::Failed;
                previous.finished_at_ms = Some(now_ms());
                previous.revision += 1;
                previous.cleanup_complete = result.is_ok();
                previous.error = Some(match &result {
                    Ok(()) => "Previous test interrupted; resources reconciled".into(),
                    Err(error) => error.as_error().to_string(),
                });
                previous.diagnostic = result.as_ref().err().map(diagnostic);
                let previous_app = app.clone();
                let previous_run = previous.clone();
                crate::control_plane::blocking::run("Startup test prior run persist", move || {
                    persist(&previous_app.state::<RegistryState>(), &previous_run)
                })
                .await?;
                result?;
            }
        }
        let store_app = app.clone();
        let store_project = project.clone();
        let store =
            crate::control_plane::blocking::run("Startup test service observation", move || {
                store_app
                    .state::<RegistryState>()
                    .runtime
                    .snapshot(&store_project)
            })
            .await?;
        let services = store
            .startup_services(&project)
            .map_err(sdable_core::error::ErrorInput::source)?;
        if services.is_empty() {
            return Err("No startup items are enabled".into());
        }
        let started = now_ms();
        let node = super::execution_readiness::node_execution_basis_async(&state).await?;
        let mut run = ProjectStartupTestRun {
            id: format!("startup-test-{started}-{}", std::process::id()),
            project_id: project.clone(),
            selected_service_ids: store.default_service_ids(&project),
            target_ref: target_ref.clone(),
            workspace_command: store.workspace_command(&project),
            node_runtime_basis: node.digest.clone(),
            nodes: services
                .into_iter()
                .map(|service| StartupTestNode {
                    service,
                    status: None,
                    phase: SetupTestPhase::Setup,
                    endpoint: None,
                    error: None,
                    diagnostic: None,
                    logs: String::new(),
                })
                .collect(),
            status: SetupTestStatus::Running,
            phase: SetupTestPhase::Setup,
            setup_stdout: String::new(),
            setup_stderr: String::new(),
            error: None,
            diagnostic: None,
            workspace_path: None,
            workspace_cleanup: None,
            cleanup_complete: false,
            started_at_ms: started,
            finished_at_ms: None,
            revision: 1,
        };
        let prepare_app = app.clone();
        let prepare_project = project.clone();
        let prepare_run = run.clone();
        crate::control_plane::blocking::run("Startup test admission", move || {
            prepare_app
                .state::<RegistryState>()
                .runtime
                .update_store(&prepare_project, |store| {
                    store.clear_startup_qualifications(&prepare_project);
                    store.put_startup_test_run(prepare_run.clone());
                    Ok(())
                })
        })
        .await?;
        lease.bind(&run.id)?;
        let result = execution::perform(&state, &source, &node, &mut run, &lease).await;
        let failure_phase = result.as_ref().err().map(|_| run.phase);
        let mut failure = result.err();
        run.error = failure.as_ref().map(|error| error.as_error().to_string());
        run.diagnostic = failure.as_ref().map(diagnostic);
        run.phase = SetupTestPhase::Cleanup;
        run.revision += 1;
        let progress_app = app.clone();
        let progress_run = run.clone();
        let progress_error =
            crate::control_plane::blocking::run("Startup test progress persist", move || {
                persist(&progress_app.state::<RegistryState>(), &progress_run)
            })
            .await
            .err();
        let cleanup_run = run.clone();
        let git = state.git.clone();
        let cleanup_app = app.clone();
        let cleanup_project = project.clone();
        let cleaned = tauri::async_runtime::spawn_blocking(move || {
            let providers = cleanup_app
                .state::<RegistryState>()
                .project_preview_providers(&cleanup_project)
                .map_err(sdable_core::error::ErrorInput::message)?;
            git.execute_sync(|git| cleanup(git, &providers, &cleanup_run, &source))
        })
        .await
        .map_err(|error| {
            ErrorInput::from(crate::response::unwind::tauri_join_failure(
                "test_project_startup",
                error,
            ))
        })
        .and_then(|value| value);
        run.cleanup_complete = cleaned.is_ok();
        if failure.is_none() {
            failure = lease.check().err();
        }
        if let Err(error) = cleaned {
            failure = Some(crate::preview_startup::cleanup_failure(failure, error));
        }
        if let Some(error) = progress_error {
            failure = Some(crate::preview_startup::cleanup_failure(failure, error));
        }
        run.error = failure.as_ref().map(|error| error.as_error().to_string());
        run.diagnostic = failure.as_ref().map(diagnostic);
        if let Some(phase) = failure_phase {
            run.phase = phase;
        }
        run.status = if run.error.is_none() {
            SetupTestStatus::Passed
        } else {
            SetupTestStatus::Failed
        };
        run.finished_at_ms = Some(now_ms());
        run.revision += 1;
        let finish_app = app.clone();
        let finish_project = project.clone();
        let finish_run = run.clone();
        let finish_target = target_ref.clone();
        let finish_node = node.digest.clone();
        crate::control_plane::blocking::run("Startup test settlement", move || {
            finish_app
                .state::<RegistryState>()
                .runtime
                .update_store(&finish_project, |store| {
                    if finish_run.status == SetupTestStatus::Passed
                        && store.startup_test_configuration_matches(&finish_run, &finish_node)
                    {
                        for tested in &finish_run.nodes {
                            store.put_setup_qualification(
                                sdable_core::runtime::ProjectSetupQualification {
                                    project_id: finish_project.clone(),
                                    service_id: tested.service.id.clone(),
                                    target_ref: finish_target.clone(),
                                    service_digest: tested
                                        .service
                                        .qualification_digest()
                                        .map_err(sdable_core::error::ErrorInput::source)?,
                                    setup_basis: finish_run.id.clone(),
                                    node_runtime_basis: finish_node.clone(),
                                    test_run_id: finish_run.id.clone(),
                                    passed_at_ms: now_ms(),
                                },
                            );
                        }
                    }
                    store.put_startup_test_run(finish_run.clone());
                    Ok(())
                })
        })
        .await?;
        emit_preview_projection_invalidation(&state, &project);
        Ok(run)
    })
}
