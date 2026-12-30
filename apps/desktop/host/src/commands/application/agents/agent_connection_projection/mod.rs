mod checks;
use super::*;
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) enum AgentConnectionState {
    Connected,
    Connecting,
    Disconnected,
    Failed,
}

pub(super) fn project_agent_connection_state(
    connected: bool,
    attempt: Option<&crate::agent_runtime::AgentConnectionAttemptState>,
) -> AgentConnectionState {
    if connected {
        AgentConnectionState::Connected
    } else {
        match attempt {
            Some(crate::agent_runtime::AgentConnectionAttemptState::Connecting) => {
                AgentConnectionState::Connecting
            }
            Some(crate::agent_runtime::AgentConnectionAttemptState::Failed(_)) => {
                AgentConnectionState::Failed
            }
            None => AgentConnectionState::Disconnected,
        }
    }
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct AgentConnectionStatus {
    pub(super) adapter: String,
    pub(super) state: AgentConnectionState,
    pub(super) detail: Option<String>,
}

pub(super) fn read_agent_connection_statuses(
    state: &RegistryState,
    configuration: &agents::AgentConfiguration,
) -> Vec<AgentConnectionStatus> {
    let adapters = agents::agent_ids_for(configuration);
    adapters
        .iter()
        .map(String::as_str)
        .map(|adapter| {
            let attempt = state.sessions.connection_attempt_state(adapter);
            AgentConnectionStatus {
                adapter: adapter.to_string(),
                state: project_agent_connection_state(
                    state.sessions.is_connected(adapter),
                    attempt.as_ref(),
                ),
                detail: attempt.and_then(|attempt| match attempt {
                    crate::agent_runtime::AgentConnectionAttemptState::Failed(error) => {
                        Some(error.as_error().to_string())
                    }
                    crate::agent_runtime::AgentConnectionAttemptState::Connecting => None,
                }),
            }
        })
        .collect()
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct AgentConnectionLayer {
    state: String,
    detail: Option<String>,
    diagnostic: Option<crate::response::AppResponse>,
    version: Option<String>,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct AgentAuthenticationLayer {
    diagnostic: Option<crate::response::AppResponse>,
    options: Vec<agents::AgentAuthenticationOptionStatus>,
    state: String,
    detail: Option<String>,
    methods: Vec<crate::agent_runtime::AgentAdvertisedAuthMethod>,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct AgentNodeLayer {
    state: String,
    version: Option<String>,
    detail: Option<String>,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct AgentAvailabilityLayer {
    state: String,
    detail: Option<String>,
    options: Vec<AgentRuntimeOptionProjection>,
    repair: Option<AgentRuntimeRepair>,
    checking: bool,
    checking_options: Vec<String>,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct AgentRuntimeOptionProjection {
    id: String,
    label: String,
    available: bool,
    checked: bool,
    version: Option<String>,
    detail: Option<String>,
    diagnostic: Option<crate::response::AppResponse>,
}

#[derive(Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) enum AgentRuntimeRepair {
    Application,
    LoginShell,
    ConfiguredProgram,
    Selection,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct LaunchSource {
    program: std::path::PathBuf,
    models_on_demand: bool,
}

fn launch_source(
    entries: &super::agent_availability::RuntimeEntries,
    configuration: &agents::AgentConfiguration,
    adapter: &str,
) -> Option<LaunchSource> {
    Some(LaunchSource {
        program: entries
            .runtime_identity(configuration, adapter)
            .ok()?
            .executable_path,
        models_on_demand: agents::uses_on_demand_model_discovery(adapter),
    })
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct AgentConnectionLayers {
    launch_source: Option<LaunchSource>,
    connection_warning: Option<ConnectionWarning>,
    configuration_locked: bool,
    connector_update: Option<crate::agent_connectors::updates::ConnectorUpdateState>,
    adapter: String,
    checks: Vec<sdable_core::checks::CheckItem>,
    runtime_selection: String,
    authentication_selection: String,
    node: AgentNodeLayer,
    availability: AgentAvailabilityLayer,
    install: AgentConnectionLayer,
    authentication: AgentAuthenticationLayer,
    connection: AgentConnectionLayer,
    capability: AgentConnectionLayer,
    next_action: AgentConnectionNextAction,
    maintenance: AgentConnectionMaintenance,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) enum AgentConnectionNextAction {
    None,
    Checking,
    Node,
    Download,
    Runtime,
    Install,
    Repair,
    Authenticate,
    Connect,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) enum AgentConnectionMaintenanceAction {
    Update,
    RefreshUpdate,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct AgentConnectionMaintenance {
    action: Option<AgentConnectionMaintenanceAction>,
    detail: Option<String>,
}

pub(super) fn layer(state: &str, detail: Option<String>) -> AgentConnectionLayer {
    AgentConnectionLayer {
        state: state.to_string(),
        detail,
        diagnostic: None,
        version: None,
    }
}

fn install_layer(
    state: &str,
    detail: Option<String>,
    version: Option<String>,
) -> AgentConnectionLayer {
    AgentConnectionLayer {
        state: state.to_string(),
        detail,
        diagnostic: None,
        version,
    }
}

pub(super) fn connection_maintenance(
    managed: bool,
    install: &AgentConnectionLayer,
    connection: &AgentConnectionLayer,
) -> AgentConnectionMaintenance {
    if install.state == "updateAvailable" {
        return AgentConnectionMaintenance {
            action: Some(AgentConnectionMaintenanceAction::Update),
            detail: install.detail.clone(),
        };
    }
    if managed && install.state == "ready" {
        return AgentConnectionMaintenance {
            action: Some(AgentConnectionMaintenanceAction::RefreshUpdate),
            detail: connection.detail.clone(),
        };
    }
    AgentConnectionMaintenance {
        action: None,
        detail: None,
    }
}

fn catalog_diagnostic(error: sdable_core::error::ErrorInput) -> crate::response::AppResponse {
    crate::response::AppResponse::failure(
        sdable_core::session_context::OutputLocale::EnUs,
        crate::response::transport_error(
            sdable_core::error::ErrorScope::named("get_agent_catalog"),
            error,
        ),
    )
}

pub(super) fn project_connection_layers(
    adapter: &str,
    managed: bool,
    connector: crate::agent_connectors::AgentConnectorStatus,
    probe: Option<&agents::AgentProbe>,
    connection: AgentConnectionState,
    connection_detail: Option<String>,
    methods: Vec<crate::agent_runtime::AgentAdvertisedAuthMethod>,
    node: &super::agent_availability::AgentNodeAvailability,
    checking_options: Vec<String>,
    runtime_options: Vec<agents::AgentRuntimeOptionProbe>,
    authentication_options: Vec<agents::AgentAuthenticationOptionStatus>,
    selected_authentication: &str,
    selected_runtime: &str,
) -> AgentConnectionLayers {
    let mut install = match connector.state.as_str() {
        "ready" => install_layer(
            "ready",
            connector
                .version
                .clone()
                .map(|version| format!("version {version}")),
            connector.version.clone(),
        ),
        "updateAvailable" => install_layer(
            "updateAvailable",
            connector.detail.clone(),
            connector.version.clone(),
        ),
        "notRequired" if managed => install_layer(
            "missing",
            Some("no installable connector is published for this Agent".to_string()),
            None,
        ),
        "notRequired" => install_layer("notRequired", None, None),
        other => install_layer(other, connector.detail.clone(), connector.version.clone()),
    };
    install.diagnostic = connector.diagnostic;
    let selected = authentication_options
        .iter()
        .find(|option| option.authentication_id == selected_authentication);
    let auth_state = match selected.map(|status| status.state) {
        Some(agents::AgentAuthenticationPreparationState::Ready) => "ready",
        Some(agents::AgentAuthenticationPreparationState::Missing) => "missing",
        Some(agents::AgentAuthenticationPreparationState::Error) => "error",
        _ => "unknown",
    };
    let authentication = AgentAuthenticationLayer {
        diagnostic: selected
            .and_then(|status| status.diagnostic.clone())
            .map(catalog_diagnostic),
        state: auth_state.to_string(),
        detail: selected.and_then(|status| status.detail.clone()),
        methods,
        options: authentication_options,
    };
    let capability = match probe {
        _ if agents::integration_definition(adapter)
            .is_some_and(|definition| definition.connection_protocol.is_none()) =>
        {
            layer(
                "incomplete",
                Some("This Agent has no conversational protocol integration".into()),
            )
        }
        Some(probe) if probe.state == agents::AgentProbeState::Ready && probe.chat_capable => {
            layer("ready", None)
        }
        Some(probe) if probe.state == agents::AgentProbeState::Ready => layer(
            "incomplete",
            Some("does not yet prove the full conversational contract".to_string()),
        ),
        Some(probe) => layer("unknown", probe.detail.clone()),
        None => layer("unknown", None),
    };
    let connection = layer(
        match connection {
            AgentConnectionState::Connected => "connected",
            AgentConnectionState::Connecting => "connecting",
            AgentConnectionState::Disconnected => "disconnected",
            AgentConnectionState::Failed => "failed",
        },
        connection_detail,
    );
    let maintenance = connection_maintenance(managed, &install, &connection);
    let node = AgentNodeLayer {
        state: if node.ready {
            "ready"
        } else if node.diagnostic.is_some() {
            "failed"
        } else if node.command.is_none() {
            "unknown"
        } else {
            "missing"
        }
        .to_string(),
        version: node.version.clone(),
        detail: node.detail.clone(),
    };
    let selected = runtime_options
        .iter()
        .find(|option| option.id == selected_runtime);
    let checking = checking_options
        .iter()
        .any(|option| option == selected_runtime);
    let available = selected.is_some_and(|option| option.available);
    let availability_state = if checking {
        "checking"
    } else if selected.is_none() {
        "unknown"
    } else if available {
        "available"
    } else if selected
        .is_some_and(|option| option.executable_path.is_some() && option.diagnostic.is_some())
    {
        "failed"
    } else if runtime_options.iter().any(|option| option.available) {
        "unavailable"
    } else {
        "missing"
    }
    .to_string();
    let availability_detail = if checking || available {
        None
    } else {
        Some(
            selected
                .and_then(|option| option.detail.clone())
                .unwrap_or_else(|| if selected.is_none() {format!("Runtime {selected_runtime} has not been checked; check this option in Settings")}else{format!("selected runtime {selected_runtime} is not available")}),
        )
    };
    let sdk = adapter == "cursor" && selected_runtime == "cursor-sdk";
    let availability_repair = if checking || available || sdk {
        None
    } else {
        let declared = agents::integration_definition(adapter)
            .map(|definition| {
                definition
                    .runtime_options
                    .iter()
                    .any(|option| option.id == selected_runtime)
            })
            .unwrap_or(selected_runtime == "custom-acp");
        Some(match selected_runtime {
            _ if !declared => AgentRuntimeRepair::Selection,
            "codex-app" => AgentRuntimeRepair::Application,
            "custom-acp" => AgentRuntimeRepair::ConfiguredProgram,
            _ if agents::integration_definition(adapter).is_some_and(|definition| {
                definition
                    .runtime_options
                    .iter()
                    .any(|option| option.id == selected_runtime)
            }) =>
            {
                AgentRuntimeRepair::LoginShell
            }
            _ => AgentRuntimeRepair::Selection,
        })
    };
    let runtime_options = runtime_options
        .into_iter()
        .map(|option| AgentRuntimeOptionProjection {
            id: option.id,
            label: option.label,
            available: option.available,
            checked: option.checked,
            version: option.version,
            detail: option.detail,
            diagnostic: option.diagnostic.map(catalog_diagnostic),
        })
        .collect::<Vec<_>>();
    let availability = AgentAvailabilityLayer {
        state: availability_state,
        detail: availability_detail,
        repair: availability_repair,
        options: runtime_options,
        checking,
        checking_options,
    };
    AgentConnectionLayers {
        launch_source: None,
        connection_warning: None,
        configuration_locked: false,
        connector_update: None,
        adapter: adapter.to_string(),
        checks: Vec::new(),
        runtime_selection: selected_runtime.to_string(),
        authentication_selection: selected_authentication.to_string(),
        next_action: if sdk && !checking && node.state != "ready" {
            AgentConnectionNextAction::Node
        } else if sdk && !checking && !available {
            AgentConnectionNextAction::Runtime
        } else {
            next_connection_action(
                crate::agent_runtime::adapter_uses_node_runtime(adapter),
                &node,
                &availability,
                &install,
                &authentication,
                &connection,
                &capability,
            )
        },
        node,
        availability,
        install,
        authentication,
        connection,
        capability,
        maintenance,
    }
}

fn next_connection_action(
    requires_node: bool,
    node: &AgentNodeLayer,
    availability: &AgentAvailabilityLayer,
    install: &AgentConnectionLayer,
    authentication: &AgentAuthenticationLayer,
    connection: &AgentConnectionLayer,
    capability: &AgentConnectionLayer,
) -> AgentConnectionNextAction {
    if availability.state == "checking" {
        return AgentConnectionNextAction::Checking;
    }
    if availability.state == "missing" {
        return AgentConnectionNextAction::Download;
    }
    if matches!(
        availability.state.as_str(),
        "unknown" | "unavailable" | "failed"
    ) || availability.repair == Some(AgentRuntimeRepair::Selection)
    {
        return AgentConnectionNextAction::Runtime;
    }
    if requires_node && node.state != "ready" {
        return AgentConnectionNextAction::Node;
    }
    match install.state.as_str() {
        "missing" => return AgentConnectionNextAction::Install,
        "repairRequired" => return AgentConnectionNextAction::Repair,
        _ => {}
    }
    if authentication.state == "missing" {
        return AgentConnectionNextAction::Authenticate;
    }
    if connection.state == "connected" {
        return AgentConnectionNextAction::None;
    }
    if authentication.state != "ready" {
        return AgentConnectionNextAction::Authenticate;
    }
    if capability.state == "incomplete" {
        return AgentConnectionNextAction::None;
    }
    AgentConnectionNextAction::Connect
}

#[derive(serde::Serialize)]
struct ConnectionWarning {
    stage: String,
    detail: String,
    diagnostic: crate::response::AppResponse,
}

impl ConnectionWarning {
    fn from_error(error: &sdable_core::error::ScopedError) -> Self {
        Self {
            stage: error.context["agentConnectionStage"]
                .as_str()
                .expect("connection stage")
                .into(),
            detail: error.technical_detail.clone(),
            diagnostic: crate::response::AppResponse::failure(
                sdable_core::session_context::OutputLocale::EnUs,
                error.clone(),
            ),
        }
    }
}

pub(super) fn read_agent_connection_layers(
    state: &RegistryState,
    observation: &super::agent_availability::AgentAvailabilityObservation,
    configuration: &agents::AgentConfiguration,
    metadata: &agents::AgentMetadataCache,
    entries: &super::agent_availability::RuntimeEntries,
) -> Vec<AgentConnectionLayers> {
    agents::integration_definitions_for(&configuration)
        .into_iter()
        .map(|definition| {
            let managed = definition.requires_managed_connector();
            let authentication_id = configuration
                .authentication_selection(&definition.adapter)
                .unwrap_or_else(|| {
                    definition
                        .authentication_options
                        .first()
                        .map(|option| option.id.clone())
                        .unwrap_or_default()
                });
            let runtime_id = configuration
                .runtime_selection(&definition.adapter)
                .unwrap_or_default();
            let adapter = definition.adapter;
            let attempt = state.sessions.connection_attempt_state(&adapter);
            let authentication = metadata.authentication_inventory(&adapter);
            let mut layers = project_connection_layers(
                &adapter,
                managed,
                crate::agent_connectors::status(&state.agent_connector_root, &adapter),
                metadata.entries.get(&adapter).map(|entry| &entry.probe),
                project_agent_connection_state(
                    state.sessions.is_connected(&adapter),
                    attempt.as_ref(),
                ),
                attempt
                    .as_ref()
                    .and_then(|attempt| match attempt {
                        crate::agent_runtime::AgentConnectionAttemptState::Failed(error) => {
                            Some(error)
                        }
                        crate::agent_runtime::AgentConnectionAttemptState::Connecting => None,
                    })
                    .map(|error| error.as_error().to_string()),
                state.sessions.advertised_auth_methods(&adapter),
                &observation.node,
                observation.checking_options(&adapter),
                observation
                    .options
                    .get(&adapter)
                    .cloned()
                    .unwrap_or_default(),
                authentication.as_ref().cloned().unwrap_or_default(),
                &authentication_id,
                &runtime_id,
            );
            layers.launch_source = launch_source(entries, configuration, &adapter);
            layers.connection_warning = metadata
                .connection_warnings
                .get(&adapter)
                .or_else(|| {
                    metadata
                        .model_discovery
                        .get(&adapter)?
                        .diagnostic
                        .as_ref()?
                        .find_source::<sdable_core::error::ScopedError>()
                        .filter(|error| super::agent_preparation::is_connection_error(error))
                })
                .map(ConnectionWarning::from_error);
            if layers.next_action == AgentConnectionNextAction::Authenticate
                && layers.authentication.state == "unknown"
                && layers.capability.state != "incomplete"
                && layers
                    .connection_warning
                    .as_ref()
                    .is_some_and(|warning| warning.stage == "protocol")
            {
                layers.next_action = AgentConnectionNextAction::Connect;
            }
            layers.connector_update = state.connector_updates.lock().ok().and_then(|owner| {
                owner
                    .snapshot()
                    .into_iter()
                    .find(|update| update.adapter == adapter)
            });
            layers.checks = checks::project(
                &layers,
                observation,
                authentication.as_ref().err(),
                attempt.as_ref(),
            );
            layers.configuration_locked = state
                .sessions
                .has_active_adapter_turn(&adapter)
                .unwrap_or(true);
            layers
        })
        .collect()
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod recovery_tests;
