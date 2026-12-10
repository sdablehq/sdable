use super::*;
use sdable_core::error::ErrorInput;
use std::path::Path;

pub(super) async fn commit_node_runtime_configuration(
    app: &tauri::AppHandle,
    state: &RegistryState,
    operation_revision: u64,
    next: sdable_core::node_runtime::NodeRuntimeConfiguration,
    observed_next: &sdable_core::openspec::OpenSpecRuntimeStatus,
) -> Result<(), ErrorInput> {
    let previous_basis = read_runtime_for_state_async(state)
        .await?
        .execution_basis
        .map(|basis| basis.digest);
    let next_basis = observed_next
        .execution_basis
        .as_ref()
        .map(|basis| basis.digest.clone());
    let revision = state
        .node_runtime_operation_revision
        .lock()
        .map_err(|_| "Node runtime action execution lock poisoned")?;
    if *revision != operation_revision {
        return Err("Node runtime selection was superseded by a newer request".into());
    }
    if commit_node_runtime_inputs(
        &state.agent_configuration,
        &state.node_runtime_configuration,
        &state.sessions,
        &state.agent_metadata,
        &state.agent_metadata_path,
        next,
        previous_basis != next_basis,
    )? {
        super::agent_availability::invalidate(state);
        state.preview_providers.invalidate_node_runtime();
        for adapter in agents::agent_ids() {
            super::session_realtime::publish_connection(state, adapter);
        }
        let _ = app.emit(super::agent_model_discovery::CHANGED, ());
    }
    Ok(())
}

pub(crate) fn commit_node_runtime_inputs(
    agent_configuration: &crate::config_store::ConfigurationStore<agents::AgentConfiguration>,
    node_configuration: &crate::config_store::ConfigurationStore<
        sdable_core::node_runtime::NodeRuntimeConfiguration,
    >,
    sessions: &crate::agent_runtime::SessionController,
    metadata: &Mutex<agents::AgentMetadataCache>,
    metadata_path: &Path,
    next: sdable_core::node_runtime::NodeRuntimeConfiguration,
    basis_changed: bool,
) -> Result<bool, ErrorInput> {
    let agents = agent_configuration.verified()?;
    let mut configuration = node_configuration.lock()?;
    let changed = basis_changed || configuration.selected_command() != next.selected_command();
    if *configuration != next {
        configuration.commit(next)?;
    }
    if changed {
        let adapters = agents::agent_ids_for(&agents)
            .into_iter()
            .filter(|adapter| crate::agent_runtime::adapter_uses_node_runtime(adapter))
            .collect::<Vec<_>>();
        for adapter in &adapters {
            sessions.invalidate(adapter);
        }
        let mut metadata = metadata
            .lock()
            .map_err(|_| "Agent metadata cache lock poisoned")?;
        for adapter in &adapters {
            metadata.invalidate_configuration(adapter)?;
        }
        metadata.persist(metadata_path)?;
    }
    Ok(changed)
}

pub(super) fn read_runtime_for_state(
    state: &RegistryState,
) -> Result<sdable_core::openspec::OpenSpecRuntimeStatus, ErrorInput> {
    Ok(sdable_core::openspec::read_runtime(
        &state.resource_dir,
        &node_runtime_configuration(state)?,
    ))
}
pub(super) async fn read_runtime_for_state_async(
    state: &RegistryState,
) -> Result<sdable_core::openspec::OpenSpecRuntimeStatus, ErrorInput> {
    read_runtime_for_state(state)
}
pub(super) async fn node_execution_basis_async(
    state: &RegistryState,
) -> Result<sdable_core::node_runtime::NodeExecutionBasis, ErrorInput> {
    node_execution_basis_blocking(state)
}
#[cfg(test)]
async fn node_execution_basis_for_configuration_async(
    configuration: sdable_core::node_runtime::NodeRuntimeConfiguration,
) -> Result<sdable_core::node_runtime::NodeExecutionBasis, ErrorInput> {
    node_execution_basis_for_configuration_blocking(&configuration)
}
pub(super) fn node_execution_basis_blocking(
    state: &RegistryState,
) -> Result<sdable_core::node_runtime::NodeExecutionBasis, ErrorInput> {
    node_execution_basis_for_configuration_blocking(&node_runtime_configuration(state)?)
}
pub(super) fn node_execution_basis_for_configuration_blocking(
    configuration: &sdable_core::node_runtime::NodeRuntimeConfiguration,
) -> Result<sdable_core::node_runtime::NodeExecutionBasis, ErrorInput> {
    let status = configuration.execution_status()?;
    sdable_core::node_runtime::node_execution_basis(&status)
        .ok_or_else(|| ErrorInput::message("Node executable is not configured"))
}

pub(super) fn execution_readiness_from_observation(
    project_id: &ProjectId,
    change_id: &sdable_core::authority::ChangeId,
    node: &sdable_core::openspec::OpenSpecRuntimeStatus,
    unavailable_services: &std::collections::BTreeSet<sdable_core::runtime::ServiceId>,
    runtime: &sdable_core::runtime::RuntimeStore,
) -> Result<ProjectExecutionReadiness, ErrorInput> {
    let mut blockers = Vec::new();
    let mut checks = Vec::new();
    let services_result = (|| -> Result<(), ErrorInput> {
        let selection = runtime
            .effective_selection(
                project_id,
                change_id,
                node.execution_basis
                    .as_ref()
                    .map(|basis| basis.digest.as_str()),
            )
            .map_err(ErrorInput::source)?;
        let services = runtime
            .resolve_selection(&selection)
            .map_err(ErrorInput::source)?;
        let mut service_not_ready = false;
        for service in &services {
            let qualified = !unavailable_services.contains(&service.id)
                && service.has_valid_qualification(
                    runtime
                        .setup_qualification(project_id, &service.id)
                        .as_ref(),
                    node.execution_basis
                        .as_ref()
                        .map(|basis| basis.digest.as_str()),
                );
            service_not_ready |= !qualified;
            checks.push(crate::check_projection::condition(
                format!("service:{}", service.id.as_str()),
                service.name.clone(),
                qualified,
                "serviceUnqualified",
                "Service has not passed Setup & Start qualification",
            ));
        }
        if service_not_ready {
            blockers.push(ExecutionReadinessBlocker::ServiceNotReady);
        }
        Ok(())
    })();
    if let Err(error) = services_result {
        checks.push(crate::check_projection::failed(
            "services",
            "Project services",
            "get_project_execution_readiness",
            error,
        ));
        return Ok(ProjectExecutionReadiness {
            eligible: false,
            blockers,
            checks,
        });
    }
    Ok(ProjectExecutionReadiness {
        checks,
        eligible: blockers.is_empty(),
        blockers,
    })
}

pub(super) fn execution_readiness_batch_from_observation(
    project_id: &ProjectId,
    change_ids: &[sdable_core::authority::ChangeId],
    node: &sdable_core::openspec::OpenSpecRuntimeStatus,
    unavailable_services: &std::collections::BTreeSet<sdable_core::runtime::ServiceId>,
    runtime: &sdable_core::runtime::RuntimeStore,
) -> Result<BTreeMap<String, ProjectExecutionReadiness>, ErrorInput> {
    change_ids
        .iter()
        .map(|change_id| {
            execution_readiness_from_observation(
                project_id,
                change_id,
                &node,
                unavailable_services,
                &runtime,
            )
            .map(|readiness| (change_id.as_str().to_string(), readiness))
        })
        .collect()
}

pub(super) fn project_execution_readiness_batch(
    state: &RegistryState,
    project_id: &ProjectId,
    change_ids: &[sdable_core::authority::ChangeId],
) -> Result<BTreeMap<String, ProjectExecutionReadiness>, ErrorInput> {
    ensure_registered_project(state, project_id)?;
    if !state.application_configuration.preview_enabled() {
        return Ok(change_ids
            .iter()
            .map(|id| {
                (
                    id.as_str().to_owned(),
                    ProjectExecutionReadiness {
                        eligible: true,
                        blockers: Vec::new(),
                        checks: Vec::new(),
                    },
                )
            })
            .collect());
    }
    let runtime = state.runtime.snapshot(project_id)?;
    let needs_node = change_ids
        .iter()
        .map(|change| runtime.configured_change_services(project_id, change))
        .collect::<Result<Vec<_>, _>>()
        .map_err(ErrorInput::source)?
        .iter()
        .any(|services| !services.is_empty());
    let node = if needs_node {
        read_runtime_for_state(state)?
    } else {
        sdable_core::openspec::read_runtime(
            &state.resource_dir,
            &sdable_core::node_runtime::NodeRuntimeConfiguration::default(),
        )
    };
    let unavailable_services = runtime
        .services(project_id)
        .iter()
        .filter(|service| {
            crate::preview_bundle::PreviewBundleId::parse(&service.bundle.id)
                .and_then(|id| state.preview_providers.bundles().service_reference(id))
                .is_err()
        })
        .map(|service| service.id.clone())
        .collect();
    execution_readiness_batch_from_observation(
        project_id,
        change_ids,
        &node,
        &unavailable_services,
        &runtime,
    )
}

#[tauri::command(root = "crate")]
#[expect(
    clippy::disallowed_methods,
    reason = "The admitted Host caller retains this bounded blocking step and receives its typed completion before owner settlement."
)]
pub async fn get_project_execution_readiness(
    app: tauri::AppHandle,
    project_id: String,
    change_ids: Vec<String>,
) -> Result<BTreeMap<String, ProjectExecutionReadiness>, crate::response::CommandError> {
    crate::command_error_scope!("get_project_execution_readiness", async {
        tauri::async_runtime::spawn_blocking(move || {
            let state = app.state::<RegistryState>();
            let project_id = ProjectId::from(project_id);
            let change_ids = change_ids
                .into_iter()
                .map(sdable_core::authority::ChangeId::from)
                .collect::<Vec<_>>();
            project_execution_readiness_batch(&state, &project_id, &change_ids)
        })
        .await
        .map_err(|error| {
            ErrorInput::from(crate::response::unwind::tauri_join_failure(
                "get_project_execution_readiness",
                error,
            ))
        })?
    })
}

#[cfg(test)]
mod execution_readiness_tests;

pub(super) fn runtime_checks(
    runtime: &sdable_core::openspec::OpenSpecRuntimeStatus,
) -> Vec<sdable_core::checks::CheckItem> {
    let node_ready = runtime.node_ready();
    let mut checks = vec![crate::check_projection::condition(
        "node",
        "Node.js",
        node_ready,
        "nodeUnavailable",
        if runtime.node.command.is_none() {
            "Node executable is not configured"
        } else {
            "Node executable is unavailable"
        },
    )];
    checks.push(if node_ready {
        crate::check_projection::condition(
            "openspec",
            "OpenSpec",
            runtime.cli_available,
            "openSpecUnavailable",
            "OpenSpec CLI is unavailable",
        )
    } else {
        crate::check_projection::not_run("openspec", "OpenSpec", &["node"])
    });
    checks
}
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeStatusReport {
    #[serde(flatten)]
    runtime: sdable_core::openspec::OpenSpecRuntimeStatus,
    checks: Vec<sdable_core::checks::CheckItem>,
}
impl From<sdable_core::openspec::OpenSpecRuntimeStatus> for RuntimeStatusReport {
    fn from(runtime: sdable_core::openspec::OpenSpecRuntimeStatus) -> Self {
        let checks = runtime_checks(&runtime);
        Self { runtime, checks }
    }
}

#[cfg(test)]
mod node_probe_tests;

impl RuntimeStatusReport {
    pub(super) fn from_configuration(
        resource_dir: &Path,
        configuration: &sdable_core::node_runtime::NodeRuntimeConfiguration,
    ) -> Self {
        let runtime = sdable_core::openspec::read_runtime(resource_dir, configuration);
        let checks = match configuration.execution_status() {
            Ok(_) => runtime_checks(&runtime),
            Err(_) => vec![crate::check_projection::not_run("node", "Node.js", &[])],
        };
        Self { runtime, checks }
    }
}
