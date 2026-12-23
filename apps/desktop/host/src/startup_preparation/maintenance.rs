use super::*;
use crate::control_plane::task_supervisor::{TaskLifetime, TaskSupervisor, supervisor};

pub(super) fn start_admitted(
    app: &tauri::AppHandle,
    sessions: Arc<crate::agent_runtime::SessionController>,
    initial_connector_check: bool,
) -> Result<(), ErrorInput> {
    let owner = supervisor(app)?;
    let sweep_app = app.clone();
    start_session_sweep(owner.clone(), sessions, move |result| match result {
        Ok(outcome) => {
            let state = sweep_app.state::<RegistryState>();
            for project in outcome.projects {
                crate::emit_session_projection_invalidation(&state, &project);
            }
            for failure in outcome.failures {
                crate::control_plane::task_supervisor::report(&sweep_app, failure);
            }
        }
        Err(error) => crate::control_plane::task_supervisor::report(
            &sweep_app,
            sdable_core::error::ErrorScope::named("agentTransportFailed").capture(error),
        ),
    })?;
    crate::commands::session_message_queue::start_maintenance(app, owner)?;
    start_warmup_maintenance(app)?;
    let state = app.state::<RegistryState>();
    if state.agent_configuration.is_available() && state.node_runtime_configuration.is_available() {
        crate::commands::agent_connector_updates::start(app.clone(), initial_connector_check)?;
    }
    Ok(())
}

fn start_warmup_maintenance(app: &tauri::AppHandle) -> Result<(), ErrorInput> {
    let owner = supervisor(app)?;
    let stopping = Arc::clone(&owner);
    let ready = crate::commands::agent_preparation::warmup_signal(app)?;
    let app = app.clone();
    owner.submit_reported(
        "agentRuntimeWarmup",
        TaskLifetime::Maintenance,
        async move {
            while !stopping.maintenance_stopping() {
                match crate::commands::agent_preparation::warmup_adapters(&app) {
                    Ok(adapters) => {
                        warmup_window(
                            adapters,
                            || stopping.maintenance_stopping(),
                            |adapter| {
                                let sessions = Arc::clone(&app.state::<RegistryState>().sessions);
                                async move {
                                    if let Err(error) =
                                        crate::commands::agent_preparation::warmup_one(
                                            sessions, adapter,
                                        )
                                        .await
                                    {
                                        let mut error = sdable_core::error::ErrorScope::named(
                                            "agentTransportFailed",
                                        )
                                        .capture(error);
                                        crate::runtime_log::host_diagnostics::record_component(
                                            &mut error,
                                            "agentWarmup",
                                        );
                                    }
                                }
                            },
                        )
                        .await;
                    }
                    Err(error) => {
                        let mut error =
                            sdable_core::error::ErrorScope::named("agentTransportFailed")
                                .capture(error);
                        crate::runtime_log::host_diagnostics::record(&mut error);
                    }
                }
                tokio::select! {
                    _ = stopping.wait_for_maintenance_stop() => break,
                    _ = ready.notified() => {},
                }
            }
            Ok(())
        },
    )?;
    Ok(())
}

async fn warmup_window<F, Fut>(adapters: Vec<String>, stopping: impl Fn() -> bool, mut run: F)
where
    F: FnMut(String) -> Fut,
    Fut: std::future::Future<Output = ()>,
{
    for adapter in adapters {
        if stopping() {
            break;
        }
        run(adapter).await;
    }
}

pub(crate) fn start_session_sweep(
    owner: Arc<TaskSupervisor>,
    sessions: Arc<crate::agent_runtime::SessionController>,
    mut receive: impl FnMut(Result<crate::agent_runtime::IdleSweepOutcome, ErrorInput>) + Send + 'static,
) -> Result<(), ErrorInput> {
    let stopping = Arc::clone(&owner);
    owner.submit_reported(
        "sessionRuntimeSweep",
        TaskLifetime::Maintenance,
        async move {
            while !stopping.maintenance_stopping() {
                tokio::select! {
                    _ = stopping.wait_for_maintenance_stop() => break,
                    _ = tokio::time::sleep(std::time::Duration::from_secs(60)) => {},
                }
                let controller = Arc::clone(&sessions);
                let result =
                    crate::control_plane::blocking::run("Session runtime sweep", move || {
                        Ok(controller.sweep())
                    })
                    .await;
                receive(result);
            }
            Ok(())
        },
    )?;
    Ok(())
}

pub(crate) async fn resume_after_cancelled_exit(app: &tauri::AppHandle) -> Result<(), ErrorInput> {
    let owner = supervisor(app)?;
    let exit = app.state::<Arc<crate::control_plane::exit::ExitCoordinator>>();
    owner
        .resume_maintenance(&exit, std::time::Duration::from_secs(10), || {
            restart_maintenance(&owner, || {
                if app.state::<StartupPreparation>().application_ready()
                    && let Some(state) = app.try_state::<RegistryState>()
                {
                    start_admitted(app, Arc::clone(&state.sessions), false)?;
                }
                Ok(())
            })
        })
        .await?;
    Ok(())
}

pub(super) fn restart_maintenance(
    owner: &crate::control_plane::task_supervisor::TaskSupervisor,
    restart: impl FnOnce() -> Result<(), ErrorInput>,
) -> Result<(), ErrorInput> {
    let result = crate::response::unwind::sync(
        "postReadyMaintenanceRecovery",
        std::panic::AssertUnwindSafe(restart),
    )
    .map_err(ErrorInput::from)
    .and_then(|result| result);
    if result.is_err() {
        owner.stop_maintenance();
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::control_plane::{exit::ExitCoordinator, task_supervisor::TaskSupervisor};
    use std::time::Duration;

    #[test]
    fn warmup_windows_revisit_adapters_in_order_and_stop_at_exit() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let seen = std::sync::Mutex::new(Vec::new());
        let stopping = std::sync::atomic::AtomicBool::new(false);
        let adapters = vec!["codex".to_owned(), "claude".to_owned()];
        runtime.block_on(warmup_window(
            adapters.clone(),
            || stopping.load(Ordering::Acquire),
            |adapter| {
                seen.lock().unwrap().push(adapter);
                std::future::ready(())
            },
        ));
        runtime.block_on(warmup_window(
            adapters,
            || stopping.load(Ordering::Acquire),
            |adapter| {
                seen.lock().unwrap().push(adapter);
                stopping.store(true, Ordering::Release);
                std::future::ready(())
            },
        ));
        assert_eq!(*seen.lock().unwrap(), vec!["codex", "claude", "codex"]);
    }

    #[test]
    fn failed_or_panicked_partial_restart_remains_retryable_without_duplicate_recovery() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        for unwind in [false, true] {
            let owner = TaskSupervisor::new(runtime.handle().clone(), || {}, |_| {});
            let exit = ExitCoordinator::default();
            owner.stop_maintenance();
            let error = runtime
                .block_on(owner.resume_maintenance(&exit, Duration::from_secs(1), || {
                    restart_maintenance(&owner, || {
                        owner.submit_reported(
                            "partial-maintenance",
                            TaskLifetime::Maintenance,
                            async { Ok(()) },
                        )?;
                        if unwind {
                            panic!("partial restart unwind");
                        }
                        Err(APP_SCOPE.message("restart failed").into())
                    })
                }))
                .unwrap_err();
            assert!(!APP_SCOPE.capture(error).technical_detail.is_empty());
            assert!(owner.maintenance_stopping());
            assert!(
                runtime
                    .block_on(owner.resume_maintenance(&exit, Duration::from_secs(1), || {
                        restart_maintenance(&owner, || Ok(()))
                    }))
                    .unwrap()
            );
            assert!(
                !runtime
                    .block_on(
                        owner.resume_maintenance(&exit, Duration::from_secs(1), || panic!(
                            "duplicate restart"
                        ))
                    )
                    .unwrap()
            );
        }
    }
}
