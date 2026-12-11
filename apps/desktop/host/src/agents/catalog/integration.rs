use sdable_core::error::ErrorInput;
use serde::{Deserialize, Serialize};

use super::{AgentConfiguration, CustomAgentDefinition};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AgentIntegrationMode {
    Conversational,
    ConfigurationOnly,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentRuntimeOptionDefinition {
    pub id: String,
    pub label: String,
    pub runtime_contract: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentAuthenticationOptionDefinition {
    pub id: String,
    pub label: String,
    pub credential_kind: AgentCredentialKind,
    pub interaction: AgentAuthenticationInteraction,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AgentCredentialKind {
    Account,
    ApiKey,
    ProviderCredentials,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AgentAuthenticationInteraction {
    Login,
    SecretEditor,
    ProviderConfiguration,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AgentConnectionProtocolKind {
    Acp,
    OfficialSdk,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AgentConnectionProtocolDelivery {
    Managed,
    Native,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentConnectionProtocolDefinition {
    pub kind: AgentConnectionProtocolKind,
    pub delivery: AgentConnectionProtocolDelivery,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AgentSteeringIntegration {
    NativeBoundary,
    Unverified,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AgentModelDiscoveryMode {
    #[default]
    Startup,
    OnDemand,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentIntegrationDefinition {
    pub adapter: String,
    pub name: String,
    pub mode: AgentIntegrationMode,
    pub runtime_options: Vec<AgentRuntimeOptionDefinition>,
    pub authentication_options: Vec<AgentAuthenticationOptionDefinition>,
    pub connection_protocol: Option<AgentConnectionProtocolDefinition>,
    pub steering: AgentSteeringIntegration,
    #[serde(default)]
    pub model_discovery: AgentModelDiscoveryMode,
    #[serde(default)]
    pub refresh_after_login_failure: bool,
}

pub fn model_discovery_mode(adapter: &str) -> AgentModelDiscoveryMode {
    definition(adapter)
        .map(|definition| definition.model_discovery)
        .unwrap_or_default()
}

pub fn uses_on_demand_model_discovery(adapter: &str) -> bool {
    model_discovery_mode(adapter) == AgentModelDiscoveryMode::OnDemand
}

impl AgentIntegrationDefinition {
    pub fn requires_managed_connector(&self) -> bool {
        self.connection_protocol.as_ref().is_some_and(|protocol| {
            protocol.kind == AgentConnectionProtocolKind::Acp
                && protocol.delivery == AgentConnectionProtocolDelivery::Managed
        })
    }
}

fn runtime(id: &str, label: &str, contract: &str) -> AgentRuntimeOptionDefinition {
    AgentRuntimeOptionDefinition {
        id: id.to_string(),
        label: label.to_string(),
        runtime_contract: contract.to_string(),
    }
}

fn auth(
    id: &str,
    label: &str,
    credential_kind: AgentCredentialKind,
    interaction: AgentAuthenticationInteraction,
) -> AgentAuthenticationOptionDefinition {
    AgentAuthenticationOptionDefinition {
        id: id.to_string(),
        label: label.to_string(),
        credential_kind,
        interaction,
    }
}

fn acp(delivery: AgentConnectionProtocolDelivery) -> Option<AgentConnectionProtocolDefinition> {
    Some(AgentConnectionProtocolDefinition {
        kind: AgentConnectionProtocolKind::Acp,
        delivery,
    })
}

#[cfg(any(test, feature = "definition-command-test-support"))]
fn sdk_contract_definition() -> AgentIntegrationDefinition {
    AgentIntegrationDefinition {
        adapter: "sdk-contract".into(),
        name: "SDK contract".into(),
        mode: AgentIntegrationMode::Conversational,
        runtime_options: Vec::new(),
        authentication_options: Vec::new(),
        connection_protocol: Some(AgentConnectionProtocolDefinition {
            kind: AgentConnectionProtocolKind::OfficialSdk,
            delivery: AgentConnectionProtocolDelivery::Native,
        }),
        model_discovery: AgentModelDiscoveryMode::Startup,
        refresh_after_login_failure: false,
        steering: AgentSteeringIntegration::Unverified,
    }
}

pub fn integration_definitions() -> Vec<AgentIntegrationDefinition> {
    let mut definitions = vec![
        AgentIntegrationDefinition {
            adapter: "claude".into(),
            name: "Claude Code".into(),
            mode: AgentIntegrationMode::Conversational,
            runtime_options: vec![runtime("claude-cli", "CLI", "claude-code-acp")],
            authentication_options: vec![
                auth(
                    "account",
                    "Account",
                    AgentCredentialKind::Account,
                    AgentAuthenticationInteraction::Login,
                ),
                auth(
                    "api-key",
                    "API Key",
                    AgentCredentialKind::ApiKey,
                    AgentAuthenticationInteraction::SecretEditor,
                ),
            ],
            connection_protocol: acp(AgentConnectionProtocolDelivery::Managed),
            model_discovery: AgentModelDiscoveryMode::Startup,
            refresh_after_login_failure: false,
            steering: AgentSteeringIntegration::NativeBoundary,
        },
        AgentIntegrationDefinition {
            adapter: "codex".into(),
            name: "Codex".into(),
            mode: AgentIntegrationMode::Conversational,
            runtime_options: vec![
                runtime("codex-cli", "CLI", "codex-app-server-acp"),
                runtime("codex-app", "App", "codex-app-server-acp"),
            ],
            authentication_options: vec![
                auth(
                    "account",
                    "Account",
                    AgentCredentialKind::Account,
                    AgentAuthenticationInteraction::Login,
                ),
                auth(
                    "api-key",
                    "API Key",
                    AgentCredentialKind::ApiKey,
                    AgentAuthenticationInteraction::SecretEditor,
                ),
            ],
            connection_protocol: acp(AgentConnectionProtocolDelivery::Managed),
            model_discovery: AgentModelDiscoveryMode::Startup,
            refresh_after_login_failure: false,
            steering: AgentSteeringIntegration::NativeBoundary,
        },
        AgentIntegrationDefinition {
            adapter: "deepseek".into(),
            name: "DeepSeek".into(),
            mode: AgentIntegrationMode::ConfigurationOnly,
            runtime_options: vec![runtime("deepseek-cli", "CLI", "deepseek-cli")],
            authentication_options: vec![auth(
                "api-key",
                "API Key",
                AgentCredentialKind::ApiKey,
                AgentAuthenticationInteraction::SecretEditor,
            )],
            connection_protocol: None,
            model_discovery: AgentModelDiscoveryMode::Startup,
            refresh_after_login_failure: false,
            steering: AgentSteeringIntegration::Unverified,
        },
        AgentIntegrationDefinition {
            adapter: "opencode".into(),
            name: "OpenCode".into(),
            mode: AgentIntegrationMode::Conversational,
            runtime_options: vec![runtime("opencode-cli", "CLI", "opencode-acp")],
            authentication_options: vec![auth(
                "provider",
                "Provider credentials",
                AgentCredentialKind::ProviderCredentials,
                AgentAuthenticationInteraction::ProviderConfiguration,
            )],
            connection_protocol: acp(AgentConnectionProtocolDelivery::Native),
            model_discovery: AgentModelDiscoveryMode::Startup,
            refresh_after_login_failure: false,
            steering: AgentSteeringIntegration::NativeBoundary,
        },
        AgentIntegrationDefinition {
            adapter: "pi".into(),
            name: "Pi".into(),
            mode: AgentIntegrationMode::ConfigurationOnly,
            runtime_options: vec![runtime("pi-cli", "CLI", "pi-cli")],
            authentication_options: vec![auth(
                "provider",
                "Provider credentials",
                AgentCredentialKind::ProviderCredentials,
                AgentAuthenticationInteraction::ProviderConfiguration,
            )],
            connection_protocol: None,
            model_discovery: AgentModelDiscoveryMode::Startup,
            refresh_after_login_failure: false,
            steering: AgentSteeringIntegration::Unverified,
        },
        AgentIntegrationDefinition {
            adapter: "cursor".into(),
            name: "Cursor".into(),
            mode: AgentIntegrationMode::Conversational,
            runtime_options: vec![runtime("cursor-sdk", "Cursor SDK", "cursor-sdk")],
            authentication_options: vec![auth(
                "account",
                "Account",
                AgentCredentialKind::Account,
                AgentAuthenticationInteraction::Login,
            )],
            connection_protocol: Some(AgentConnectionProtocolDefinition {
                kind: AgentConnectionProtocolKind::OfficialSdk,
                delivery: AgentConnectionProtocolDelivery::Native,
            }),
            model_discovery: AgentModelDiscoveryMode::OnDemand,
            refresh_after_login_failure: true,
            steering: AgentSteeringIntegration::NativeBoundary,
        },
    ];
    #[cfg(any(test, feature = "definition-command-test-support"))]
    definitions.push(sdk_contract_definition());
    definitions
}

pub fn definition(adapter: &str) -> Option<AgentIntegrationDefinition> {
    integration_definitions()
        .into_iter()
        .find(|item| item.adapter == adapter)
}

pub fn integration_definitions_for(
    configuration: &AgentConfiguration,
) -> Vec<AgentIntegrationDefinition> {
    let mut definitions = integration_definitions();
    for agent in &configuration.custom_agents {
        definitions.push(custom_integration_definition(agent));
    }
    definitions
}

fn custom_integration_definition(agent: &CustomAgentDefinition) -> AgentIntegrationDefinition {
    AgentIntegrationDefinition {
        adapter: agent.id.clone(),
        name: agent.name.clone(),
        mode: AgentIntegrationMode::Conversational,
        runtime_options: vec![runtime("custom-acp", "ACP", "custom-acp")],
        authentication_options: vec![auth(
            "provider",
            "Agent credentials",
            AgentCredentialKind::ProviderCredentials,
            AgentAuthenticationInteraction::ProviderConfiguration,
        )],
        connection_protocol: acp(AgentConnectionProtocolDelivery::Native),
        model_discovery: AgentModelDiscoveryMode::Startup,
        refresh_after_login_failure: false,
        steering: AgentSteeringIntegration::Unverified,
    }
}

pub fn set_runtime_selection(
    configuration: &mut AgentConfiguration,
    adapter: &str,
    runtime_id: &str,
) -> Result<(), ErrorInput> {
    let definition = definition(adapter)
        .ok_or_else(|| format!("unsupported Agent adapter: {adapter}"))
        .map_err(sdable_core::error::ErrorInput::message)?;
    let _selected = definition
        .runtime_options
        .iter()
        .find(|option| option.id == runtime_id)
        .ok_or_else(|| format!("unsupported runtime {runtime_id} for {adapter}"))
        .map_err(sdable_core::error::ErrorInput::message)?;
    configuration
        .runtime_selections
        .insert(adapter.to_string(), runtime_id.to_string());
    Ok(())
}

pub fn set_authentication_selection(
    configuration: &mut AgentConfiguration,
    adapter: &str,
    authentication_id: &str,
) -> Result<(), ErrorInput> {
    let definition = definition(adapter)
        .ok_or_else(|| format!("unsupported Agent adapter: {adapter}"))
        .map_err(sdable_core::error::ErrorInput::message)?;
    if !definition
        .authentication_options
        .iter()
        .any(|option| option.id == authentication_id)
    {
        return Err(sdable_core::error::ErrorInput::message(format!(
            "unsupported authentication {authentication_id} for {adapter}"
        )));
    }
    configuration
        .authentication_selections
        .insert(adapter.to_string(), authentication_id.to_string());
    Ok(())
}

#[cfg(test)]
mod tests;
