use super::adapter_process::{
    first_nonempty_line, output_text, run_initialized_json_rpc_probe_blocking, run_probe,
};
use super::elicitation::AgentElicitationHandler;
use super::permission::AgentPermissionHandler;
use super::resolve_many_from_login_shell_blocking;
use sdable_core::error::ErrorInput;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs, io,
    path::{Path, PathBuf},
    sync::mpsc,
    time::Duration,
};

pub(crate) mod codex_app;
mod integration;
mod metadata;
mod model_catalog;
mod tool_effects;
pub use metadata::*;
pub use tool_effects::ToolEffects;
mod availability;
pub use availability::*;
pub use integration::{
    AgentCredentialKind, AgentIntegrationDefinition, AgentIntegrationMode,
    AgentRuntimeOptionDefinition, AgentSteeringIntegration, definition as integration_definition,
    integration_definitions, integration_definitions_for, set_authentication_selection,
    set_runtime_selection, uses_on_demand_model_discovery,
};
pub use model_catalog::ModelDiscoveryBudget;
#[cfg(test)]
pub(crate) use model_catalog::discover_models_blocking;
#[cfg(test)]
pub(crate) use model_catalog::discover_models_with_budget;
pub(crate) use model_catalog::discover_models_with_metadata;
pub(super) use model_catalog::{list_claude_models, list_codex_models_blocking};

#[derive(Clone)]
pub struct DynamicTool {
    pub effects: ToolEffects,
    pub name: super::ToolName,
    pub description: String,
    pub input_schema: Value,
    pub action_execution_id: Option<String>,
    pub handler: super::ToolHandler,
}

pub(super) const PROBE_TIMEOUT: Duration = Duration::from_secs(6);

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentConfiguration {
    #[serde(default)]
    pub runtime_selections: BTreeMap<String, String>,
    #[serde(default)]
    pub authentication_selections: BTreeMap<String, String>,
    #[serde(default = "default_preferred_agents")]
    pub preferred_agents: Vec<String>,
    #[serde(default)]
    pub custom_agents: Vec<CustomAgentDefinition>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CustomAgentDefinition {
    pub id: String,
    pub name: String,
    pub program: PathBuf,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub env: BTreeMap<String, String>,
}

impl CustomAgentDefinition {
    pub fn validate(&self) -> Result<(), String> {
        let id = self.id.trim();
        if id.is_empty()
            || !id.chars().all(|character| {
                character.is_ascii_alphanumeric() || matches!(character, '-' | '_' | '.')
            })
        {
            return Err(
                "custom Agent id must be a non-empty identifier such as my-agent".to_string(),
            );
        }
        if AGENTS.iter().any(|definition| definition.id == id) {
            return Err(format!("custom Agent id {id} is reserved by a built-in Agent").into());
        }
        if self.name.trim().is_empty() {
            return Err(format!("custom Agent {id} requires a name").into());
        }
        if !self.program.is_absolute() {
            return Err(format!("custom Agent {id} requires an absolute program path").into());
        }
        if self
            .env
            .keys()
            .any(|key| key.trim().is_empty() || key.contains('='))
        {
            return Err(format!("custom Agent {id} has an invalid environment key").into());
        }
        Ok(())
    }
}

pub fn validate_custom_agents(agents: &[CustomAgentDefinition]) -> Result<(), String> {
    let mut seen = BTreeSet::new();
    for agent in agents {
        agent.validate()?;
        if !seen.insert(agent.id.as_str()) {
            return Err(format!("custom Agent id {} is repeated", agent.id).into());
        }
    }
    Ok(())
}

fn default_preferred_agents() -> Vec<String> {
    vec![
        "codex".to_string(),
        "claude".to_string(),
        "deepseek".to_string(),
    ]
}

impl Default for AgentConfiguration {
    fn default() -> Self {
        Self {
            runtime_selections: BTreeMap::new(),
            authentication_selections: BTreeMap::new(),
            preferred_agents: default_preferred_agents(),
            custom_agents: Vec::new(),
        }
    }
}

impl AgentConfiguration {
    pub fn runtime_selection(&self, adapter: &str) -> Option<String> {
        self.runtime_selections.get(adapter).cloned().or_else(|| {
            integration_definitions_for(self)
                .into_iter()
                .find(|definition| definition.adapter == adapter)
                .and_then(|definition| definition.runtime_options.into_iter().next())
                .map(|option| option.id)
        })
    }

    pub fn authentication_selection(&self, adapter: &str) -> Option<String> {
        self.authentication_selections
            .get(adapter)
            .cloned()
            .or_else(|| {
                integration_definitions_for(self)
                    .into_iter()
                    .find(|definition| definition.adapter == adapter)
                    .and_then(|definition| definition.authentication_options.into_iter().next())
                    .map(|option| option.id)
            })
    }

    pub fn uses_api_key(&self, adapter: &str) -> bool {
        self.authentication_selection(adapter)
            .is_some_and(|selection| selection == "api-key")
    }

    pub fn storage_identity() -> sdable_core::configuration_storage::ConfigurationIdentity {
        sdable_core::configuration_storage::ConfigurationIdentity::application("app.agents")
    }

    pub fn validate_storage(&self) -> Result<(), String> {
        validate_custom_agents(&self.custom_agents)?;
        let valid = |value: &str| {
            !value.is_empty()
                && value.trim() == value
                && value.chars().all(|character| {
                    character.is_ascii_alphanumeric() || matches!(character, '-' | '_' | '.')
                })
        };
        if self
            .runtime_selections
            .iter()
            .chain(self.authentication_selections.iter())
            .any(|(agent, selection)| !valid(agent) || !valid(selection))
            || self.preferred_agents.iter().any(|agent| !valid(agent))
            || self.preferred_agents.iter().collect::<BTreeSet<_>>().len()
                != self.preferred_agents.len()
        {
            return Err("Agent configuration contains invalid or repeated identities".into());
        }
        Ok(())
    }

    #[cfg(test)]
    pub fn load(path: &Path) -> Result<Self, ErrorInput> {
        sdable_core::managed_storage::read_current(
            path,
            &sdable_core::managed_storage::Identity::application("app.agents", 1),
            &Self::validate_storage,
        )
        .map(|snapshot| snapshot.value)
        .map_err(ErrorInput::from)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentProbe {
    pub id: String,
    pub name: String,
    pub runtime_contract: String,
    pub state: AgentProbeState,
    pub executable_path: Option<PathBuf>,
    pub version: Option<String>,
    pub account: Option<String>,
    pub account_signed_in: bool,
    pub account_authentication_checked: bool,
    pub account_authentication_detail: Option<String>,
    pub api_key_stored: bool,
    pub authenticated: bool,
    pub auth_method: Option<String>,
    pub chat_capable: bool,
    pub custom_path: bool,
    pub detail: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AgentAuthenticationPreparationState {
    Unchecked,
    Ready,
    Missing,
    Error,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentAuthenticationOptionStatus {
    #[serde(skip)]
    pub diagnostic: Option<sdable_core::error::ErrorInput>,
    pub authentication_id: String,
    pub state: AgentAuthenticationPreparationState,
    pub account: Option<String>,
    pub detail: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageInputEligibility {
    pub accepted: bool,
    pub reason: Option<String>,
}

impl ImageInputEligibility {
    pub fn accepted() -> Self {
        Self {
            accepted: true,
            reason: None,
        }
    }

    pub fn rejected(reason: impl Into<String>) -> Self {
        Self {
            accepted: false,
            reason: Some(reason.into()),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentModelOption {
    #[serde(default)]
    pub provider_id: Option<String>,
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub is_default: bool,
    pub input_modalities: Vec<String>,
    #[serde(default)]
    pub image_input: ImageInputEligibility,
    pub default_reasoning_effort: Option<String>,
    pub supported_reasoning_efforts: Vec<String>,
    pub default_service_tier: Option<String>,
    pub supported_service_tiers: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentModelParameters {
    /// The model the query scope can actually read; it differs from the requested
    /// model when the adapter confirms a read-only scope.
    pub model: String,
    pub read_only: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentRuntimeFingerprint {
    pub agent: String,
    pub runtime: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentModelSelection {
    pub model: String,
    pub reasoning_effort: Option<String>,
    pub service_tier: Option<String>,
}

pub use sdable_core::session::AgentPermissionMode;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AgentProbeState {
    Ready,
    Detected,
    Missing,
    Error,
}

pub fn set_preferred_agents(
    configuration: &mut AgentConfiguration,
    adapters: Vec<String>,
) -> Result<(), ErrorInput> {
    if adapters.len() > 3 {
        return Err("at most three Preferred Agents can be selected".into());
    }
    let mut seen = BTreeSet::new();
    for adapter in &adapters {
        if !AGENTS.iter().any(|definition| definition.id == adapter) {
            return Err(sdable_core::error::ErrorInput::message(format!(
                "unsupported Agent adapter: {adapter}"
            )));
        }
        if !seen.insert(adapter.clone()) {
            return Err(sdable_core::error::ErrorInput::message(format!(
                "Preferred Agent is duplicated: {adapter}"
            )));
        }
    }
    configuration.preferred_agents = adapters;
    Ok(())
}

#[derive(Debug, Clone)]
pub(super) struct AgentDefinition {
    pub(super) id: &'static str,
    pub(super) name: &'static str,
    pub(super) command: &'static str,
}

#[derive(Debug)]
pub(super) struct AuthenticationProbe {
    pub(super) diagnostic: Option<sdable_core::error::ErrorInput>,
    pub(super) authenticated: bool,
    pub(super) account: Option<String>,
    pub(super) detail: Option<String>,
    pub(super) checked: bool,
}

pub struct AgentTurnRequest<'a, P = &'a str> {
    pub cwd: &'a Path,
    pub prompt: P,
    pub provider_title: Option<&'a str>,
    pub provider_session_id: Option<&'a str>,
    pub fork_before_turn_id: Option<&'a str>,

    pub permission_mode: AgentPermissionMode,
    pub permission_handler: Option<AgentPermissionHandler>,
    pub elicitation_handler: Option<AgentElicitationHandler>,
    pub writable_roots: &'a [PathBuf],
    pub model: Option<&'a str>,
    pub reasoning_effort: Option<&'a str>,
    pub service_tier: Option<&'a str>,
    pub images: &'a [String],
    pub image_offsets: &'a [usize],
    pub cancel: mpsc::Receiver<()>,
    pub dynamic_tools: &'a [DynamicTool],
}

pub trait AgentAdapter: Sync {
    fn version_major(&self, _version: &str) -> Option<u64> {
        None
    }

    fn list_models_for_runtime(
        &self,
        executable: &Path,
        node: Option<&Path>,
        _metadata: Option<&AgentMetadataEntry>,
        _cwd: Option<&Path>,
        budget: ModelDiscoveryBudget,
    ) -> Result<Vec<AgentModelOption>, ErrorInput> {
        self.list_models_blocking(executable, node, budget)
    }

    fn list_models_blocking(
        &self,
        _executable: &Path,
        _node: Option<&Path>,
        _budget: ModelDiscoveryBudget,
    ) -> Result<Vec<AgentModelOption>, ErrorInput> {
        Err(ErrorInput::message(
            "Agent has no standalone model query; discover it through its ACP session",
        ))
    }
}

pub(super) struct CodexAdapter;
pub(super) struct ClaudeCodeAdapter;
pub(super) struct CursorAdapter;
pub(super) struct OpenCodeAdapter;

static CODEX_ADAPTER: CodexAdapter = CodexAdapter;
static CLAUDE_CODE_ADAPTER: ClaudeCodeAdapter = ClaudeCodeAdapter;
static CURSOR_ADAPTER: CursorAdapter = CursorAdapter;
static OPENCODE_ADAPTER: OpenCodeAdapter = OpenCodeAdapter;

pub(super) fn chat_adapter(id: &str) -> Option<&'static dyn AgentAdapter> {
    match id {
        "codex" => Some(&CODEX_ADAPTER),
        "claude" => Some(&CLAUDE_CODE_ADAPTER),
        "cursor" => Some(&CURSOR_ADAPTER),
        "opencode" => Some(&OPENCODE_ADAPTER),
        _ => None,
    }
}

pub(super) const AGENTS: [AgentDefinition; 6] = [
    AgentDefinition {
        id: "codex",
        name: "Codex",
        command: "codex",
    },
    AgentDefinition {
        id: "claude",
        name: "Claude Code",
        command: "claude",
    },
    AgentDefinition {
        id: "deepseek",
        name: "DeepSeek",
        command: "dsh",
    },
    AgentDefinition {
        id: "cursor",
        name: "Cursor",
        command: "cursor-agent",
    },
    AgentDefinition {
        id: "pi",
        name: "Pi",
        command: "pi",
    },
    AgentDefinition {
        id: "opencode",
        name: "OpenCode",
        command: "opencode",
    },
];

pub fn agent_ids() -> impl Iterator<Item = &'static str> {
    AGENTS.iter().map(|definition| definition.id)
}

pub fn agent_ids_for(configuration: &AgentConfiguration) -> Vec<String> {
    AGENTS
        .iter()
        .map(|definition| definition.id.to_string())
        .chain(
            configuration
                .custom_agents
                .iter()
                .map(|agent| agent.id.clone()),
        )
        .collect()
}

pub(super) fn agent_definition(id: &str) -> Option<&'static AgentDefinition> {
    AGENTS.iter().find(|definition| definition.id == id)
}

pub(super) const CODEX_APP_RUNTIME: &str = "codex-app";

fn runtime_option_executable_with<T>(
    adapter: &str,
    option_id: &str,
    shell: impl FnOnce(&str) -> Result<T, ErrorInput>,
    app: impl FnOnce() -> Result<T, ErrorInput>,
) -> Result<T, ErrorInput> {
    let definition = agent_definition(adapter)
        .ok_or_else(|| format!("unsupported Agent adapter: {adapter}"))
        .map_err(sdable_core::error::ErrorInput::message)?;
    if adapter == "codex" && option_id == CODEX_APP_RUNTIME {
        return app();
    }
    shell(definition.command)
}

#[cfg(test)]
pub fn authentication_inventory(
    id: &str,
    cached_probe: Option<&AgentProbe>,
) -> Result<Vec<AgentAuthenticationOptionStatus>, ErrorInput> {
    let definition = integration_definition(id)
        .ok_or_else(|| format!("unsupported Agent adapter: {id}"))
        .map_err(sdable_core::error::ErrorInput::message)?;
    Ok(authentication_inventory_for_definition(
        &definition,
        cached_probe,
    ))
}

pub(super) fn authentication_inventory_for_definition(
    definition: &AgentIntegrationDefinition,
    cached_probe: Option<&AgentProbe>,
) -> Vec<AgentAuthenticationOptionStatus> {
    definition
        .authentication_options
        .clone()
        .into_iter()
        .map(|option| match option.credential_kind {
            AgentCredentialKind::ApiKey => AgentAuthenticationOptionStatus {
                diagnostic: None,
                authentication_id: option.id,
                state: if cached_probe.is_none() {
                    AgentAuthenticationPreparationState::Unchecked
                } else if cached_probe.is_some_and(|probe| probe.api_key_stored) {
                    AgentAuthenticationPreparationState::Ready
                } else {
                    AgentAuthenticationPreparationState::Missing
                },
                account: None,
                detail: None,
            },
            AgentCredentialKind::ProviderCredentials => AgentAuthenticationOptionStatus {
                diagnostic: None,
                authentication_id: option.id,
                state: AgentAuthenticationPreparationState::Unchecked,
                account: None,
                detail: None,
            },
            AgentCredentialKind::Account => AgentAuthenticationOptionStatus {
                diagnostic: None,
                authentication_id: option.id,
                state: if !cached_probe.is_some_and(|probe| probe.account_authentication_checked) {
                    AgentAuthenticationPreparationState::Unchecked
                } else if cached_probe.is_some_and(|probe| probe.account_signed_in) {
                    AgentAuthenticationPreparationState::Ready
                } else {
                    AgentAuthenticationPreparationState::Missing
                },
                account: cached_probe.and_then(|probe| probe.account.clone()),
                detail: cached_probe.and_then(|probe| probe.account_authentication_detail.clone()),
            },
        })
        .collect()
}

#[cfg(test)]
mod runtime_discovery_tests;

pub fn agent_version_major(adapter: &str, version: &str) -> Option<u64> {
    chat_adapter(adapter).and_then(|adapter| adapter.version_major(version))
}
