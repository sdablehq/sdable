use super::*;
use crate::agent_connectors::{
    npm_directory,
    updates::{ConnectorUpdateBasis, ConnectorUpdateOwner, ConnectorUpdateState},
};
use crate::control_plane::exit::ExitCoordinator;
use crate::control_plane::task_supervisor::TaskOutcome;
use crate::control_plane::task_supervisor::{TaskLifetime, supervisor};
use sdable_core::error::{ErrorInput, ErrorScope, ScopedError};
use std::{
    future::Future,
    panic::AssertUnwindSafe,
    sync::{
        Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    time::Instant,
};

const SCOPE: ErrorScope = ErrorScope::named("connectorCatalogRead");

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |time| time.as_secs())
}
fn connector_npm(
    runtime: &sdable_core::openspec::OpenSpecRuntimeStatus,
) -> Result<std::path::PathBuf, ErrorInput> {
    runtime
        .node
        .npm
        .as_ref()
        .map(|npm| std::path::PathBuf::from(&npm.command))
        .ok_or_else(|| "The selected Node runtime does not provide npm".into())
}
struct CheckGuard<'a>(&'a std::sync::atomic::AtomicBool);
impl Drop for CheckGuard<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

pub(crate) fn refresh(app: tauri::AppHandle, force: bool) {
    let work_app = app.clone();
    let submitted = supervisor(&app)
        .map_err(ErrorInput::from)
        .and_then(|owner| {
            let state = app.state::<RegistryState>();
            owner.submit_top_level(
                &state.exit_coordinator,
                "agentConnectorCheck",
                async move {
                    let result = check(work_app, force).await;
                    let primary = result.as_ref().err().and_then(|error| {
                        crate::response::NotAdmitted::in_input(error)
                            .is_none()
                            .then(|| crate::response::transport_error(SCOPE, error.clone()))
                    });
                    TaskOutcome::with_primary(result, primary)
                },
                |outcome| async move {
                    match outcome
                        .map_err(ErrorInput::from)
                        .and_then(std::convert::identity)
                    {
                        Ok(_) => Ok(()),
                        Err(error) if crate::response::NotAdmitted::in_input(&error).is_some() => {
                            Ok(())
                        }
                        Err(error) => Err(crate::response::transport_error(SCOPE, error)),
                    }
                },
            )
        });
    if let Err(error) = submitted {
        if crate::response::NotAdmitted::in_input(&error).is_none() {
            crate::control_plane::task_supervisor::report(
                &app,
                crate::response::transport_error(SCOPE, error),
            );
        }
    }
}

async fn check(
    app: tauri::AppHandle,
    force: bool,
) -> Result<Vec<ConnectorUpdateState>, ErrorInput> {
    let result = check_inner(app.clone(), force).await;
    if result
        .as_ref()
        .err()
        .is_some_and(|error| crate::response::NotAdmitted::in_input(error).is_some())
    {
        return result;
    }
    let result = result.map_err(|error| crate::response::transport_error(SCOPE, error));
    project_check(result, || {
        let _ = app.emit(super::agent_model_discovery::CHANGED, ());
    })
    .map_err(ErrorInput::from)
}

fn project_check<T>(
    result: Result<T, ScopedError>,
    publish: impl FnOnce(),
) -> Result<T, ScopedError> {
    let publication =
        crate::response::unwind::sync("connectorCheckProjection", AssertUnwindSafe(publish));
    match (result, publication) {
        (Err(mut primary), Err(handling)) => {
            primary.handling_failed(handling);
            Err(primary)
        }
        (Err(primary), _) => Err(primary),
        (Ok(_), Err(handling)) => Err(handling),
        (Ok(value), Ok(())) => Ok(value),
    }
}

async fn receive_check<T>(
    checking: &AtomicBool,
    owner: &Mutex<ConnectorUpdateOwner>,
    revision: u64,
    current: &AtomicU64,
    work: impl Future<Output = Result<T, ErrorInput>>,
) -> Result<T, ScopedError> {
    let _guard = CheckGuard(checking);
    let outcome = crate::response::unwind::future("agentConnectorCheck", AssertUnwindSafe(work))
        .await
        .map_err(ErrorInput::from)
        .and_then(std::convert::identity)
        .map_err(|error| SCOPE.capture(error));
    match outcome {
        Ok(value) => Ok(value),
        Err(mut primary) => {
            let handled = crate::response::unwind::sync(
                "connectorCheckFailureSettlement",
                AssertUnwindSafe(|| -> Result<(), ErrorInput> {
                    let mut owner = owner
                        .lock()
                        .map_err(|_| "Connector observation lock poisoned")?;
                    if current.load(Ordering::SeqCst) == revision {
                        owner.failed(primary.clone().into(), now());
                    } else {
                        owner
                            .unavailable("The Connector check basis changed during a failed check");
                    }
                    Ok(())
                }),
            );
            match handled {
                Ok(Ok(())) => {}
                Ok(Err(handling)) => primary
                    .handling_failed(ErrorScope::named("errorHandlingFailed").capture(handling)),
                Err(handling) => primary.handling_failed(handling),
            }
            Err(primary)
        }
    }
}

fn observed_bases(
    state: &RegistryState,
    configuration: &agents::AgentConfiguration,
    digest: &str,
) -> Result<BTreeMap<String, ConnectorUpdateBasis>, ErrorInput> {
    let confirmations = state.agent_availability_confirmations.verified()?;
    Ok(["codex", "claude"]
        .into_iter()
        .map(|adapter| {
            let selected_client = confirmations
                .runtime_identity(configuration, adapter)
                .ok()
                .and_then(crate::agent_connectors::ConnectorClientIdentity::observed);
            (
                adapter.into(),
                ConnectorUpdateBasis {
                    node_digest: digest.into(),
                    selected_client,
                },
            )
        })
        .collect())
}

async fn check_inner(
    app: tauri::AppHandle,
    force: bool,
) -> Result<Vec<ConnectorUpdateState>, ErrorInput> {
    let state = app.state::<RegistryState>();
    if !force
        && !state
            .connector_updates
            .lock()
            .map_err(|_| "Connector observation lock poisoned")?
            .needs_check(
                state
                    .application_configuration
                    .connectors
                    .check_interval_seconds,
                now(),
            )
    {
        return Ok(state
            .connector_updates
            .lock()
            .map_err(|_| "Connector observation lock poisoned")?
            .snapshot());
    }
    let admitted = state
        .exit_coordinator
        .admit(|| Ok(!state.connector_update_checking.swap(true, Ordering::SeqCst)))?;
    if !admitted {
        return Ok(state
            .connector_updates
            .lock()
            .map_err(|_| "Connector observation lock poisoned")?
            .snapshot());
    }
    let revision = state.agent_availability_generation.load(Ordering::SeqCst);
    receive_check(
        &state.connector_update_checking,
        &state.connector_updates,
        revision,
        &state.agent_availability_generation,
        async {
            state
                .connector_updates
                .lock()
                .map_err(|_| "Connector observation lock poisoned")?
                .begin(revision, BTreeMap::new());
            let _ = app.emit(super::agent_model_discovery::CHANGED, ());
            let runtime = super::execution_readiness::read_runtime_for_state_async(&state).await?;
            let Some(node_basis) = runtime.execution_basis.as_ref() else {
                let mut owner = state
                    .connector_updates
                    .lock()
                    .map_err(|_| "Connector observation lock poisoned")?;
                owner.unavailable(
                    "Prepare a supported Node runtime before checking Connector updates",
                );
                return Ok(owner.snapshot());
            };
            let npm = match connector_npm(&runtime) {
                Ok(npm) => npm,
                Err(error) => {
                    let mut owner = state
                        .connector_updates
                        .lock()
                        .map_err(|_| "Connector observation lock poisoned")?;
                    let reason = error.as_error().to_string();
                    owner.unavailable(&reason);
                    return Ok(owner.snapshot());
                }
            };
            let node = node_basis.command.clone();
            let node_digest = node_basis.digest.clone();
            let configuration = state.agent_configuration.verified()?.clone();
            let connector_configuration = state.application_configuration.connectors.clone();
            let bases = observed_bases(&state, &configuration, &node_digest)?;
            state
                .connector_updates
                .lock()
                .map_err(|_| "Connector observation lock poisoned")?
                .set_bases(revision, bases);
            let directory =
                npm_directory::read_directory(&connector_configuration, &npm, &node).await;
            let current_runtime =
                super::execution_readiness::read_runtime_for_state_async(&state).await?;
            let Some(current_node) = current_runtime.execution_basis else {
                let mut owner = state
                    .connector_updates
                    .lock()
                    .map_err(|_| "Connector observation lock poisoned")?;
                owner.unavailable("The Node execution basis became unavailable during the check");
                return Ok(owner.snapshot());
            };
            let current_configuration = state.agent_configuration.verified()?.clone();
            let current_bases =
                observed_bases(&state, &current_configuration, &current_node.digest)?;
            let current = state.agent_availability_generation.load(Ordering::SeqCst);
            {
                let mut owner = state
                    .connector_updates
                    .lock()
                    .map_err(|_| "Connector observation lock poisoned")?;
                let matches = owner.bases_match(&current_bases);
                let stored = matches
                    && owner.finish(
                        revision,
                        current,
                        &state.agent_connector_root,
                        directory,
                        now(),
                    );
                if !stored {
                    owner.unavailable(
                        "The Connector execution basis changed; checking will restart",
                    );
                }
            }
            Ok(state
                .connector_updates
                .lock()
                .map_err(|_| "Connector observation lock poisoned")?
                .snapshot())
        },
    )
    .await
    .map_err(ErrorInput::from)
}

#[tauri::command(root = "crate")]
pub async fn get_agent_connector_updates(
    app: tauri::AppHandle,
) -> Result<Vec<ConnectorUpdateState>, crate::response::CommandError> {
    crate::command_error_scope!("connectorCatalogRead", async { check(app, false).await })
}

#[tauri::command(root = "crate")]
pub async fn check_agent_connector_updates(
    app: tauri::AppHandle,
) -> Result<Vec<ConnectorUpdateState>, crate::response::CommandError> {
    crate::command_error_scope!("connectorCatalogRead", async { check(app, true).await })
}

pub(crate) fn start(app: tauri::AppHandle, initial_check: bool) -> Result<(), ErrorInput> {
    let owner = supervisor(&app)?;
    let stopping = Arc::clone(&owner);
    owner
        .submit_reported(
            "agentConnectorPeriodicChecks",
            TaskLifetime::Maintenance,
            async move {
                if initial_check {
                    refresh(app.clone(), true);
                }
                let exit = app.state::<RegistryState>().exit_coordinator.clone();
                run_periodic_checks(
                    &exit,
                    || stopping.maintenance_stopping(),
                    || refresh(app.clone(), false),
                )
                .await;
                Ok(())
            },
        )
        .map_err(ErrorInput::from)
}

async fn run_periodic_checks(
    exit: &ExitCoordinator,
    stopping: impl Fn() -> bool,
    mut refresh: impl FnMut(),
) {
    while !stopping() {
        for _ in 0..60 {
            tokio::time::sleep(std::time::Duration::from_secs(1)).await;
            if stopping() {
                return;
            }
        }
        if exit.admit(|| Ok(())).is_ok() {
            refresh();
        }
    }
}

#[cfg(test)]
mod tests;

pub(crate) async fn wait_settled(
    state: &RegistryState,
    generation: u64,
    deadline: std::time::Instant,
) -> crate::control_plane::shutdown::CloseReport {
    crate::control_plane::shutdown::wait_generation_settled(
        &state.connector_update_checking,
        &state.agent_availability_generation,
        generation,
        deadline,
    )
    .await
}

fn current_basis_blocking(
    app: &tauri::AppHandle,
    adapter: &str,
) -> Result<ConnectorUpdateBasis, ErrorInput> {
    let state = app.state::<RegistryState>();
    let configuration = state.agent_configuration.verified()?;
    let node = state.node_runtime_configuration.verified()?;
    current_basis_for_inputs(
        &configuration,
        &node,
        &*state.agent_availability_confirmations.verified()?,
        adapter,
    )
}

fn current_basis_for_inputs(
    configuration: &agents::AgentConfiguration,
    node_configuration: &sdable_core::node_runtime::NodeRuntimeConfiguration,
    confirmations: &super::agent_availability::RuntimeEntries,
    adapter: &str,
) -> Result<ConnectorUpdateBasis, ErrorInput> {
    let node = super::execution_readiness::node_execution_basis_for_configuration_blocking(
        node_configuration,
    )?;
    let selected_client = confirmations
        .runtime_identity(configuration, adapter)
        .ok()
        .and_then(crate::agent_connectors::ConnectorClientIdentity::observed);
    Ok(ConnectorUpdateBasis {
        node_digest: node.digest,
        selected_client,
    })
}

pub(crate) fn publish_for_current_inputs<T>(
    sessions: &crate::agent_runtime::SessionController,
    agent_configuration: &crate::config_store::ConfigurationStore<agents::AgentConfiguration>,
    node_configuration: &crate::config_store::ConfigurationStore<
        sdable_core::node_runtime::NodeRuntimeConfiguration,
    >,
    confirmations: &super::agent_availability::RuntimeEntryStore,
    adapter: &str,
    expected_basis: &ConnectorUpdateBasis,
    publish: impl FnOnce() -> Result<T, ErrorInput>,
) -> Result<T, ErrorInput> {
    sessions.with_idle_connector_inputs(
        adapter,
        || {
            let configuration = agent_configuration.verified()?;
            let node = node_configuration.verified()?;
            let basis = current_basis_for_inputs(
                &configuration,
                &node,
                &*confirmations.verified()?,
                adapter,
            )?;
            Ok((configuration, node, basis))
        },
        |(_configuration, _node, basis)| {
            if basis != *expected_basis {
                return Err("Connector execution basis changed before publication".into());
            }
            publish()
        },
    )
}

#[tauri::command(root = "crate")]
pub async fn install_agent_connector(
    app: tauri::AppHandle,
    adapter: String,
    confirmation_token: String,
) -> Result<crate::agent_connectors::AgentConnectorStatus, crate::response::CommandError> {
    crate::command_error_scope!("install_agent_connector", async {
        let state = app.state::<RegistryState>();
        let candidate = state
            .connector_updates
            .lock()
            .map_err(|_| "Connector observation lock poisoned")?
            .begin_install(&adapter, &confirmation_token)?;
        let _ = app.emit(super::agent_model_discovery::CHANGED, ());
        let previous_artifact =
            crate::agent_connectors::installed_artifact(&state.agent_connector_root, &adapter);
        let result = async {
            let preparation_app = app.clone();
            let (node, npm) =
                crate::control_plane::blocking::run("Connector runtime preparation", move || {
                    let state = preparation_app.state::<RegistryState>();
                    let runtime = read_runtime_for_state(&state)?;
                    let node = runtime
                        .execution_basis
                        .as_ref()
                        .ok_or("Prepare a supported Node runtime")?
                        .command
                        .clone();
                    let npm = connector_npm(&runtime)?;
                    Ok((node, npm))
                })
                .await?;
            let identity_app = app.clone();
            let identity_adapter = adapter.clone();
            let publication_app = app.clone();
            let publication_adapter = adapter.clone();
            let expected_basis = candidate.basis.clone();
            let recheck_candidate = candidate.clone();
            let recheck_configuration = state.application_configuration.connectors.clone();
            let recheck_npm = npm.clone();
            let recheck_node = node.clone();
            let recheck_basis_app = app.clone();
            let recheck_basis_adapter = adapter.clone();
            crate::agent_connectors::install_selected(
                &state.agent_connector_root,
                &candidate,
                &state.application_configuration.connectors,
                &npm,
                &node,
                move || current_basis_blocking(&identity_app, &identity_adapter),
                move |publish| {
                    let state = publication_app.state::<RegistryState>();
                    let maintenance = state
                        .sessions
                        .begin_connector_maintenance(&publication_adapter)?;
                    let deadline = Instant::now()
                        + std::time::Duration::from_secs(CONNECTOR_RELEASE_WAIT_SECONDS);
                    let result = (|| -> Result<(), ErrorInput> {
                        wait_for_connector_release(
                            &publication_app,
                            &state,
                            &publication_adapter,
                            deadline,
                        )?;
                        let basis =
                            current_basis_blocking(&recheck_basis_app, &recheck_basis_adapter)?;
                        crate::agent_connectors::recheck_selected_candidate_blocking(
                            &recheck_candidate,
                            &recheck_configuration,
                            &recheck_npm,
                            &recheck_node,
                            &basis,
                        )?;
                        ensure_connector_wait_not_cancelled(&state, &publication_adapter)?;
                        let commit_sessions = std::sync::Arc::clone(&state.sessions);
                        let commit_root = state.agent_connector_root.clone();
                        let commit_adapter = publication_adapter.clone();
                        publish_for_current_inputs(
                            &state.sessions,
                            &state.agent_configuration,
                            &state.node_runtime_configuration,
                            &state.agent_availability_confirmations,
                            &publication_adapter,
                            &expected_basis,
                            move || {
                                publish()?;
                                let next = crate::agent_connectors::installed_artifact(
                                    &commit_root,
                                    &commit_adapter,
                                );
                                commit_sessions.commit_connector_artifact(&commit_adapter, next)?;
                                Ok(())
                            },
                        )
                    })();
                    drop(maintenance);
                    result
                },
            )
            .await
        }
        .await;
        {
            let mut owner = state
                .connector_updates
                .lock()
                .map_err(|_| "Connector observation lock poisoned")?;
            if result.is_err() && owner.install_cancelled(&adapter) {
                owner.finish_cancelled(
                    &adapter,
                    "Connector upgrade wait was cancelled; the installed Connector was kept",
                );
            } else {
                owner.finish_install(&adapter, result.as_ref().map(|_| ()).map_err(Clone::clone));
            }
        }
        super::session_realtime::publish_connection(&state, &adapter);
        let mut verification_detail = None;
        if result.is_ok() {
            let next_artifact =
                crate::agent_connectors::installed_artifact(&state.agent_connector_root, &adapter);
            if next_artifact != previous_artifact {
                verification_detail = Some(format!(
                    "Verifying {} with ACP initialization",
                    next_artifact
                        .as_ref()
                        .map(crate::agent_connectors::ConnectorArtifactIdentity::summary)
                        .unwrap_or_else(|| "the newly installed Connector".to_string())
                ));
                super::agent_connection::invalidate_agent_configuration(&state, &adapter)?;
            }
        }
        if let Some(detail) = verification_detail {
            state
                .connector_updates
                .lock()
                .map_err(|_| "Connector observation lock poisoned")?
                .begin_verification(&adapter, detail);
            let _ = app.emit(super::agent_model_discovery::CHANGED, ());
            super::agent_preparation::verify_upgrade(app.clone(), adapter.clone());
        }
        let _ = app.emit(super::agent_model_discovery::CHANGED, ());
        result
    })
}

#[tauri::command(root = "crate")]
pub async fn cancel_agent_connector_install(
    app: tauri::AppHandle,
    adapter: String,
) -> Result<bool, crate::response::CommandError> {
    crate::command_error_scope!("cancel_agent_connector_install", async {
        let state = app.state::<RegistryState>();
        let cancelled = state
            .connector_updates
            .lock()
            .map_err(|_| "Connector observation lock poisoned")?
            .cancel_install(&adapter);
        if cancelled {
            let _ = app.emit(super::agent_model_discovery::CHANGED, ());
        }
        Ok(cancelled)
    })
}

const CONNECTOR_RELEASE_WAIT_SECONDS: u64 = 20;

#[tauri::command(async, root = "crate")]
pub fn remove_agent_connector(
    state: State<'_, RegistryState>,
    adapter: String,
    version: String,
) -> Result<(), crate::response::CommandError> {
    crate::command_error_scope!("remove_agent_connector", {
        if npm_directory::managed_package(&adapter).is_none() {
            return Err(ErrorInput::message(
                "Only managed connectors can be removed",
            ));
        }
        let _maintenance = state.sessions.begin_connector_maintenance(&adapter)?;
        if matches!(
            state.sessions.connector_occupancy(&adapter)?,
            crate::agent_runtime::ConnectorOccupancy::Probe
        ) {
            state.sessions.release_adapter_transport(
                &adapter,
                Instant::now() + crate::agent_runtime::PROBE_TRANSPORT_CLOSE_TIMEOUT,
            )?;
        }
        if !matches!(
            state.sessions.connector_occupancy(&adapter)?,
            crate::agent_runtime::ConnectorOccupancy::Idle
        ) {
            return Err(ErrorInput::message("The Agent connector is still in use"));
        }
        let retired = state.sessions.with_idle_connector(&adapter, || {
            let mut updates = state
                .connector_updates
                .lock()
                .map_err(|_| "Connector observation lock poisoned")?;
            if updates.snapshot().iter().any(|row| {
                row.adapter == adapter
                    && matches!(row.state.as_str(), "installing" | "verifying" | "checking")
            }) {
                return Err("Wait for connector maintenance to finish".into());
            }
            let retired =
                crate::agent_connectors::withdraw(&state.agent_connector_root, &adapter, &version)?;
            updates.finish_install(&adapter, Ok(()));
            state.sessions.commit_connector_artifact(&adapter, None)?;
            Ok(retired)
        })?;
        super::agent_connection::invalidate_agent_configuration(&state, &adapter)?;
        let _ = state
            .app_handle
            .emit(super::agent_model_discovery::CHANGED, ());
        retired.close().map_err(ErrorInput::source)
    })
}

fn ensure_connector_wait_not_cancelled(
    state: &RegistryState,
    adapter: &str,
) -> Result<(), ErrorInput> {
    if state
        .connector_updates
        .lock()
        .map_err(|_| "Connector observation lock poisoned")?
        .install_cancelled(adapter)
    {
        return Err(sdable_core::error::ErrorInput::message(
            "Connector upgrade wait was cancelled; the installed Connector was kept",
        ));
    }
    Ok(())
}

fn wait_for_connector_release(
    app: &tauri::AppHandle,
    state: &RegistryState,
    adapter: &str,
    deadline: Instant,
) -> Result<(), ErrorInput> {
    loop {
        ensure_connector_wait_not_cancelled(state, adapter)?;
        match state.sessions.connector_occupancy(adapter)? {
            crate::agent_runtime::ConnectorOccupancy::Idle => return Ok(()),
            crate::agent_runtime::ConnectorOccupancy::Probe => {
                let release_deadline =
                    Instant::now() + crate::agent_runtime::PROBE_TRANSPORT_CLOSE_TIMEOUT;
                state
                    .sessions
                    .release_adapter_transport(adapter, release_deadline)?;
            }
            crate::agent_runtime::ConnectorOccupancy::InUse(reason) => {
                if Instant::now() >= deadline {
                    return Err(sdable_core::error::ErrorInput::message(format!(
                        "{adapter} Connector material is still in use ({reason}); retry the upgrade after the work settles"
                    )));
                }
                state
                    .connector_updates
                    .lock()
                    .map_err(|_| "Connector observation lock poisoned")?
                    .waiting_for_release(
                        adapter,
                        format!("Waiting for in-flight Agent work: {reason}"),
                    );
                let _ = app.emit(super::agent_model_discovery::CHANGED, ());
                std::thread::sleep(std::time::Duration::from_millis(200));
            }
        }
    }
}
