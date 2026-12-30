use super::*;
use crate::agents::RpcResponseError;
use sdable_core::error::ErrorInput;
use std::time::Instant;

pub(crate) const MODEL_DISCOVERY_TIMEOUT: Duration = Duration::from_secs(30);

#[derive(Debug, Clone, Copy)]
pub struct ModelDiscoveryBudget {
    started: Instant,
    timeout: Duration,
}

impl Default for ModelDiscoveryBudget {
    fn default() -> Self {
        Self::new(MODEL_DISCOVERY_TIMEOUT)
    }
}

impl ModelDiscoveryBudget {
    pub(crate) fn new(timeout: Duration) -> Self {
        Self {
            started: Instant::now(),
            timeout,
        }
    }

    pub(crate) fn remaining(self, stage: &str) -> Result<Duration, ErrorInput> {
        self.timeout
            .checked_sub(self.started.elapsed())
            .filter(|remaining| !remaining.is_zero())
            .ok_or_else(|| self.timed_out(stage))
    }

    pub(crate) fn timed_out(self, stage: &str) -> ErrorInput {
        crate::control_plane::process::execution_timed_out(
            stage,
            self.timeout,
            self.started.elapsed(),
            None,
        )
    }

    pub(crate) fn started(self) -> Instant {
        self.started
    }

    pub(crate) fn elapsed(self) -> Duration {
        self.started.elapsed()
    }
    pub(crate) fn timeout(self) -> Duration {
        self.timeout
    }
}

#[cfg(test)]
pub(crate) fn discover_models_blocking(
    adapter: &str,
    executable: &Path,
    node: &Path,
) -> Result<Vec<AgentModelOption>, ErrorInput> {
    discover_models_with_budget(
        adapter,
        executable,
        Some(node),
        ModelDiscoveryBudget::default(),
    )
}

#[cfg(test)]
pub(crate) fn discover_models_with_budget(
    adapter: &str,
    executable: &Path,
    node: Option<&Path>,
    budget: ModelDiscoveryBudget,
) -> Result<Vec<AgentModelOption>, ErrorInput> {
    chat_adapter(adapter)
        .ok_or_else(|| format!("{adapter} has no standalone model query"))
        .map_err(sdable_core::error::ErrorInput::message)?
        .list_models_blocking(executable, node, budget)
}

pub(crate) fn discover_models_with_metadata(
    adapter: &str,
    executable: &Path,
    node: Option<&Path>,
    metadata: Option<&AgentMetadataEntry>,
    cwd: Option<&Path>,
    budget: ModelDiscoveryBudget,
) -> Result<Vec<AgentModelOption>, ErrorInput> {
    chat_adapter(adapter)
        .ok_or_else(|| ErrorInput::message(format!("{adapter} has no standalone model query")))?
        .list_models_for_runtime(executable, node, metadata, cwd, budget)
}

pub(in crate::agents) fn list_codex_models_blocking(
    executable: &Path,
    node: Option<&Path>,
    budget: ModelDiscoveryBudget,
) -> Result<Vec<AgentModelOption>, ErrorInput> {
    list_codex_models_for_auth(executable, node, budget, None)
}

pub(crate) fn list_codex_models_for_auth(
    executable: &Path,
    node: Option<&Path>,
    budget: ModelDiscoveryBudget,
    api_key: Option<&str>,
) -> Result<Vec<AgentModelOption>, ErrorInput> {
    let initialize = "{\"id\":1,\"method\":\"initialize\",\"params\":{\"clientInfo\":{\"name\":\"sdable\",\"version\":\"0.1.0\"},\"capabilities\":{\"experimentalApi\":true}}}\n";
    let after_initialize = concat!(
        "{\"method\":\"initialized\"}\n",
        "{\"id\":2,\"method\":\"model/list\",\"params\":{\"includeHidden\":false,\"limit\":100}}\n"
    );
    budget.remaining("initialize")?;
    let mut command = std::process::Command::new(executable);
    command
        .args(["app-server", "--stdio"])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .env_remove("CODEX_API_KEY")
        .env_remove("DEFAULT_AUTH_REQUEST");
    if let Some(key) = api_key {
        command.env("CODEX_API_KEY", key);
    }
    if let Some(node) = node {
        sdable_core::node_runtime::configure_node_runtime_path(&mut command, node)
            .map_err(ErrorInput::message)?;
    }
    let text = super::super::adapter_process::run_initialized_json_rpc_command_probe_blocking(
        command,
        initialize,
        after_initialize,
        2,
        budget,
    )?;
    let response = text
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .find(|value| value.get("id").and_then(Value::as_i64) == Some(2))
        .ok_or_else(|| format!("Codex model/list did not return a response: {text}"))
        .map_err(sdable_core::error::ErrorInput::message)?;
    if let Some(error) = response.get("error") {
        let source = RpcResponseError::from_value(error);
        let detail = format!("Codex model/list failed: {source}");
        return Err(ErrorInput::source(source).context(detail));
    }
    let models = response
        .pointer("/result/data")
        .and_then(Value::as_array)
        .ok_or_else(|| "Codex model/list response did not contain result.data")?
        .iter()
        .filter_map(codex_model_option)
        .collect::<Vec<_>>();
    Ok(models)
}

fn codex_model_option(model: &Value) -> Option<AgentModelOption> {
    if model
        .get("hidden")
        .and_then(Value::as_bool)
        .unwrap_or(false)
    {
        return None;
    }
    let id = model
        .get("model")
        .or_else(|| model.get("id"))
        .and_then(Value::as_str)?
        .to_string();
    let supported_service_tiers = model
        .get("serviceTiers")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|tier| tier.get("id").and_then(Value::as_str))
        .chain(
            model
                .get("additionalSpeedTiers")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(Value::as_str),
        )
        .filter(|tier| *tier == "fast")
        .map(str::to_string)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect::<Vec<_>>();
    Some(AgentModelOption {
        provider_id: None,
        name: model
            .get("displayName")
            .and_then(Value::as_str)
            .unwrap_or(&id)
            .to_string(),
        description: model
            .get("description")
            .and_then(Value::as_str)
            .map(str::to_string),
        is_default: model
            .get("isDefault")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        input_modalities: model
            .get("inputModalities")
            .and_then(Value::as_array)
            .map(|values| {
                values
                    .iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_else(|| vec!["text".to_string()]),
        image_input: Default::default(),
        default_reasoning_effort: model
            .get("defaultReasoningEffort")
            .and_then(Value::as_str)
            .map(str::to_string),
        supported_reasoning_efforts: model
            .get("supportedReasoningEfforts")
            .and_then(Value::as_array)
            .map(|values| {
                values
                    .iter()
                    .filter_map(|value| {
                        value
                            .get("reasoningEffort")
                            .or_else(|| value.get("effort"))
                            .and_then(Value::as_str)
                    })
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default(),
        default_service_tier: model
            .get("defaultServiceTier")
            .and_then(Value::as_str)
            .filter(|tier| {
                supported_service_tiers
                    .iter()
                    .any(|supported| supported == tier)
            })
            .map(str::to_string),
        supported_service_tiers,
        id,
    })
}

pub(in crate::agents) fn list_claude_models() -> Vec<AgentModelOption> {
    vec![AgentModelOption {
            provider_id: None,
        id: "default".to_string(),
        name: "Claude Code default".to_string(),
        description: Some("Official Claude Agent ACP default model selection; concrete availability is resolved when the Session opens".to_string()),
        is_default: true,
        input_modalities: vec!["text".to_string()],
        image_input: Default::default(),
        default_reasoning_effort: None,
        supported_reasoning_efforts: Vec::new(),
        default_service_tier: None,
        supported_service_tiers: Vec::new(),
    }]
}

#[cfg(test)]
mod tests;
