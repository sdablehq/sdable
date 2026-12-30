use super::*;
use sdable_core::error::{ErrorInput, ErrorScope};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentRuntimeOptionProbe {
    pub id: String,
    pub label: String,
    pub available: bool,
    pub checked: bool,
    pub version: Option<String>,
    pub executable_path: Option<PathBuf>,
    pub detail: Option<String>,
    #[serde(skip)]
    pub diagnostic: Option<ErrorInput>,
}

pub(crate) fn runtime_option_probes_for_blocking(
    definitions: &[AgentIntegrationDefinition],
    configuration: &AgentConfiguration,
    node: Option<&Path>,
    resource_dir: &Path,
    publish: impl Fn(&str, &AgentRuntimeOptionProbe) + Sync,
) {
    runtime_option_probes_with(
        definitions,
        configuration,
        node,
        resource_dir,
        resolve_many_from_login_shell_blocking,
        publish,
    );
}

#[expect(
    clippy::disallowed_methods,
    reason = "The scoped probe owner joins every runtime option and preserves the option identity and typed panic failure."
)]
fn runtime_option_probes_with(
    definitions: &[AgentIntegrationDefinition],
    configuration: &AgentConfiguration,
    node: Option<&Path>,
    resource_dir: &Path,
    resolve: impl FnOnce(&[String]) -> Result<BTreeMap<String, Option<PathBuf>>, ErrorInput>,
    publish: impl Fn(&str, &AgentRuntimeOptionProbe) + Sync,
) {
    let commands = definitions
        .iter()
        .filter(|definition| {
            !configuration
                .custom_agents
                .iter()
                .any(|agent| agent.id == definition.adapter)
        })
        .filter(|definition| {
            definition.runtime_options.iter().any(|option| {
                !(definition.adapter == "codex" && option.id == CODEX_APP_RUNTIME)
                    && configuration
                        .cli_settings(&definition.adapter, &option.id)
                        .program
                        .is_none()
            })
        })
        .filter_map(|definition| {
            (definition.adapter != "cursor")
                .then(|| agent_definition(&definition.adapter))
                .flatten()
        })
        .map(|definition| definition.command.to_string())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect::<Vec<_>>();
    let resolution = if commands.is_empty() {
        Ok(BTreeMap::new())
    } else {
        resolve(&commands)
    };
    let publish = &publish;
    std::thread::scope(|scope| {
        for definition in definitions {
            let custom = configuration
                .custom_agents
                .iter()
                .find(|agent| agent.id == definition.adapter);
            for option in &definition.runtime_options {
                let settings = configuration.cli_settings(&definition.adapter, &option.id);
                let resolved = settings
                    .program
                    .clone()
                    .map(|path| Ok(Some(path)))
                    .unwrap_or_else(|| {
                        runtime_option_executable_from(
                            &definition.adapter,
                            &option.id,
                            resource_dir,
                            resolution.as_ref(),
                        )
                    });
                scope.spawn(move || {
                    let probe = crate::response::unwind::sync(
                        "runtime_option_probe",
                        std::panic::AssertUnwindSafe(|| {
                            probe_with_cli(
                                &settings,
                                &definition.adapter,
                                option,
                                custom,
                                resolved,
                                node,
                            )
                        }),
                    )
                    .unwrap_or_else(|error| AgentRuntimeOptionProbe {
                        id: option.id.clone(),
                        label: option.label.clone(),
                        available: false,
                        checked: true,
                        version: None,
                        executable_path: None,
                        detail: Some(error.technical_detail.clone()),
                        diagnostic: Some(error.into()),
                    });
                    publish(&definition.adapter, &probe);
                });
            }
        }
    });
}

#[cfg(feature = "native-acceptance-test-support")]
pub(crate) static TEST_CODEX_APP_LOOKUP: std::sync::OnceLock<
    fn() -> Result<Option<PathBuf>, ErrorInput>,
> = std::sync::OnceLock::new();

fn runtime_option_executable_from(
    adapter: &str,
    option_id: &str,
    resource_dir: &Path,
    resolution: Result<&BTreeMap<String, Option<PathBuf>>, &ErrorInput>,
) -> Result<Option<PathBuf>, ErrorInput> {
    if adapter == "cursor" {
        return Ok(Some(resource_dir.join("sdable-cursor-sdk.mjs")));
    }
    runtime_option_executable_with(
        adapter,
        option_id,
        |command| {
            let resolution = resolution.map_err(Clone::clone)?;
            Ok(resolution.get(command).cloned().flatten())
        },
        || {
            #[cfg(feature = "native-acceptance-test-support")]
            if let Some(resolve) = TEST_CODEX_APP_LOOKUP.get() {
                return resolve();
            }
            codex_app::executable().map(Some)
        },
    )
}

#[cfg(test)]
pub(crate) fn runtime_option_probe(
    adapter: &str,
    option: &AgentRuntimeOptionDefinition,
    custom: Option<&CustomAgentDefinition>,
    executable: Result<Option<PathBuf>, ErrorInput>,
    node: Option<&Path>,
) -> AgentRuntimeOptionProbe {
    probe_with_cli(
        &LaunchSettings::default(),
        adapter,
        option,
        custom,
        executable,
        node,
    )
}

fn probe_with_cli(
    settings: &LaunchSettings,
    adapter: &str,
    option: &AgentRuntimeOptionDefinition,
    custom: Option<&CustomAgentDefinition>,
    executable: Result<Option<PathBuf>, ErrorInput>,
    node: Option<&Path>,
) -> AgentRuntimeOptionProbe {
    let mut probe = AgentRuntimeOptionProbe {
        id: option.id.clone(),
        label: option.label.clone(),
        available: false,
        checked: true,
        version: None,
        executable_path: None,
        detail: None,
        diagnostic: None,
    };
    if let Some(custom) = custom {
        probe.available = true;
        probe.executable_path = Some(custom.program.clone());
        return probe;
    }
    if adapter == "cursor" && node.is_none() {
        probe.detail =
            Some("Cursor SDK detection requires the configured Node runtime".to_string());
        return probe;
    }
    match executable {
        Ok(Some(executable)) if executable.is_file() => {
            probe.executable_path = Some(executable.clone());
            probe.available = true;
            let launchers = CliLaunchers::default();
            match launchers
                .command(adapter, settings, &executable, false)
                .and_then(|path| observe_runtime_identity_blocking(adapter, &path, node))
            {
                Ok(identity) => {
                    probe.available = true;
                    probe.version = Some(identity.version);
                }
                Err(error) => {
                    probe.detail = Some(error.as_error().to_string());
                    probe.diagnostic = Some(error);
                }
            }
        }
        Ok(Some(executable)) => {
            let error: ErrorInput = ErrorScope::named("refresh_agent_availability")
                .message(format!("{} was not found", executable.display()))
                .into();
            probe.detail = Some(error.as_error().to_string());
            probe.diagnostic = Some(error);
        }
        Ok(None) => {
            probe.detail = Some(format!(
                "{adapter} runtime {} was not found through the login shell",
                option.id
            ));
        }
        Err(error) => {
            let error: ErrorInput = ErrorScope::named("refresh_agent_availability")
                .capture(error)
                .into();
            probe.detail = Some(error.as_error().to_string());
            probe.diagnostic = Some(error);
        }
    }
    probe
}

#[cfg(test)]
mod tests;

#[cfg(all(test, target_os = "macos"))]
#[path = "../../../../../../quality/cases/rust/desktop/agents/catalog/codex_app_live_tests.rs"]
mod codex_app_live_tests;
