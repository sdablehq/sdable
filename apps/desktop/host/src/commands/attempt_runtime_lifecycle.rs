use super::workspace_resolution::verified_attempt_workspace_async;
use super::*;
use sdable_core::error::ErrorInput;
use std::sync::Arc;
pub(crate) mod resources;
mod supervisor;
pub(super) use supervisor::start_supervisor;

pub(super) struct AttemptStartOutcome {
    pub bindings: Vec<sdable_core::runtime::AttemptServiceBinding>,
    pub published_generation: Option<PathBuf>,
}

#[expect(
    clippy::disallowed_methods,
    reason = "The admitted Host caller retains this bounded blocking step and receives its typed completion before owner settlement."
)]
pub(super) async fn start_attempt_services_inner(
    state: &RegistryState,
    project_id: &ProjectId,
    attempt_id: &sdable_core::authority::AttemptId,
    execution: &mut control_plane::managed_execution::ManagedExecution<'_>,
    startup: Option<&startup_execution::StartupInput>,
) -> Result<AttemptStartOutcome, startup_execution::StartupFailure> {
    let setup_app = state.app_handle.clone();
    let setup_project = project_id.clone();
    let setup_attempt = attempt_id.clone();
    let lifecycle = control_plane::blocking::run("Attempt runtime setup", move || {
        let state = setup_app.state::<RegistryState>();
        let lifecycle = Arc::new(state.runtime.begin_lifecycle(&setup_attempt)?);
        let runtime_root = state
            .project_preview_runtime(&setup_project)
            .map_err(ErrorInput::message)?;
        crate::attempt_runtime_removal::ensure_not_removing(
            &runtime_root,
            &setup_project,
            &setup_attempt,
        )?;
        Ok(lifecycle)
    })
    .await?;
    let prepare_tools = async {
        let result: Result<_, ErrorInput> = async {
            let tools_attempt = preview_runtime_attempt(state, project_id, attempt_id)?;
            let tools_workspace =
                verified_attempt_workspace_async(state, project_id, &tools_attempt)
                    .await?
                    .path;
            let resources = state.resource_dir.clone();
            let tools_lifecycle = Arc::clone(&lifecycle);
            tauri::async_runtime::spawn_blocking(move || {
                let _lifecycle = tools_lifecycle;
                crate::managed_tools::prepare(&resources, &tools_workspace)
            })
            .await
            .map_err(|error| {
                ErrorInput::from(crate::response::unwind::tauri_join_failure(
                    "start_attempt_services_inner",
                    error,
                ))
            })?
        }
        .await;
        result
            .map(
                |path| control_plane::managed_execution::StepResult::CompletedWithDetail {
                    detail: format!("Managed OpenSpec prepared; CLI: {}", path.display()),
                    value: path,
                },
            )
            .map_err(|error| {
                sdable_core::error::ErrorScope::named("changeStartupFailed").capture(error)
            })
    };
    execution
        .step_result_async("managedTools", prepare_tools)
        .await?;
    let prepare_workspace = async {
        let result: Result<_, startup_execution::StartupFailure> = async {
            let snapshot_app = state.app_handle.clone();
            let snapshot_project = project_id.clone();
            let snapshot_attempt = attempt_id.clone();
            let prior = control_plane::blocking::run(
                "Workspace preparation prior observation",
                move || {
                    snapshot_app
                        .state::<RegistryState>()
                        .runtime
                        .snapshot(&snapshot_project)
                        .map(|runtime| runtime.workspace_preparation(&snapshot_attempt))
                },
            )
            .await?;
            workspace_preparation::prepare_attempt_workspace_with_command(
                state,
                project_id,
                attempt_id,
                startup.and_then(|input| input.workspace_command.clone()),
            )
            .await?;
            let snapshot_app = state.app_handle.clone();
            let snapshot_project = project_id.clone();
            let snapshot_attempt = attempt_id.clone();
            let current = control_plane::blocking::run(
                "Workspace preparation current observation",
                move || {
                    snapshot_app
                        .state::<RegistryState>()
                        .runtime
                        .snapshot(&snapshot_project)
                        .map(|runtime| runtime.workspace_preparation(&snapshot_attempt))
                },
            )
            .await?;
            let reused = current.as_ref().is_some_and(|current| {
                prior.as_ref().is_some_and(|prior| {
                    prior.run_count == current.run_count
                        && prior.workspace_basis == current.workspace_basis
                })
            });
            Ok(if reused {
                control_plane::managed_execution::StepResult::Reused {
                    value: (),
                    reason: "Existing workspace preparation receipt remains applicable".into(),
                }
            } else {
                control_plane::managed_execution::StepResult::Completed(())
            })
        }
        .await;
        result.map_err(|error| error.0)
    };
    execution
        .step_result_async("workspacePreparation", prepare_workspace)
        .await?;
    let attempt = preview_runtime_attempt(state, project_id, attempt_id)?;
    let worktree_path = verified_attempt_workspace_async(state, project_id, &attempt)
        .await?
        .path;
    let (basis, bindings) = if let Some(input) = startup {
        let adopt = async {
            adopt_explicit_runtime(
                &state.runtime,
                attempt_id,
                &worktree_path,
                input,
                close_started_resources_admitted(
                    state,
                    project_id,
                    attempt_id,
                    Arc::clone(&lifecycle),
                ),
            )
            .await
            .map_err(|error| {
                sdable_core::error::ErrorScope::named("changeStartupFailed").capture(error)
            })
        };
        if input.services.is_empty() {
            execution.step_async("runtimeRecovery", adopt).await?
        } else {
            adopt.await?
        }
    } else {
        let snapshot_app = state.app_handle.clone();
        let snapshot_project = project_id.clone();
        let mut next = control_plane::blocking::run("Attempt runtime observation", move || {
            snapshot_app
                .state::<RegistryState>()
                .runtime
                .snapshot(&snapshot_project)
        })
        .await?;
        if next
            .runtime_basis(attempt_id)
            .is_some_and(|basis| next.runtime_services_stopped(&basis))
        {
            close_started_resources_admitted(state, project_id, attempt_id, Arc::clone(&lifecycle))
                .await?;
            let snapshot_app = state.app_handle.clone();
            let snapshot_project = project_id.clone();
            next = control_plane::blocking::run("Attempt runtime readback", move || {
                snapshot_app
                    .state::<RegistryState>()
                    .runtime
                    .snapshot(&snapshot_project)
            })
            .await?;
        }
        let node_observation = if next
            .has_preview_start_targets(project_id, &attempt.change_id, attempt_id)
            .map_err(ErrorInput::source)?
        {
            Some(super::execution_readiness::read_runtime_for_state_async(state).await?)
        } else {
            None
        };
        let selected_services = next
            .services_for_runtime_start(
                project_id,
                &attempt.change_id,
                attempt_id,
                node_observation
                    .as_ref()
                    .and_then(|observation| observation.execution_basis.as_ref())
                    .map(|basis| basis.digest.as_str()),
            )
            .map_err(ErrorInput::source)?;
        if selected_services.is_empty() {
            let (phase_app, phase_project, phase_change, phase_attempt) = (
                state.app_handle.clone(),
                project_id.clone(),
                attempt.change_id.clone(),
                attempt_id.clone(),
            );
            execution
                .step_blocking("Runtime recovery", "runtimeRecovery", move || {
                    create_empty_runtime_basis(
                        &phase_app.state::<RegistryState>().runtime,
                        &phase_project,
                        &phase_change,
                        &phase_attempt,
                        next,
                    )
                    .map_err(|error| {
                        sdable_core::error::ErrorScope::named("changeStartupFailed").capture(error)
                    })
                })
                .await?;
            emit_preview_projection_invalidation(state, project_id);
            return Ok(AttemptStartOutcome {
                bindings: Vec::new(),
                published_generation: None,
            });
        }
        let node_basis = super::execution_readiness::node_execution_basis_async(state).await?;
        let mut validated = Vec::new();
        if next
            .runtime_basis(attempt_id)
            .is_none_or(|basis| next.runtime_services_stopped(&basis))
        {
            for service in &selected_services {
                validated.push(
                    super::service_material::resolve_current_service_with_node(
                        state.preview_providers.bundles(),
                        service,
                        &node_basis.command,
                    )
                    .await?,
                );
            }
        }
        let update_app = state.app_handle.clone();
        let update_project = project_id.clone();
        let update_change = attempt.change_id.clone();
        let update_attempt = attempt_id.clone();
        let update_node = node_basis.digest;
        let update_worktree = worktree_path.clone();
        control_plane::blocking::run("Attempt runtime basis commit", move || {
            update_app
                .state::<RegistryState>()
                .runtime
                .update_store(&update_project, |store| {
                    let basis = store.create_runtime_basis_with(
                        &update_project,
                        &update_change,
                        update_attempt.clone(),
                        Some(update_node),
                        now_ms(),
                        |services| {
                            services
                                .iter()
                                .map(|service| {
                                    validated
                                        .iter()
                                        .find(|resolved| resolved.id == service.id)
                                        .cloned()
                                        .ok_or_else(|| {
                                            ErrorInput::from(
                                                "Runtime Service was not validated in this startup",
                                            )
                                        })
                                })
                                .collect()
                        },
                    )?;
                    let bindings = store.begin_runtime_services(&basis, &update_worktree)?;
                    Ok((basis, bindings))
                })
        })
        .await?
    };
    if basis.effective_services.is_empty() {
        emit_preview_projection_invalidation(state, project_id);
        return Ok(AttemptStartOutcome {
            bindings: Vec::new(),
            published_generation: None,
        });
    }
    emit_preview_projection_invalidation(state, project_id);

    let node = match startup {
        Some(input) => input
            .node
            .as_ref()
            .ok_or("Runtime Service Node basis is missing")?
            .command
            .clone(),
        None => {
            super::execution_readiness::node_execution_basis_async(state)
                .await?
                .command
        }
    };
    supervisor::start_supervisor(
        state, project_id, attempt_id, execution, basis, bindings, node, lifecycle,
    )
    .await
}

pub(super) async fn adopt_explicit_runtime(
    runtime: &Arc<control_plane::preview::PreviewController>,
    attempt: &sdable_core::authority::AttemptId,
    workspace: &std::path::Path,
    input: &startup_execution::StartupInput,
    close_previous: impl std::future::Future<Output = Result<(), ErrorInput>>,
) -> Result<
    (
        sdable_core::runtime::AttemptRuntimeBasis,
        Vec<sdable_core::runtime::AttemptServiceBinding>,
    ),
    ErrorInput,
> {
    let project = &input.selection.project_id;
    let snapshot_runtime = runtime.clone();
    let snapshot_project = project.clone();
    let snapshot = control_plane::blocking::run("Explicit runtime observation", move || {
        snapshot_runtime.snapshot(&snapshot_project)
    })
    .await?;
    if snapshot.runtime_basis(attempt).is_some_and(|basis| {
        !input.reuse_runtime
            || !basis.matches_admitted_input(
                &input.selection,
                &input.services,
                input.node_basis.as_deref(),
            )
            || snapshot.runtime_services_stopped(&basis)
    }) {
        close_previous.await?;
    }
    let runtime = runtime.clone();
    let project = project.clone();
    let attempt = attempt.clone();
    let selection = input.selection.clone();
    let services = input.services.clone();
    let node_basis = input.node_basis.clone();
    let workspace = workspace.to_path_buf();
    control_plane::blocking::run("Explicit runtime admission", move || {
        runtime.update_store(&project, |store| {
            let basis = store.adopt_runtime_basis(
                &selection,
                attempt.clone(),
                services.clone(),
                node_basis.clone(),
                now_ms(),
            )?;
            let bindings = store.begin_runtime_services(&basis, &workspace)?;
            Ok((basis, bindings))
        })
    })
    .await
}

pub(super) fn create_empty_runtime_basis(
    runtime: &control_plane::preview::PreviewController,
    project_id: &ProjectId,
    change_id: &sdable_core::authority::ChangeId,
    attempt_id: &sdable_core::authority::AttemptId,
    _next: sdable_core::runtime::RuntimeStore,
) -> Result<sdable_core::runtime::AttemptRuntimeBasis, ErrorInput> {
    let created = runtime.update_store(project_id, |store| {
        let basis = store.create_runtime_basis(
            project_id,
            change_id,
            attempt_id.clone(),
            None,
            now_ms(),
        )?;
        if !basis.effective_services.is_empty() {
            return Err("Attempt runtime basis requires a Service Node foundation".into());
        }
        Ok(basis)
    })?;
    let persisted = runtime.snapshot(project_id)?;
    let basis = persisted
        .runtime_basis(attempt_id)
        .ok_or_else(|| ErrorInput::from("persisted Attempt runtime basis is missing"))?;
    if !basis.effective_services.is_empty() || basis.digest != created.digest {
        return Err(
            "persisted empty Attempt runtime basis does not match the created basis".into(),
        );
    }
    Ok(basis)
}

#[tauri::command(root = "crate")]
#[expect(
    clippy::disallowed_methods,
    reason = "The admitted Host caller retains this bounded blocking step and receives its typed completion before owner settlement."
)]
pub async fn refresh_attempt_service(
    state: State<'_, RegistryState>,
    project_id: String,
    attempt_id: String,
    service_id: String,
) -> Result<sdable_core::runtime::AttemptServiceBinding, crate::response::CommandError> {
    crate::command_error_scope!("refresh_attempt_service", async {
        let project_id = ProjectId::from(project_id);
        let attempt_id = sdable_core::authority::AttemptId::from(attempt_id);
        let service_id = sdable_core::runtime::ServiceId::parse(service_id)
            .map_err(sdable_core::error::ErrorInput::message)?;
        let fact_app = state.app_handle.clone();
        let fact_project = project_id.clone();
        let fact_attempt = attempt_id.clone();
        let fact_service = service_id.clone();
        let (snapshot, mut binding) =
            control_plane::blocking::run("Attempt service refresh facts", move || {
                let state = fact_app.state::<RegistryState>();
                runtime_attempt(&state, &fact_project, &fact_attempt)?;
                let snapshot = state.runtime.snapshot(&fact_project)?;
                let binding = snapshot
                    .binding(&fact_attempt, &fact_service)
                    .ok_or_else(|| ErrorInput::message("attempt has no service binding"))?;
                Ok((snapshot, binding))
            })
            .await?;
        if preview_runtime::binding_retains_only_history(&snapshot, &binding) {
            return Ok(preview_runtime::project_preview_binding(&snapshot, binding));
        }
        let expected = binding.clone();
        let observe_app = state.app_handle.clone();
        let observe_expected = expected.clone();
        let observed = control_plane::blocking::run("Attempt service observation", move || {
            let state = observe_app.state::<RegistryState>();
            crate::workspace_tilt::observe(&observe_expected)?
                .map(|observed| finish_service_refresh(&state, &observe_expected, &observed))
                .transpose()
        })
        .await?;
        if let Some(refreshed) = observed {
            return Ok(refreshed);
        }
        let basis = snapshot
            .runtime_basis(&attempt_id)
            .ok_or_else(|| "attempt has no runtime basis")?;
        let service = basis
            .effective_services
            .into_iter()
            .find(|service| service.id == service_id)
            .ok_or_else(|| "service is not present in the runtime basis")?;
        let provider_app = state.app_handle.clone();
        let provider_project = project_id.clone();
        let providers = control_plane::blocking::run("Attempt provider refresh facts", move || {
            provider_app
                .state::<RegistryState>()
                .project_preview_providers(&provider_project)
                .map_err(sdable_core::error::ErrorInput::message)
        })
        .await?;
        let operation_binding = binding.clone();
        let operation_service = service.clone();
        let node = super::execution_readiness::node_execution_basis_async(&state)
            .await
            .map(|basis| basis.command);
        let refreshed = tauri::async_runtime::spawn_blocking(move || match node {
            Ok(node) => providers.refresh_blocking(&operation_binding, &operation_service, &node),
            Err(error) => providers.observe_without_material(&operation_binding, error),
        })
        .await
        .map_err(|error| {
            ErrorInput::from(crate::response::unwind::tauri_join_failure(
                "refresh_attempt_service",
                error,
            ))
        })??;
        binding.endpoint = refreshed.endpoint.clone();
        binding.resource_ref = refreshed.native_surface_ref.clone();
        binding.observations = refreshed.observations;
        binding.state = refreshed.state;
        binding.last_error = refreshed.material_error.clone();
        binding.diagnostic = refreshed.material_diagnostic.clone();
        if let Some(preview) = binding
            .preview
            .as_mut()
            .filter(|_| service.presentation.is_some())
        {
            if refreshed.material_error.is_none() {
                let capability_app = state.app_handle.clone();
                let capability_project = project_id.clone();
                let capability_service = service.clone();
                preview.capabilities =
                    control_plane::blocking::run("Attempt provider capabilities", move || {
                        capability_app
                            .state::<RegistryState>()
                            .project_preview_providers(&capability_project)
                            .map_err(sdable_core::error::ErrorInput::message)?
                            .capabilities(&capability_service)
                    })
                    .await?;
            }
            preview.error = refreshed.material_error.clone();
            preview.diagnostic = refreshed.material_diagnostic.clone();
            preview.state = if binding.state == sdable_core::runtime::ServiceRuntimeState::Ready {
                sdable_core::runtime::AttemptPreviewStatus::Ready
            } else {
                sdable_core::runtime::AttemptPreviewStatus::Failed
            };
            preview.endpoint = refreshed.endpoint;
            preview.native_surface_ref = refreshed.native_surface_ref;
        }
        let finish_app = state.app_handle.clone();
        let finish_expected = expected.clone();
        let finish_binding = binding.clone();
        control_plane::blocking::run("Attempt service refresh commit", move || {
            finish_service_refresh(
                &finish_app.state::<RegistryState>(),
                &finish_expected,
                &finish_binding,
            )
        })
        .await
    })
}

#[tauri::command(root = "crate")]
pub async fn read_attempt_service_logs(
    app: tauri::AppHandle,
    project_id: String,
    attempt_id: String,
    service_id: String,
    cursors: Option<std::collections::BTreeMap<String, crate::runtime_log::LogCursor>>,
) -> Result<Option<Vec<crate::runtime_log::LogBatch>>, crate::response::CommandError> {
    crate::command_error_scope!("read_attempt_service_logs", async {
        crate::control_plane::blocking::run("Attempt log observation", move || {
            let state = app.state::<RegistryState>();
            let project = ProjectId::from(project_id);
            let attempt = sdable_core::authority::AttemptId::from(attempt_id);
            let Some(_usage) = state.runtime.observe_resources(&project, &attempt)? else {
                return Ok(None);
            };
            if !runtime_observation_available(&state, &project, &attempt, true)? {
                return Ok(None);
            }
            let service = sdable_core::runtime::ServiceId::parse(service_id)
                .map_err(sdable_core::error::ErrorInput::message)?;
            let snapshot = state.runtime.snapshot(&project)?;
            let binding = log_binding(&snapshot, &project, &attempt, &service)?;
            let providers = state
                .project_preview_providers(&project)
                .map_err(sdable_core::error::ErrorInput::message)?;
            Ok(Some(providers.logs(&binding, &cursors.unwrap_or_default())))
        })
        .await
    })
}

fn runtime_observation_available(
    state: &RegistryState,
    project: &ProjectId,
    attempt: &sdable_core::authority::AttemptId,
    require_retained_binding: bool,
) -> Result<bool, ErrorInput> {
    ensure_registered_project(state, project)?;
    let observed = state
        .change
        .authority
        .read_owned(project, |authority| {
            let record = authority.attempt(attempt)?.ok_or("attempt is not registered")?;
            if &record.project_id != project {
                return Err("attempt belongs to another project".into());
            }
            if record.state == sdable_core::authority::AttemptState::Retired {
                return Ok(None);
            }
            if record.state != sdable_core::authority::AttemptState::Bound {
                return Err("attempt worktree is not bound".into());
            }
            let scope = authority.change_snapshot(project, &record.change_id)?;
            let change = scope
                .changes()
                .find(|change| change.id == record.change_id && &change.project_id == project)
                .ok_or_else(|| {
                    sdable_core::authority::AuthorityError::ChangeNotFound(
                        record.change_id.clone(),
                    )
                })?;
            let cleanup = scope.pending_cleanup(&record.change_id).is_some();
            let accepting = scope
                .accept_progress(&record.change_id)
                .is_some_and(|progress| !progress.done);
            let completed = matches!(
                change.stage,
                sdable_core::authority::Stage::Done | sdable_core::authority::Stage::Cancelled
            );
            Ok(Some((completed, accepting, cleanup)))
        })?;
    let Some((completed, accepting, cleanup)) = observed else {
        return Ok(false);
    };
    let root = state
        .project_preview_runtime(project)
        .map_err(sdable_core::error::ErrorInput::message)?;
    if completed || crate::attempt_runtime_removal::load(&root, project, attempt)?.is_some() {
        return Ok(false);
    }
    Ok(!require_retained_binding
        || !(accepting || cleanup)
        || !state
            .runtime
            .snapshot(project)?
            .bindings_for_attempt(attempt)
            .is_empty())
}

fn log_binding(
    snapshot: &sdable_core::runtime::RuntimeStore,
    project: &ProjectId,
    attempt: &sdable_core::authority::AttemptId,
    service: &sdable_core::runtime::ServiceId,
) -> Result<sdable_core::runtime::AttemptServiceBinding, ErrorInput> {
    let binding = snapshot
        .binding(attempt, service)
        .ok_or("attempt has no service binding")?;
    if &binding.project_id != project
        || &binding.attempt_id != attempt
        || &binding.service_id != service
    {
        return Err("Service log Binding does not belong to the admitted scope".into());
    }
    Ok(binding)
}

#[cfg(test)]
mod log_tests;

#[tauri::command(root = "crate")]
pub async fn get_attempt_resource_metrics(
    state: State<'_, RegistryState>,
    project_id: String,
    attempt_id: String,
) -> Result<Option<crate::workspace_metrics::Metrics>, crate::response::CommandError> {
    crate::command_error_scope!("get_attempt_resource_metrics", async {
        let project_id = ProjectId::from(project_id);
        let attempt_id = sdable_core::authority::AttemptId::from(attempt_id);
        let check_app = state.app_handle.clone();
        let check_project = project_id.clone();
        let check_attempt = attempt_id.clone();
        let observed =
            control_plane::blocking::run("Attempt runtime observation availability", move || {
                let state = check_app.state::<RegistryState>();
                let Some(usage) = state
                    .runtime
                    .observe_resources(&check_project, &check_attempt)?
                else {
                    return Ok(None);
                };
                if !runtime_observation_available(&state, &check_project, &check_attempt, false)? {
                    return Ok(None);
                }
                let root = state
                    .project_preview_runtime(&check_project)
                    .map_err(ErrorInput::message)?;
                Ok(Some((usage, root)))
            })
            .await?;
        let Some((_usage, root)) = observed else {
            return Ok(None);
        };
        crate::workspace_tilt::metrics(&root, &project_id, &attempt_id, Some(Arc::new(_usage)))
            .await
    })
}

fn finish_service_refresh(
    state: &RegistryState,
    expected: &sdable_core::runtime::AttemptServiceBinding,
    observed: &sdable_core::runtime::AttemptServiceBinding,
) -> Result<sdable_core::runtime::AttemptServiceBinding, ErrorInput> {
    let (current, applied) = state
        .runtime
        .record_runtime_observation(expected, observed)?;
    if applied {
        emit_preview_projection_invalidation(state, &expected.project_id);
    }
    current.ok_or("attempt has no service binding")?;
    let snapshot = state.runtime.snapshot(&expected.project_id)?;
    let binding = snapshot
        .binding(&expected.attempt_id, &expected.service_id)
        .ok_or("attempt has no service binding")?;
    Ok(preview_runtime::project_preview_binding(&snapshot, binding))
}

#[cfg(test)]
mod configuration_tests;

#[expect(
    clippy::disallowed_methods,
    reason = "The admitted Host caller retains this bounded blocking step and receives its typed completion before owner settlement."
)]
async fn close_started_resources_admitted(
    state: &RegistryState,
    project: &ProjectId,
    attempt: &sdable_core::authority::AttemptId,
    lifecycle: Arc<crate::control_plane::preview::PreviewLifecycleLease>,
) -> Result<(), ErrorInput> {
    let setup_app = state.app_handle.clone();
    let setup_project = project.clone();
    let (controller, providers, root) =
        control_plane::blocking::run("Attempt close owner setup", move || {
            let state = setup_app.state::<RegistryState>();
            let providers = state
                .project_preview_providers(&setup_project)
                .map_err(ErrorInput::message)?;
            let root = state
                .project_preview_runtime(&setup_project)
                .map_err(ErrorInput::message)?;
            Ok((state.runtime.clone(), providers, root))
        })
        .await?;
    let project = project.clone();
    let attempt = attempt.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let _lifecycle = lifecycle;
        super::attempt_runtime_stop::close_attempt_services_admitted(
            &controller,
            &providers,
            &root,
            &project,
            &attempt,
            AttemptStopMode::Explicit,
            None,
        )?
        .require_settled()
        .map(|_| ())
    })
    .await
    .map_err(|error| {
        ErrorInput::from(crate::response::unwind::tauri_join_failure(
            "close_started_resources_admitted",
            error,
        ))
    })?
}

async fn compensate_failed_start(
    state: &RegistryState,
    project: &ProjectId,
    attempt: &sdable_core::authority::AttemptId,
    new_generation: Option<&PathBuf>,
    lifecycle: Arc<crate::control_plane::preview::PreviewLifecycleLease>,
    primary: &mut sdable_core::error::ScopedError,
) {
    if new_generation.is_none() {
        return;
    }
    let cleanup = close_started_resources_admitted(state, project, attempt, lifecycle).await;
    if let Err(handling) = cleanup {
        primary.handling_failed(
            sdable_core::error::ErrorScope::named("errorHandlingFailed").capture(handling),
        );
    }
}

#[expect(
    clippy::disallowed_methods,
    reason = "The admitted Host caller retains this bounded blocking step and receives its typed completion before owner settlement."
)]
pub(super) async fn compensate_started_attempt_inner(
    state: &RegistryState,
    project: &ProjectId,
    attempt: &sdable_core::authority::AttemptId,
    expected_generation: &std::path::Path,
) -> Result<(), ErrorInput> {
    let admission_app = state.app_handle.clone();
    let admission_project = project.clone();
    let admission_attempt = attempt.clone();
    let expected_generation = expected_generation.to_path_buf();
    let admitted = control_plane::blocking::run("Attempt compensation admission", move || {
        let state = admission_app.state::<RegistryState>();
        let root = state
            .project_preview_runtime(&admission_project)
            .map_err(ErrorInput::message)?;
        let providers = state
            .project_preview_providers(&admission_project)
            .map_err(ErrorInput::message)?;
        let lease = state
            .runtime
            .begin_stop_lifecycle_if(&admission_attempt, || {
                Ok(crate::workspace_tilt::recorded_generation(
                    &root,
                    &admission_project,
                    &admission_attempt,
                )?
                .as_deref()
                    == Some(expected_generation.as_path()))
            })?;
        Ok(lease.map(|lease| (root, providers, lease)))
    })
    .await?;
    let Some((root, providers, lease)) = admitted else {
        return Ok(());
    };
    emit_preview_projection_invalidation(state, project);
    let bindings_app = state.app_handle.clone();
    let bindings_project = project.clone();
    let bindings_attempt = attempt.clone();
    let bindings =
        control_plane::blocking::run("Attempt compensation binding observation", move || {
            bindings_app
                .state::<RegistryState>()
                .runtime
                .snapshot(&bindings_project)
                .map(|runtime| runtime.bindings_for_attempt(&bindings_attempt))
        })
        .await?;
    for binding in bindings {
        state.runtime.emit_activity(
            &state.app_handle,
            project,
            &sdable_core::runtime::ServiceRuntimeRef::new(
                attempt.clone(),
                binding.service_id,
            ),
        );
    }
    let controller = state.runtime.clone();
    let project = project.clone();
    let projection_project = project.clone();
    let attempt = attempt.clone();
    let outcome = tauri::async_runtime::spawn_blocking(move || {
        let _lease = lease;
        super::attempt_runtime_stop::close_attempt_services_admitted(
            &controller,
            &providers,
            &root,
            &project,
            &attempt,
            AttemptStopMode::Explicit,
            None,
        )?
        .require_settled()
    })
    .await
    .map_err(|error| {
        ErrorInput::from(crate::response::unwind::tauri_join_failure(
            "compensate_started_attempt_inner",
            error,
        ))
    })
    .and_then(|result| result);
    emit_preview_projection_invalidation(state, &projection_project);
    outcome.map(|_| ())
}
