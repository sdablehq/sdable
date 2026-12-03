use super::super::startup_test_resources::bindings;
use super::*;
use sdable_core::error::{ErrorInput, ErrorScope, ScopedError};
use sdable_core::node_runtime::NodeExecutionBasis;
use std::path::Path;

fn logs(state: &RegistryState, run: &mut ProjectStartupTestRun) -> Result<(), ErrorInput> {
    let providers = state
        .project_preview_providers(&run.project_id)
        .map_err(sdable_core::error::ErrorInput::message)?;
    let operations = bindings(run);
    for (item, binding) in run.nodes.iter_mut().zip(operations) {
        item.logs = providers
            .logs(&binding, &std::collections::BTreeMap::new())
            .into_iter()
            .filter(|batch| !batch.content.is_empty())
            .map(|batch| format!("[{}]\n{}", batch.source, batch.content))
            .collect::<Vec<_>>()
            .join("\n");
    }
    Ok(())
}

async fn persist_off_worker(
    state: &RegistryState,
    run: &ProjectStartupTestRun,
) -> Result<(), ErrorInput> {
    let app = state.app_handle.clone();
    let run = run.clone();
    crate::control_plane::blocking::run("Startup test projection persist", move || {
        persist(&app.state::<RegistryState>(), &run)
    })
    .await
}

async fn logs_off_worker(
    state: &RegistryState,
    run: &ProjectStartupTestRun,
) -> Result<ProjectStartupTestRun, ErrorInput> {
    let app = state.app_handle.clone();
    let mut run = run.clone();
    crate::control_plane::blocking::run("Startup test logs observation", move || {
        logs(&app.state::<RegistryState>(), &mut run)?;
        Ok(run)
    })
    .await
}

async fn provider_phase_off_worker(
    state: &RegistryState,
    run: &ProjectStartupTestRun,
    binding: &sdable_core::runtime::AttemptServiceBinding,
) -> Result<Option<String>, ErrorInput> {
    let app = state.app_handle.clone();
    let project = run.project_id.clone();
    let binding = binding.clone();
    crate::control_plane::blocking::run("Startup test Provider phase", move || {
        Ok(app
            .state::<RegistryState>()
            .project_preview_providers(&project)
            .map_err(ErrorInput::message)?
            .phase(&binding))
    })
    .await
}

async fn observe_startup_progress(
    state: &RegistryState,
    run: &ProjectStartupTestRun,
    binding: &sdable_core::runtime::AttemptServiceBinding,
    index: usize,
) -> Result<ProjectStartupTestRun, ErrorInput> {
    let phase = provider_phase_off_worker(state, run, binding).await?;
    let mut observed = run.clone();
    observed.phase = match phase.as_deref() {
        Some("prepare" | "context" | "setup") => SetupTestPhase::Setup,
        Some("start") => SetupTestPhase::Start,
        Some("readiness") => SetupTestPhase::Readiness,
        _ => observed.phase,
    };
    observed.nodes[index].phase = observed.phase;
    let mut observed = logs_off_worker(state, &observed).await?;
    observed.revision += 1;
    persist_off_worker(state, &observed).await?;
    Ok(observed)
}

async fn receive_start_owned<T>(
    state: &RegistryState,
    run: &mut ProjectStartupTestRun,
    binding: &sdable_core::runtime::AttemptServiceBinding,
    index: usize,
    starting: impl std::future::Future<Output = Result<T, ErrorInput>>,
) -> Result<T, ErrorInput> {
    tokio::pin!(starting);
    let mut progress_error = None;
    let result = loop {
        tokio::select! {
            result = &mut starting => break result,
            _ = tokio::time::sleep(std::time::Duration::from_millis(300)), if progress_error.is_none() => {
                match observe_startup_progress(state, run, binding, index).await {
                    Ok(observed) => *run = observed,
                    Err(error) => {
                        progress_error = Some(ErrorScope::named("test_project_startup").capture(error));
                    }
                }
            }
        }
    };
    combine_observation(result, progress_error)
}

pub(super) async fn perform(
    state: &RegistryState,
    source: &Path,
    node: &NodeExecutionBasis,
    run: &mut ProjectStartupTestRun,
    lease: &TestLease,
) -> Result<(), ErrorInput> {
    for index in 0..run.nodes.len() {
        lease.check()?;
        let service = run.nodes[index].service.clone();
        let resolved = super::super::service_material::resolve_current_service_with_node(
            state.preview_providers.bundles(),
            &service,
            &node.command,
        )
        .await;
        match resolved {
            Ok(service) => run.nodes[index].service = service,
            Err(error) => {
                run.nodes[index].status = Some(SetupTestStatus::Failed);
                run.nodes[index].error = Some(error.as_error().to_string());
                run.nodes[index].diagnostic = Some(diagnostic(&error));
                return Err(error);
            }
        }
    }
    lease.check()?;
    run.phase = SetupTestPhase::AllocateWorkspace;
    run.revision += 1;
    persist_off_worker(state, run).await?;
    let allocation_source = source.to_path_buf();
    let id = run.id.clone();
    let target = run.target_ref.clone();
    let git = state.git.clone();
    let basis = crate::control_plane::blocking::run("Startup test allocation basis", move || {
        git.execute_sync(|git| {
            let commit = git
                .resolve_ref_or_unborn(&allocation_source, &target)
                .map_err(ErrorInput::source)?;
            let common_directory = git
                .git_common_directory(&allocation_source)
                .map_err(ErrorInput::source)?;
            Ok::<_, ErrorInput>(sdable_core::git_material::WorkspaceCleanupBasis {
                workspace_id: id,
                common_directory,
                commit,
            })
        })
    })
    .await?;
    lease.check()?;
    run.workspace_path =
        Some(crate::git::workspace_path(source, &basis.workspace_id).map_err(ErrorInput::source)?);
    run.workspace_cleanup = Some(basis.clone());
    run.revision += 1;
    persist_off_worker(state, run).await?;
    lease.check()?;
    let allocation_source = source.to_path_buf();
    let target = run.target_ref.clone();
    let git = state.git.clone();
    let project_id = run.project_id.clone();
    let step = run.id.clone();
    let managed =
        crate::control_plane::blocking::run("Startup test workspace allocation", move || {
            git.execute_sync(|git| {
                git.with_business_scope(project_id, None)
                    .with_step(&step)
                    .allocate_ephemeral_worktree_with_basis(
                        &allocation_source,
                        &basis,
                        Some(&target),
                    )
                    .map_err(ErrorInput::source)
            })
        })
        .await?;
    run.phase = SetupTestPhase::Setup;
    run.revision += 1;
    persist_off_worker(state, run).await?;
    lease.check()?;
    let workspace = managed.path;
    let command = run.workspace_command.clone();
    let resources = state.resource_dir.clone();
    let setup_node = node.clone();
    let preparation_workspace = workspace.clone();
    crate::control_plane::blocking::run("Startup test managed tools", move || {
        crate::managed_tools::prepare(&resources, &preparation_workspace).map(|_| ())
    })
    .await?;
    lease.check()?;
    let (code, stdout, stderr) = if command.is_empty() {
        (0, String::new(), String::new())
    } else {
        let output = super::super::workspace_preparation::run_workspace_command(
            &workspace,
            &command,
            Some(&setup_node),
            std::time::Duration::from_secs(
                sdable_core::action::startup::WORKSPACE_PREPARATION_TIMEOUT_SECONDS,
            ),
        )
        .await?;
        (
            output.status.code().unwrap_or(-1),
            String::from_utf8_lossy(&output.stdout).into_owned(),
            String::from_utf8_lossy(&output.stderr).into_owned(),
        )
    };
    run.setup_stdout = stdout;
    run.setup_stderr = stderr;
    if code != 0 {
        return Err(sdable_core::error::ErrorInput::message(format!(
            "Workspace preparation exited with code {code}"
        )));
    }
    lease.check()?;
    let operations = bindings(run);
    let mut dependencies = Vec::new();
    for (index, binding) in operations.iter().enumerate() {
        lease.check()?;
        run.phase = SetupTestPhase::Setup;
        run.nodes[index].status = Some(SetupTestStatus::Running);
        run.nodes[index].phase = run.phase;
        run.revision += 1;
        persist_off_worker(state, run).await?;
        let operation = binding.clone();
        let service = run.nodes[index].service.clone();
        let command = node.command.clone();
        let deps = serde_json::json!(dependencies);
        let start_app = state.app_handle.clone();
        let start_project = run.project_id.clone();
        let starting =
            crate::control_plane::blocking::run("Startup test Provider start", move || {
                let providers = start_app
                    .state::<RegistryState>()
                    .project_preview_providers(&start_project)
                    .map_err(ErrorInput::message)?;
                providers.start_blocking(&operation, &service, &deps, &command)
            });
        let result = receive_start_owned(state, run, binding, index, starting).await;
        let final_observation = observe_startup_progress(state, run, binding, index).await;
        let final_error = match final_observation {
            Ok(observed) => {
                *run = observed;
                None
            }
            Err(error) => Some(ErrorScope::named("test_project_startup").capture(error)),
        };
        let result = combine_observation(result, final_error);
        let result = result.and_then(|result| {
            if result.state == sdable_core::runtime::ServiceRuntimeState::Ready
                && result.material_error.is_none()
            {
                Ok(result)
            } else {
                Err("Service did not reach readiness".into())
            }
        });
        match result {
            Ok(result) => {
                run.nodes[index].status = Some(SetupTestStatus::Passed);
                run.nodes[index].phase = SetupTestPhase::Readiness;
                run.nodes[index].endpoint = result.endpoint.clone();
                dependencies.push(serde_json::json!({"serviceId":run.nodes[index].service.id,"state":"ready","endpoint":result.endpoint}));
            }
            Err(error) => {
                let mut primary = ErrorScope::named("test_project_startup").capture(error);
                let mut observed_phase = None;
                if let Err(handling) = provider_phase_off_worker(state, run, binding)
                    .await
                    .map(|phase| observed_phase = phase)
                {
                    primary.handling_failed(
                        ErrorScope::named("test_project_startup").capture(handling),
                    );
                }
                let error = ErrorInput::from(primary);
                run.phase = failed_phase(
                    &error.as_error().to_string(),
                    observed_phase.as_deref(),
                    run.phase,
                );
                run.nodes[index].phase = run.phase;
                run.nodes[index].status = Some(SetupTestStatus::Failed);
                run.nodes[index].error = Some(error.as_error().to_string());
                run.nodes[index].diagnostic = Some(diagnostic(&error));
                return Err(
                    error.context(format!("Service {} failed", run.nodes[index].service.name))
                );
            }
        }
        lease.check()?;
        run.revision += 1;
        persist_off_worker(state, run).await?;
    }
    run.phase = SetupTestPhase::Readiness;
    run.revision += 1;
    persist_off_worker(state, run).await?;
    for (index, binding) in operations.into_iter().enumerate() {
        lease.check()?;
        let service = run.nodes[index].service.clone();
        let command = node.command.clone();
        let refresh_app = state.app_handle.clone();
        let refresh_project = run.project_id.clone();
        let result =
            crate::control_plane::blocking::run("Startup test Provider refresh", move || {
                let providers = refresh_app
                    .state::<RegistryState>()
                    .project_preview_providers(&refresh_project)
                    .map_err(ErrorInput::message)?;
                providers.refresh_blocking(&binding, &service, &command)
            })
            .await
            .and_then(|result| {
                if result.state == sdable_core::runtime::ServiceRuntimeState::Ready
                    && result.material_error.is_none()
                {
                    Ok(())
                } else {
                    Err("Service lost readiness before group completed".into())
                }
            });
        if let Err(error) = result {
            run.nodes[index].status = Some(SetupTestStatus::Failed);
            run.nodes[index].error = Some(error.as_error().to_string());
            run.nodes[index].diagnostic = Some(diagnostic(&error));
            return Err(error);
        }
    }
    Ok(())
}

fn combine_observation<T>(
    result: Result<T, ErrorInput>,
    progress: Option<ScopedError>,
) -> Result<T, ErrorInput> {
    match (result, progress) {
        (Ok(value), None) => Ok(value),
        (Ok(_), Some(error)) => Err(error.into()),
        (Err(error), progress) => {
            let mut error = ErrorScope::named("test_project_startup").capture(error);
            if let Some(handling) = progress {
                error.handling_failed(handling);
            }
            Err(error.into())
        }
    }
}

fn failed_phase(error: &str, observed: Option<&str>, previous: SetupTestPhase) -> SetupTestPhase {
    if error.contains("SDABLE_SERVICE_SETUP_FAILED:")
        || error.contains("SDABLE_SERVICE_PHASE:setup")
    {
        return SetupTestPhase::Setup;
    }
    match observed {
        Some("prepare" | "context" | "setup") => SetupTestPhase::Setup,
        Some("start") => SetupTestPhase::Start,
        Some("readiness") => SetupTestPhase::Readiness,
        _ => previous,
    }
}

#[cfg(test)]
#[path = "startup_test_run/tests.rs"]
mod tests;
