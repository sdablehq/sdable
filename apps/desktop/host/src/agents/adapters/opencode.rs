use super::*;

impl AgentAdapter for OpenCodeAdapter {
    fn version_major(&self, version: &str) -> Option<u64> {
        let version = version
            .trim()
            .strip_prefix("opencode ")
            .unwrap_or(version.trim());
        let version = version.strip_prefix('v').unwrap_or(version);
        let core = version.split(['-', '+']).next()?;
        let parts = core.split('.').collect::<Vec<_>>();
        if parts.len() != 3
            || parts
                .iter()
                .any(|part| part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()))
        {
            return None;
        }
        parts[0].parse().ok()
    }

    fn list_models_blocking(
        &self,
        _executable: &Path,
        _node: Option<&Path>,
        _budget: ModelDiscoveryBudget,
    ) -> Result<Vec<AgentModelOption>, ErrorInput> {
        Err("OpenCode 接口版本未知；请显式刷新 Agent 信息或模型".into())
    }

    fn list_models_for_runtime(
        &self,
        executable: &Path,
        node: Option<&Path>,
        metadata: Option<&AgentMetadataEntry>,
        cwd: Option<&Path>,
        budget: ModelDiscoveryBudget,
    ) -> Result<Vec<AgentModelOption>, ErrorInput> {
        let entry = metadata
            .filter(|entry| entry.adapter == "opencode" && entry.executable_path == executable)
            .ok_or_else(|| {
                ErrorInput::message("OpenCode 当前入口没有已保存版本；请显式刷新 Agent 信息或模型")
            })?;
        let major = self
            .version_major(&entry.version)
            .filter(|major| entry.version_major.is_none_or(|saved| saved == *major))
            .ok_or_else(|| {
                ErrorInput::message("OpenCode 已保存版本无法识别；请显式刷新 Agent 信息或模型")
            })?;
        let args: &[&str] = match major {
            1 => &["models", "--verbose"],
            2 => &["--standalone", "api", "GET", "/api/model"],
            _ => {
                return Err(ErrorInput::message(format!(
                    "OpenCode 接口大版本 {major} 尚不支持；请显式刷新 Agent 信息或模型"
                )));
            }
        };
        let mut command = Command::new(executable);
        command.args(args);
        if let Some(cwd) = cwd {
            command.current_dir(cwd);
        }
        if let Some(node) = node {
            sdable_core::node_runtime::configure_node_runtime_path(&mut command, node)
                .map_err(ErrorInput::message)?;
        }
        let output = run_model_command_blocking(command, budget)?;
        if !output.status.success() {
            return Err(probe_command_failure(
                "modelCatalog",
                &output,
                budget.timeout(),
            ));
        }
        let stdout = String::from_utf8_lossy(&output.stdout);
        if major == 1 {
            parse_opencode_models(&stdout)
        } else {
            parse_v2_models(&stdout)
        }
    }
}

fn parse_v2_models(output: &str) -> Result<Vec<AgentModelOption>, ErrorInput> {
    let value: Value = serde_json::from_str(output)
        .map_err(|error| ErrorInput::from(error).context("OpenCode v2 /api/model 返回无效 JSON"))?;
    let data = value
        .get("data")
        .and_then(Value::as_array)
        .ok_or_else(|| ErrorInput::message("OpenCode v2 /api/model 缺少 data 模型数组"))?;
    let mut models = Vec::new();
    for model in data {
        if model.get("disabled").and_then(Value::as_bool) == Some(true) {
            continue;
        }
        let provider = model
            .get("providerID")
            .and_then(Value::as_str)
            .filter(|id| !id.is_empty())
            .ok_or_else(|| ErrorInput::message("OpenCode v2 模型缺少 providerID"))?;
        let model_id = model
            .get("id")
            .and_then(Value::as_str)
            .filter(|id| !id.is_empty())
            .ok_or_else(|| ErrorInput::message("OpenCode v2 模型缺少 id"))?;
        let id = format!("{provider}/{model_id}");
        let supported_reasoning_efforts = model
            .get("variants")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter(|variant| variant.get("disabled").and_then(Value::as_bool) != Some(true))
            .filter(|variant| {
                variant
                    .get("settings")
                    .and_then(Value::as_object)
                    .is_some_and(|settings| {
                        settings.contains_key("reasoningEffort")
                            || settings.contains_key("reasoning_effort")
                            || settings.contains_key("thinkingBudget")
                            || settings.contains_key("thinking")
                    })
            })
            .filter_map(|variant| variant.get("id").and_then(Value::as_str))
            .map(str::to_owned)
            .collect();
        models.push(AgentModelOption {
            provider_id: Some(provider.to_string()),
            name: model
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or(&id)
                .to_owned(),
            description: model
                .get("description")
                .and_then(Value::as_str)
                .map(str::to_owned),
            is_default: model
                .get("default")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            input_modalities: model
                .pointer("/capabilities/input")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect(),
            image_input: Default::default(),
            default_reasoning_effort: None,
            supported_reasoning_efforts,
            default_service_tier: None,
            supported_service_tiers: Vec::new(),
            id,
        });
    }
    if models.is_empty() {
        return Err("OpenCode v2 /api/model 未返回可用模型".into());
    }
    Ok(models)
}

#[cfg(test)]
mod tests;
