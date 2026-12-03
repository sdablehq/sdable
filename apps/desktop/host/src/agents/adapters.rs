use super::*;
use sdable_core::error::ErrorInput;

impl AgentAdapter for CodexAdapter {
    fn list_models_blocking(
        &self,
        executable: &Path,
        node: Option<&Path>,
        budget: ModelDiscoveryBudget,
    ) -> Result<Vec<AgentModelOption>, ErrorInput> {
        list_codex_models_blocking(executable, node, budget)
    }
}

impl AgentAdapter for ClaudeCodeAdapter {
    fn list_models_blocking(
        &self,
        _executable: &Path,
        _node: Option<&Path>,
        _budget: ModelDiscoveryBudget,
    ) -> Result<Vec<AgentModelOption>, ErrorInput> {
        Ok(list_claude_models())
    }
}

impl AgentAdapter for CursorAdapter {
    fn list_models_blocking(
        &self,
        executable: &Path,
        node: Option<&Path>,
        budget: ModelDiscoveryBudget,
    ) -> Result<Vec<AgentModelOption>, ErrorInput> {
        let output = run_model_probe_blocking(executable, &["models"], node, budget)?;
        let text = output_text(&output);
        if !output.status.success() {
            let detail = first_nonempty_line(&text)
                .unwrap_or_else(|| "Cursor model catalog command failed".to_string());
            let explicit_authentication = matches!(
                detail.as_str(),
                "Error: Authentication required. Run 'agent login', pass --api-key/--auth-token, or set CURSOR_API_KEY/CURSOR_AUTH_TOKEN."
                    | "Authentication failed: your Cursor credentials or API key are invalid or expired."
            );
            let error = ErrorInput::message(detail);
            return Err(if explicit_authentication {
                authentication_required(error)
            } else {
                error
            });
        }
        parse_cursor_models(&text)
    }
}

mod opencode;

#[cfg(test)]
pub(super) fn version_output_for_blocking(
    _definition: &AgentDefinition,
    executable: &Path,
    node: &Path,
) -> Result<String, ErrorInput> {
    let output = run_probe_blocking(executable, &["--version"], Some(node))?;
    if !output.status.success() {
        return Err(probe_command_failure("version", &output, PROBE_TIMEOUT));
    }
    Ok(output_text(&output))
}

pub(crate) fn adapter_chat_capability_implemented(id: &str) -> bool {
    chat_adapter(id).is_some() || agent_definition(id).is_none()
}

async fn authentication_probe(
    id: &str,
    executable: &Path,
    api_key_enabled: bool,
    node: Option<&Path>,
) -> AuthenticationProbe {
    if api_key_enabled {
        return match load_stored_api_key(id).await {
            Ok(Some(_)) => AuthenticationProbe {
                diagnostic: None,
                authenticated: true,
                account: None,
                detail: None,
                checked: true,
            },
            Ok(None) => AuthenticationProbe {
                diagnostic: None,
                authenticated: false,
                account: None,
                detail: Some(
                    "the selected API key is not present in the system Keychain".to_string(),
                ),
                checked: true,
            },
            Err(error) => AuthenticationProbe {
                authenticated: false,
                account: None,
                detail: Some(error.as_error().to_string()),
                diagnostic: Some(error.into()),
                checked: false,
            },
        };
    }
    if id == "deepseek" {
        return AuthenticationProbe {
            diagnostic: None,
            authenticated: false,
            account: None,
            detail: Some(
                "DeepSeek Harness authenticates through DEEPSEEK_API_KEY; enable the API key connection"
                    .to_string(),
            ),
            checked: false,
        };
    }
    if id == "pi" {
        let executable = executable.to_path_buf();
        let node = node.map(Path::to_path_buf);
        return crate::control_plane::blocking::run(
            "Pi authentication RPC observation",
            move || {
                Ok(pi_authentication_probe_blocking(
                    &executable,
                    node.as_deref(),
                ))
            },
        )
        .await
        .unwrap_or_else(|error| AuthenticationProbe {
            authenticated: false,
            account: None,
            detail: Some(error.as_error().to_string()),
            diagnostic: Some(error.into()),
            checked: false,
        });
    }
    let args: &[&str] = match id {
        "codex" => &["login", "status"],
        "claude" => &["auth", "status"],
        "cursor" => &["status", "--format", "json"],
        "opencode" => &["auth", "list"],
        _ => {
            return AuthenticationProbe {
                diagnostic: None,
                authenticated: false,
                account: None,
                detail: Some("unsupported Agent adapter".to_string()),
                checked: false,
            };
        }
    };
    match run_probe(executable, args, node).await {
        Ok(output) => {
            let text = output_text(&output);
            if id == "claude" {
                let stdout = String::from_utf8_lossy(&output.stdout);
                return parse_claude_authentication_probe(&stdout, output.status.success());
            }
            if id == "cursor" {
                return parse_cursor_authentication_probe(&text, output.status.success());
            }
            if id == "opencode" {
                let credential_count = output
                    .status
                    .success()
                    .then(|| parse_opencode_credential_count(&text))
                    .flatten();
                return AuthenticationProbe {
                    diagnostic: None,
                    authenticated: false,
                    account: None,
                    detail: Some(match credential_count {
                        Some(count) => format!("OpenCode reports {count} stored provider credentials; authentication has not been verified"),
                        None => first_nonempty_line(&text).unwrap_or_else(|| "OpenCode provider credentials could not be inspected through `opencode auth list`".to_string()),
                    }),
                    checked: credential_count.is_some(),
                };
            }
            let detail = text.trim();
            let missing = !output.status.success() && detail == "Not logged in";
            let known_success = output.status.success()
                && (detail.starts_with("Logged in using ")
                    || detail.starts_with("API key configured - "));
            let diagnostic = (!missing && !known_success).then(|| {
                ErrorInput::message(if detail.is_empty() {
                    "Codex login status returned no output".to_string()
                } else {
                    text.clone()
                })
            });
            AuthenticationProbe {
                diagnostic,
                authenticated: known_success,
                account: (known_success && detail.starts_with("Logged in using "))
                    .then(|| detail.to_string()),
                detail: (!known_success).then(|| {
                    if detail.is_empty() {
                        "Codex login status returned no output".to_string()
                    } else {
                        text.clone()
                    }
                }),
                checked: missing || known_success,
            }
        }
        Err(error) => AuthenticationProbe {
            authenticated: false,
            account: None,
            detail: Some(error.as_error().to_string()),
            diagnostic: Some(error.into()),
            checked: false,
        },
    }
}

pub(crate) async fn account_authentication_status(
    id: &str,
    executable: &Path,
    node: Option<&Path>,
) -> Result<AgentAuthenticationOptionStatus, ErrorInput> {
    account_authentication_status_from_probe(
        id,
        authentication_probe(id, executable, false, node).await,
    )
}

pub(super) fn account_authentication_status_from_probe(
    id: &str,
    probe: AuthenticationProbe,
) -> Result<AgentAuthenticationOptionStatus, ErrorInput> {
    let mut probe = probe;
    if !probe.checked && probe.diagnostic.is_none() {
        probe.diagnostic =
            Some(ErrorInput::message(probe.detail.clone().unwrap_or_else(
                || "authentication status was not observed".into(),
            )));
    }
    let option = integration_definition(id)
        .and_then(|definition| {
            definition
                .authentication_options
                .into_iter()
                .find(|option| option.credential_kind != AgentCredentialKind::ApiKey)
        })
        .ok_or_else(|| format!("{id} has no native authentication option"))
        .map_err(sdable_core::error::ErrorInput::message)?;
    Ok(AgentAuthenticationOptionStatus {
        diagnostic: probe.diagnostic,
        authentication_id: option.id,
        state: if id == "opencode" && probe.checked {
            AgentAuthenticationPreparationState::Unchecked
        } else if probe.authenticated {
            AgentAuthenticationPreparationState::Ready
        } else if probe.checked {
            AgentAuthenticationPreparationState::Missing
        } else {
            AgentAuthenticationPreparationState::Error
        },
        account: probe.account,
        detail: probe.detail,
    })
}

pub(super) fn parse_cursor_authentication_probe(
    output: &str,
    command_succeeded: bool,
) -> AuthenticationProbe {
    let value = match serde_json::from_str::<Value>(output.trim()) {
        Ok(value) => value,
        Err(error) => {
            return AuthenticationProbe {
                authenticated: false,
                account: None,
                detail: Some(format!(
                    "Cursor returned an invalid authentication status: {error}"
                )),
                diagnostic: Some(error.into()),
                checked: false,
            };
        }
    };
    let Some(authenticated) = value.get("isAuthenticated").and_then(Value::as_bool) else {
        return AuthenticationProbe {
            diagnostic: None,
            authenticated: false,
            account: None,
            detail: Some("Cursor authentication status omitted `isAuthenticated`".to_string()),
            checked: false,
        };
    };
    if authenticated && !command_succeeded {
        return AuthenticationProbe {
            diagnostic: None,
            authenticated: false,
            account: None,
            detail: Some(
                "Cursor authentication status contradicted the command result".to_string(),
            ),
            checked: false,
        };
    }
    AuthenticationProbe {
        diagnostic: None,
        authenticated,
        account: authenticated
            .then(|| {
                value
                    .pointer("/userInfo/email")
                    .and_then(Value::as_str)
                    .map(str::to_string)
            })
            .flatten(),
        detail: (!authenticated).then(|| {
            value
                .get("status")
                .and_then(Value::as_str)
                .unwrap_or("Cursor account is not authenticated")
                .to_string()
        }),
        checked: true,
    }
}

pub(super) fn parse_cursor_models(output: &str) -> Result<Vec<AgentModelOption>, ErrorInput> {
    let models = output
        .lines()
        .filter_map(|line| {
            let line = line.trim();
            let (id, label) = line.split_once(" - ")?;
            if id.is_empty() || label.is_empty() {
                return None;
            }
            let is_default = label.contains("default)");
            let name = label
                .replace(" (current, default)", "")
                .replace(" (default, current)", "")
                .replace(" (default)", "")
                .replace(" (current)", "");
            Some(AgentModelOption {
                provider_id: None,
                id: id.to_string(),
                name,
                description: None,
                is_default,
                input_modalities: vec!["text".to_string()],
                image_input: Default::default(),
                default_reasoning_effort: None,
                supported_reasoning_efforts: Vec::new(),
                default_service_tier: None,
                supported_service_tiers: Vec::new(),
            })
        })
        .collect::<Vec<_>>();
    if models.is_empty() {
        return Err("Cursor `models` returned no parseable account models".into());
    }
    Ok(models)
}

pub(super) fn parse_opencode_models(output: &str) -> Result<Vec<AgentModelOption>, ErrorInput> {
    let lines = output.lines().map(str::trim).collect::<Vec<_>>();
    let mut models = Vec::new();
    let mut index = 0;
    while index < lines.len() {
        let id = lines[index];
        index += 1;
        if id.is_empty() {
            continue;
        }
        if id.chars().any(char::is_whitespace)
            || !id
                .split_once('/')
                .is_some_and(|(provider, model)| !provider.is_empty() && !model.is_empty())
        {
            return Err(sdable_core::error::ErrorInput::message(format!(
                "OpenCode verbose catalog returned an invalid model id: {id}"
            )));
        }
        while index < lines.len() && lines[index].is_empty() {
            index += 1;
        }
        let mut json_text = String::new();
        let metadata = loop {
            let Some(line) = lines.get(index) else {
                break Value::Null;
            };
            if json_text.is_empty()
                && line
                    .split_once('/')
                    .is_some_and(|(provider, model)| !provider.is_empty() && !model.is_empty())
                && !line.chars().any(char::is_whitespace)
            {
                break Value::Null;
            }
            index += 1;
            json_text.push_str(line);
            json_text.push('\n');
            match serde_json::from_str::<Value>(&json_text) {
                Ok(value) => break value,
                Err(error) if error.is_eof() => continue,
                Err(error) => {
                    let detail = format!(
                        "OpenCode verbose catalog returned invalid metadata for {id}: {error}"
                    );
                    return Err(ErrorInput::from(error).context(detail));
                }
            }
        };
        let supported_reasoning_efforts = metadata
            .get("variants")
            .and_then(Value::as_object)
            .into_iter()
            .flat_map(|variants| variants.iter())
            .filter(|(_, value)| {
                !value
                    .get("disabled")
                    .and_then(Value::as_bool)
                    .unwrap_or(false)
                    && (value.get("reasoningEffort").is_some()
                        || value.get("reasoning_effort").is_some())
            })
            .map(|(variant, _)| variant.clone())
            .collect::<Vec<_>>();
        let mut input_modalities = vec!["text".to_string()];
        if metadata
            .pointer("/capabilities/attachment")
            .and_then(Value::as_bool)
            .unwrap_or(false)
        {
            input_modalities.push("image".to_string());
        }
        models.push(AgentModelOption {
            provider_id: id.split_once('/').map(|(provider, _)| provider.to_string()),
            id: id.to_string(),
            name: metadata
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or(id)
                .to_string(),
            description: metadata
                .get("description")
                .and_then(Value::as_str)
                .map(str::to_string),
            is_default: metadata
                .get("default")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            input_modalities,
            image_input: Default::default(),
            default_reasoning_effort: supported_reasoning_efforts
                .iter()
                .find(|variant| variant.as_str() == "default")
                .cloned(),
            supported_reasoning_efforts,
            default_service_tier: None,
            supported_service_tiers: Vec::new(),
        });
    }
    if models.is_empty() {
        return Err("OpenCode `models --verbose` returned no account models".into());
    }
    Ok(models)
}

pub(super) fn parse_claude_authentication_probe(
    output: &str,
    command_succeeded: bool,
) -> AuthenticationProbe {
    let value = match serde_json::from_str::<Value>(output.trim()) {
        Ok(value) => value,
        Err(error) => {
            return AuthenticationProbe {
                authenticated: false,
                account: None,
                detail: Some(format!(
                    "Claude Code returned an invalid authentication status: {error}"
                )),
                diagnostic: Some(error.into()),
                checked: false,
            };
        }
    };
    let Some(logged_in) = value.get("loggedIn").and_then(Value::as_bool) else {
        return AuthenticationProbe {
            diagnostic: None,
            authenticated: false,
            account: None,
            detail: Some(
                "Claude Code authentication status did not include a boolean `loggedIn` field"
                    .to_string(),
            ),
            checked: false,
        };
    };
    if logged_in != command_succeeded {
        return AuthenticationProbe {
            diagnostic: None,
            authenticated: false,
            account: None,
            detail: Some(
                "Claude Code authentication status disagreed with the command exit status"
                    .to_string(),
            ),
            checked: false,
        };
    }
    let auth_method = value
        .get("authMethod")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty());
    let api_provider = value
        .get("apiProvider")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty());
    let detail = if logged_in {
        match (auth_method, api_provider) {
            (Some(method), Some(provider)) => Some(format!("Claude Code · {method} · {provider}")),
            (Some(method), None) => Some(format!("Claude Code · {method}")),
            (None, Some(provider)) => Some(format!("Claude Code · {provider}")),
            (None, None) => None,
        }
    } else {
        Some("Claude Code reports no signed-in account".to_string())
    };
    AuthenticationProbe {
        diagnostic: None,
        authenticated: logged_in,
        account: None,
        detail,
        checked: true,
    }
}

pub(super) fn parse_opencode_credential_count(output: &str) -> Option<usize> {
    output.lines().find_map(|line| {
        let normalized = line
            .chars()
            .filter(|character| !character.is_control())
            .collect::<String>();
        let words = normalized.split_whitespace().collect::<Vec<_>>();
        words.windows(2).find_map(|pair| {
            let count = pair[0]
                .trim_matches(|character: char| !character.is_ascii_digit())
                .parse::<usize>()
                .ok()?;
            let unit = pair[1].trim_matches(|character: char| !character.is_alphabetic());
            (unit.eq_ignore_ascii_case("credential") || unit.eq_ignore_ascii_case("credentials"))
                .then_some(count)
        })
    })
}

pub fn opencode_auth_configuration_path() -> Result<PathBuf, ErrorInput> {
    let data_home = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/share")))
        .ok_or_else(|| "OpenCode data directory could not be resolved")?;
    let path = data_home.join("opencode/auth.json");
    path.is_file()
        .then_some(path)
        .ok_or_else(|| "OpenCode credentials are not configured".into())
}

pub(super) fn pi_authentication_probe_blocking(
    executable: &Path,
    node: Option<&Path>,
) -> AuthenticationProbe {
    match run_pi_available_models_probe_blocking(executable, node)
        .and_then(|response| parse_pi_available_providers(&response))
    {
        Ok(providers) => {
            let authenticated = !providers.is_empty();
            AuthenticationProbe {
                diagnostic: None,
                authenticated,
                account: authenticated
                    .then(|| providers.into_iter().collect::<Vec<_>>().join(", ")),
                detail: (!authenticated).then(|| {
                    "Pi reports no available models; run /login or configure a provider".to_string()
                }),
                checked: true,
            }
        }
        Err(error) => AuthenticationProbe {
            authenticated: false,
            account: None,
            detail: Some(format!(
                "Pi provider status could not be queried through its RPC API: {error}",
                error = error.as_error()
            )),
            diagnostic: Some(error.into()),
            checked: false,
        },
    }
}

pub(super) fn parse_pi_available_providers(response: &str) -> Result<BTreeSet<String>, ErrorInput> {
    let value = serde_json::from_str::<Value>(response).map_err(ErrorInput::from)?;
    if value.get("success").and_then(Value::as_bool) != Some(true) {
        return Err(ErrorInput::message(
            value
                .get("error")
                .and_then(Value::as_str)
                .unwrap_or("Pi rejected the provider-status request"),
        ));
    }
    let models = value
        .pointer("/data/models")
        .and_then(Value::as_array)
        .ok_or_else(|| "Pi RPC response did not contain data.models")?;
    Ok(models
        .iter()
        .filter_map(|model| model.get("provider").and_then(Value::as_str))
        .map(str::to_string)
        .collect())
}

#[cfg(test)]
mod authentication_tests;
