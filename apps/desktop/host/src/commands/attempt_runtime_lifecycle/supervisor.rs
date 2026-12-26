use super::*;

pub(in crate::commands) async fn start_supervisor(
    state: &RegistryState,
    project_id: &ProjectId,
    attempt_id: &sdable_core::authority::AttemptId,
    execution: &mut control_plane::managed_execution::ManagedExecution<'_>,
    basis: sdable_core::runtime::AttemptRuntimeBasis,
    bindings: Vec<sdable_core::runtime::AttemptServiceBinding>,
    node: PathBuf,
    lifecycle: Arc<crate::control_plane::preview::PreviewLifecycleLease>,
) -> Result<AttemptStartOutcome, startup_execution::StartupFailure> {
    state.application_configuration.require_preview()?;
    let setup_app = state.app_handle.clone();
    let setup_project = project_id.clone();
    let setup_attempt = attempt_id.clone();
    let (runtime_root, tilt_binary, preparation) =
        control_plane::blocking::run("Supervisor preparation observation", move || {
            let state = setup_app.state::<RegistryState>();
            let runtime_root = state
                .project_preview_runtime(&setup_project)
                .map_err(ErrorInput::message)?;
            let tilt_binary = crate::base_component::ManagedComponent::tilt_for_state(&state)?
                .entry()?
                .ok_or("Tilt asset changed after startup admission")?;
            let preparation = state
                .runtime
                .snapshot(&setup_project)?
                .workspace_preparation(&setup_attempt)
                .ok_or("Workspace preparation receipt is missing")?;
            Ok((runtime_root, tilt_binary, preparation))
        })
        .await?;
    let spec = crate::workspace_tilt::RunSpec {
        tilt_binary,
        runtime_root: runtime_root.clone(),
        node,
        preparation,
        directory: PathBuf::new(),
        services: basis.effective_services.clone(),
        bindings,
    };
    let original_bindings = spec.bindings.clone();
    let before_root = runtime_root.clone();
    let before_project = project_id.clone();
    let before_attempt = attempt_id.clone();
    let before_generation =
        control_plane::blocking::run("Supervisor previous generation observation", move || {
            crate::workspace_tilt::recorded_generation(
                &before_root,
                &before_project,
                &before_attempt,
            )
        })
        .await?;
    let bundle_root = state
        .preview_providers
        .bundles()
        .installation_root()
        .to_owned();
    let (task, mut receiver) =
        crate::control_plane::preview::progress::start(spec, bundle_root, Arc::clone(&lifecycle));
    let mut observed_bindings = Vec::new();
    let mut observe = |event: &crate::workspace_tilt::Progress| -> Result<(), ErrorInput> {
        if let Some(service_id) = event.0.strip_prefix("service:")
            && let Some(binding) = original_bindings
                .iter()
                .find(|binding| binding.service_id.as_str() == service_id)
        {
            observed_bindings.push(binding.clone());
        }
        Ok(())
    };
    let projection_errors = execution
        .drain_domain_progress(&mut receiver, &mut observe)
        .await;
    let projection_app = state.app_handle.clone();
    let projection_project = project_id.clone();
    let projection_basis = basis.clone();
    let persistence =
        crate::control_plane::blocking::run("Supervisor progress persistence", move || {
            let state = projection_app.state::<RegistryState>();
            for binding in observed_bindings {
                let Some(observed) = crate::workspace_tilt::observe(&binding)? else {
                    continue;
                };
                state.runtime.update_store(&projection_project, |store| {
                    store.publish_runtime_services(&projection_basis, &[observed])?;
                    Ok(())
                })?;
            }
            Ok(())
        })
        .await;
    if persistence.is_ok() {
        emit_preview_projection_invalidation(state, project_id);
    }
    let mut outcome = task
        .await
        .map_err(|error| {
            ErrorInput::from(crate::response::unwind::tauri_join_failure(
                "start_attempt_services_inner",
                error,
            ))
        })
        .and_then(|result| result)
        .map_err(|error| {
            sdable_core::error::ErrorScope::named("previewServiceStartupFailed").capture(error)
        });
    let mut observed_failure = outcome.as_ref().ok().and_then(|bindings| bindings.iter()
        .find(|binding| binding.state == sdable_core::runtime::ServiceRuntimeState::Failed))
        .map(|failed| {
            if let Some(error) = failed.diagnostic.as_ref().and_then(crate::response::error_from_response) {
                return error;
            }
            let mut error = sdable_core::error::ErrorScope::named("previewServiceStartupFailed")
                .message(failed.last_error.clone().unwrap_or_else(|| "startup failed".into()));
            error.context = serde_json::json!({"serviceId": failed.service_id, "attemptId": attempt_id, "service": failed});
            error
        });
    for handling in projection_errors {
        let handling =
            sdable_core::error::ErrorScope::named("errorHandlingFailed").capture(handling);
        match &mut outcome {
            Err(primary) => primary.handling_failed(handling),
            Ok(_) => match &mut observed_failure {
                Some(primary) => primary.handling_failed(handling),
                None => observed_failure = Some(handling),
            },
        }
    }
    if let Err(handling) = persistence {
        let handling =
            sdable_core::error::ErrorScope::named("errorHandlingFailed").capture(handling);
        match &mut outcome {
            Err(primary) => primary.handling_failed(handling),
            Ok(_) => match &mut observed_failure {
                Some(primary) => primary.handling_failed(handling),
                None => observed_failure = Some(handling),
            },
        }
    }
    let generation_root = runtime_root.clone();
    let generation_project = project_id.clone();
    let generation_attempt = attempt_id.clone();
    let generation = control_plane::blocking::run("Supervisor generation observation", move || {
        crate::workspace_tilt::recorded_generation(
            &generation_root,
            &generation_project,
            &generation_attempt,
        )
    })
    .await;
    let new_generation = match generation {
        Ok(after) => after.filter(|after| Some(after) != before_generation.as_ref()),
        Err(handling) => {
            let handling =
                sdable_core::error::ErrorScope::named("errorHandlingFailed").capture(handling);
            if let Err(primary) = &mut outcome {
                primary.handling_failed(handling);
            } else if let Some(primary) = &mut observed_failure {
                primary.handling_failed(handling);
            } else {
                observed_failure = Some(handling);
            }
            None
        }
    };
    let started = match outcome {
        Ok(bindings) => bindings,
        Err(mut error) => {
            let record_app = state.app_handle.clone();
            let record_project = project_id.clone();
            let record_attempt = attempt_id.clone();
            let record_basis = basis.clone();
            let record_bindings = original_bindings.clone();
            let record_generation = new_generation.clone();
            let detail = error.technical_detail.clone();
            let record: Result<(), ErrorInput> =
                control_plane::blocking::run("Supervisor failure projection", move || {
                    record_app.state::<RegistryState>().runtime.update_store(
                        &record_project,
                        |next| {
                            let mut failed = Vec::new();
                            for original in &record_bindings {
                                let mut current =
                                    next.binding(&record_attempt, &original.service_id).ok_or(
                                        "Startup Binding disappeared before failure projection",
                                    )?;
                                if current.runtime_revision != record_basis.runtime_revision
                                    || current.runtime_basis_digest != record_basis.digest
                                {
                                    return Err(
                                        "Startup Binding no longer belongs to this invocation"
                                            .into(),
                                    );
                                }
                                current.state = sdable_core::runtime::ServiceRuntimeState::Failed;
                                current.failure_kind = Some(
                                    sdable_core::runtime::ServiceFailureKind::OrchestratorFailed,
                                );
                                current.last_error = Some(detail.clone());
                                if let Some(directory) = &record_generation {
                                    current.orchestration_directory = Some(directory.clone());
                                }
                                failed.push(current);
                            }
                            next.publish_runtime_services(&record_basis, &failed)?;
                            Ok(())
                        },
                    )
                })
                .await;
            if let Err(handling) = record {
                error.handling_failed(
                    sdable_core::error::ErrorScope::named("errorHandlingFailed").capture(handling),
                );
            }
            compensate_failed_start(
                state,
                project_id,
                attempt_id,
                new_generation.as_ref(),
                Arc::clone(&lifecycle),
                &mut error,
            )
            .await;
            emit_preview_projection_invalidation(state, project_id);
            return Err(error.into());
        }
    };
    let record_app = state.app_handle.clone();
    let record_project = project_id.clone();
    let record_basis = basis.clone();
    let record_started = started.clone();
    let record = control_plane::blocking::run("Supervisor result projection", move || {
        record_app
            .state::<RegistryState>()
            .runtime
            .update_store(&record_project, |store| {
                store.publish_runtime_services(&record_basis, &record_started)?;
                Ok(())
            })
    })
    .await;
    if let Some(mut primary) = observed_failure {
        if let Err(handling) = record {
            primary.handling_failed(
                sdable_core::error::ErrorScope::named("errorHandlingFailed").capture(handling),
            );
        } else {
            emit_preview_projection_invalidation(state, project_id);
        }
        compensate_failed_start(
            state,
            project_id,
            attempt_id,
            new_generation.as_ref(),
            Arc::clone(&lifecycle),
            &mut primary,
        )
        .await;
        return Err(primary.into());
    }
    if let Err(recording) = record {
        let mut primary =
            sdable_core::error::ErrorScope::named("errorHandlingFailed").capture(recording);
        compensate_failed_start(
            state,
            project_id,
            attempt_id,
            new_generation.as_ref(),
            Arc::clone(&lifecycle),
            &mut primary,
        )
        .await;
        return Err(primary.into());
    }
    let bindings = started;
    emit_preview_projection_invalidation(state, project_id);
    Ok(AttemptStartOutcome {
        bindings,
        published_generation: new_generation,
    })
}
