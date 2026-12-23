use super::*;
use crate::control_plane::task_supervisor::TaskOutcome;
use crate::control_plane::task_supervisor::{TaskLifetime, report, supervisor};

impl StartupPreparation {
    fn retain_application_activation(
        &self,
        payload: (bool, Arc<crate::agent_runtime::SessionController>),
    ) -> Result<(), AppError> {
        let mut pending = self
            .pending_application_activation
            .lock()
            .map_err(|_| APP_SCOPE.message("application activation owner lock poisoned"))?;
        if pending.is_some() {
            return Err(APP_SCOPE.message("application activation result already retained"));
        }
        *pending = Some(payload);
        Ok(())
    }
    fn commit_application_activation(
        &self,
        exit: &crate::control_plane::exit::ExitCoordinator,
        register: impl FnOnce(&Arc<crate::agent_runtime::SessionController>) -> Result<(), ErrorInput>,
    ) -> Result<Option<(PreparationSnapshot, bool, Result<(), ErrorInput>)>, ErrorInput> {
        exit.admit(|| {
            let mut pending = self
                .pending_application_activation
                .lock()
                .map_err(|_| "application activation owner lock poisoned")?;
            let Some((_, sessions)) = pending.as_ref() else {
                return Ok(None);
            };
            let snapshot = self.finish_application(None).map_err(ErrorInput::from)?;
            let maintenance = register(sessions);
            let (configuration_ready, _) = pending.take().expect("pending activation");
            Ok(Some((snapshot, configuration_ready, maintenance)))
        })
    }

    pub(crate) fn resume_completed_activation(app: &tauri::AppHandle) -> Result<(), ErrorInput> {
        let owner = app.state::<StartupPreparation>();
        let exit = app.state::<Arc<crate::control_plane::exit::ExitCoordinator>>();
        let completed = owner.commit_application_activation(&exit, |sessions| {
            let supervisor = supervisor(app).map_err(ErrorInput::from)?;
            if supervisor.maintenance_stopping() {
                Ok(())
            } else {
                super::maintenance::restart_maintenance(&supervisor, || {
                    super::maintenance::start_admitted(app, Arc::clone(sessions), true)
                })
            }
        });
        let completed = match completed {
            Err(error) if crate::response::NotAdmitted::in_input(&error).is_some() => return Ok(()),
            other => other?,
        };
        if let Some((snapshot, configuration_ready, maintenance)) = completed {
            if let Err(error) = Self::emit_terminal(app, snapshot, None) {
                report(app, error);
            }
            let mut diagnostics = Vec::new();
            startup::capture_result(
                &mut diagnostics,
                "project-removal-recovery",
                "start",
                || Self::start_pending_removals(app),
            );
            if configuration_ready {
                crate::commands::agent_model_discovery::start_connections(app.clone());
                startup::capture_result(
                    &mut diagnostics,
                    "agentConnectionFirstDiscovery",
                    "start",
                    || crate::commands::agent_availability::after_ready(app),
                );
            }
            startup::capture_result(&mut diagnostics, "post-ready-recovery", "start", || {
                maintenance
            });
            if let Some(shared) = app.try_state::<startup::StartupDiagnostics>() {
                shared.append_preparation(app, diagnostics);
            }
        }
        Ok(())
    }
    pub(crate) fn start_application(app: tauri::AppHandle) {
        let coordinator = app.state::<Arc<crate::control_plane::exit::ExitCoordinator>>();
        if let Err(error) = coordinator.admit(|| Self::launch_application(app.clone())) {
            if crate::response::NotAdmitted::in_input(&error).is_some() {
                return;
            }
            let error = APP_SCOPE.capture(error);
            app.state::<StartupPreparation>()
                .publish_application(&app, |snapshot| snapshot.finish(Some(error.clone())));
            report(&app, error);
        }
    }

    pub(super) fn launch_application(app: tauri::AppHandle) -> Result<(), ErrorInput> {
        #[cfg(feature = "native-acceptance-test-support")]
        if let Some(retry) = app.try_state::<super::recovery::probe::ProbeRetry>() {
            return retry.launch(app.clone());
        }
        Self::launch_application_with(
            app,
            |app| {
                app.path()
                    .app_data_dir()
                    .map_err(|error| APP_SCOPE.source(error))
            },
            app_initialization::initialize,
        )
    }

    #[expect(
        clippy::disallowed_methods,
        reason = "The admitted Host caller retains this bounded blocking step and receives its typed completion before owner settlement."
    )]
    pub(crate) fn launch_application_with(
        app: tauri::AppHandle,
        data_root: impl FnOnce(&tauri::AppHandle) -> Result<std::path::PathBuf, AppError>
        + Send
        + 'static,
        initialize: impl FnOnce(
            &tauri::AppHandle,
            &mut Vec<startup::StartupDiagnostic>,
            crate::application_storage::OpenedApplication,
        ) -> Result<RegistryState, AppError>
        + Send
        + 'static,
    ) -> Result<(), ErrorInput> {
        let owner = app.state::<StartupPreparation>();
        let receiver = supervisor(&app)?;
        let work_app = app.clone();
        let settle_app = app.clone();
        owner.active.fetch_add(1, Ordering::AcqRel);
        let submitted = receiver.submit(
            "applicationPreparation",
            TaskLifetime::Work,
            async move {
                let app = work_app;
                let result = tauri::async_runtime::spawn_blocking(move || {
                    let owner = app.state::<StartupPreparation>();
                    let mut diagnostics = Vec::new();
                    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        owner.publish_application(&app, |snapshot| snapshot.lifecycle("Preparing"));
                        let root = data_root(&app)?;
                        let opened = crate::application_storage::open_application_with_git(
                            &root,
                            &app.state::<Arc<crate::git::Git>>(),
                            &mut |phase| {
                                if owner.exit_requested.load(Ordering::Acquire) {
                                    return Err(APP_SCOPE
                                        .message("preparation paused for application exit"));
                                }
                                owner.publish_application(&app, |snapshot| {
                                    snapshot.advance(phase_name(phase))
                                });
                                Ok(())
                            },
                            &mut |object| {
                                owner.publish_application(&app, |snapshot| {
                                    snapshot.set_object(object)
                                });
                                Ok(())
                            },
                        )?;
                        super::recovery::discover_registered(
                            &root,
                            &app.state::<Arc<crate::git::Git>>(),
                            &mut diagnostics,
                        )?;
                        startup::capture_result(
                            &mut diagnostics,
                            "preview-bundles",
                            "prepare",
                            || {
                                crate::preview_bundle::prepare_installations(
                                    &root.join("preview-runtime/bundles"),
                                )
                            },
                        );
                        if owner.exit_requested.load(Ordering::Acquire) {
                            return Err(
                                APP_SCOPE.message("preparation paused for application exit")
                            );
                        }
                        owner
                            .publish_application(&app, |snapshot| snapshot.lifecycle("Activating"));
                        let state = startup::initialize(&mut diagnostics, |diagnostics| {
                            initialize(&app, diagnostics, opened)
                        })?;
                        let configuration_ready = state.agent_configuration.is_available()
                            && state.node_runtime_configuration.is_available()
                            && state.agent_availability_confirmations.is_available();
                        let sweep_runtime = Arc::clone(&state.sessions);
                        if !app.manage(state) {
                            return Err(APP_SCOPE.message(
                        "Business state was already published during application preparation",
                    ));
                        }
                        Ok((configuration_ready, sweep_runtime))
                    }))
                    .unwrap_or_else(|payload| Err(panic_error(payload)));
                    (outcome, diagnostics)
                })
                .await
                .map_err(|error| {
                    crate::response::unwind::tauri_join_failure(
                        "applicationPreparationWorker",
                        error,
                    )
                });
                let primary = match &result {
                    Ok((outcome, _)) => outcome.as_ref().err().cloned(),
                    Err(error) => Some(error.clone()),
                };
                TaskOutcome::with_primary(result, primary)
            },
            move |outcome| async move {
                let app = settle_app;
                let owner = app.state::<StartupPreparation>();
                let _active = ActivePreparation(&owner.active);
                let (mut outcome, diagnostics) = match outcome.and_then(|result| result) {
                    Ok(outcome) => outcome,
                    Err(error) => (Err(error), Vec::new()),
                };
                if let Err(error) = outcome.as_mut() {
                    crate::runtime_log::host_diagnostics::record(error);
                }
                if let Some(shared) = app.try_state::<startup::StartupDiagnostics>() {
                    shared.replace_preparation(&app, diagnostics);
                }
                match outcome {
                    Err(error) => owner.settle_application(&app, Some(error)),
                    Ok(payload) => {
                        owner.retain_application_activation(payload)?;
                        Self::resume_completed_activation(&app)
                            .map_err(|error| APP_SCOPE.capture(error))
                    }
                }
            },
        );
        if let Err(error) = submitted {
            owner.active.fetch_sub(1, Ordering::AcqRel);
            return Err(error.into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
