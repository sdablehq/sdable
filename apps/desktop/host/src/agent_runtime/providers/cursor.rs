use super::model_discovery::DraftModelParameters;
use super::*;
use crate::agent_runtime::acp_catalog::{advertised_session_models, model_option_from_config};
use crate::agent_runtime::acp_contract::{AcpSessionConfigCategory, acp_config_option};
use crate::agent_runtime::acp_profiles::direct_acp_launch_config;
use crate::agent_runtime::{AcpMcpBridge, AcpMcpLauncher, AcpServer, SessionController};
use crate::agents;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

static CURSOR_PROVIDER: CursorProvider = CursorProvider;
pub(super) static CURSOR: ProviderDefinition = ProviderDefinition {
    acp: &CURSOR_PROVIDER,
    shared: SharedProviderExtensions {
        model_selection: ProviderModelSelection::SessionConfig("model"),
        reasoning_config_id: None,
        service_tier_config_id: None,
        model_parameters_from_session: true,
        session_title_meta_key: Some("sessionTitle"),
        permission_mapping: Some(&CURSOR_PROVIDER),
    },
    local: &CURSOR_PROVIDER,
};
pub(super) struct CursorProvider;

impl AcpProviderDefinition for CursorProvider {
    fn expected_agent_name(&self) -> Option<&'static str> {
        None
    }

    fn client_capabilities(&self) -> Value {
        let mut capabilities = super::base_client_capabilities();
        capabilities["_meta"]["parameterizedModelPicker"] = serde_json::json!(true);
        capabilities
    }
}

pub(in crate::agent_runtime) fn cursor_acp_launch_config(
    node: Option<&Path>,
    executable: &Path,
    mcp_host_script: &Path,
) -> super::super::acp_host::AcpLaunchConfig {
    let mut config = direct_acp_launch_config(
        "cursor",
        "Cursor",
        AcpProviderId::Cursor,
        node,
        executable,
        mcp_host_script,
    );
    config.removed_environment = std::collections::BTreeSet::from(["CURSOR_API_KEY".to_string()]);
    config.default_model = "default".to_string();
    config
}

impl ProviderLocalHooks for CursorProvider {
    fn launch_config(
        &self,
        material: &ProviderLaunchMaterial<'_>,
    ) -> Result<Option<super::super::acp_host::AcpLaunchConfig>, ErrorInput> {
        Ok(Some(cursor_acp_launch_config(
            material.node,
            material.executable,
            material.mcp_host_script,
        )))
    }
    fn supplement_delivery(&self) -> SupplementDelivery {
        SupplementDelivery::SdableFrame
    }
    fn replayed_user_frame(
        &self,
        blocks: &[Value],
        content: String,
        images: Vec<String>,
        image_offsets: &[usize],
    ) -> Option<super::super::sdable_frame::ReplayedUserFrame> {
        super::super::sdable_frame::decode_replayed_user_frame(
            blocks,
            content,
            images,
            image_offsets,
        )
    }
    fn idle_close_retention_reason(&self) -> Option<&'static str> {
        if cfg!(unix) {
            None
        } else {
            Some("Cursor normal close is not supported on this platform")
        }
    }

    fn supports_full_history_replay(&self) -> bool {
        true
    }

    fn default_reasoning_effort(
        &self,
        option: &Value,
        model_was_set: bool,
    ) -> Result<Value, ErrorInput> {
        if !model_was_set {
            return Err("Cursor effort default requires a confirmed model reset".into());
        }
        option
            .get("currentValue")
            .cloned()
            .ok_or_else(|| "Cursor model reset omitted its effort value".into())
    }

    fn required_authentication(&self) -> Option<&'static str> {
        Some("cursor_login")
    }

    #[cfg(unix)]
    fn request_connection_close(&self, child: &std::process::Child) -> Result<(), ErrorInput> {
        if unsafe { libc::kill(child.id() as libc::pid_t, libc::SIGTERM) } != 0 {
            return Err(ErrorInput::source(std::io::Error::last_os_error())
                .context("Could not notify Cursor ACP to close"));
        }
        Ok(())
    }

    #[cfg(unix)]
    fn expected_connection_close(&self, status: std::process::ExitStatus) -> bool {
        use std::os::unix::process::ExitStatusExt;
        status.signal() == Some(libc::SIGTERM) || status.code() == Some(128 + libc::SIGTERM)
    }
}

impl ProviderPermissionMapping for CursorProvider {
    fn supports(&self, mode: crate::agents::AgentPermissionMode) -> bool {
        mode != crate::agents::AgentPermissionMode::ApproveForMe
    }
    fn uses_session_mode(&self) -> bool {
        true
    }
    fn session_mode_config_id(&self) -> &'static str {
        "mode"
    }
    fn session_mode(&self, mode: crate::agents::AgentPermissionMode) -> Option<&'static str> {
        self.supports(mode).then_some("agent")
    }
    fn launch_environment(
        &self,
        _mode: crate::agents::AgentPermissionMode,
    ) -> std::collections::BTreeMap<String, std::ffi::OsString> {
        std::collections::BTreeMap::new()
    }
}

impl SessionController {
    pub(crate) fn discover_cursor_models_with_budget(
        &self,
        node: Option<&Path>,
        executable: &Path,
        current_dir: &Path,
        budget: agents::ModelDiscoveryBudget,
    ) -> Result<Vec<agents::AgentModelOption>, ErrorInput> {
        let config = cursor_acp_launch_config(
            node,
            executable,
            &current_dir.join("unused-sdable-mcp-host.mjs"),
        );
        self.discover_acp_models_with_budget(
            &config,
            current_dir,
            agents::AgentPermissionMode::RequestApproval,
            budget,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn read_cursor_model_parameters_with_budget(
        &self,
        node: Option<&Path>,
        executable: &Path,
        current_dir: &Path,
        model: &str,
        name: String,
        description: Option<String>,
        is_default: bool,
        budget: agents::ModelDiscoveryBudget,
    ) -> Result<(agents::AgentModelOption, bool), ErrorInput> {
        let config = cursor_acp_launch_config(
            node,
            executable,
            &current_dir.join("unused-sdable-mcp-host.mjs"),
        );
        let server = AcpServer::start_discovery(
            &config,
            config.default_model.as_str(),
            agents::AgentPermissionMode::RequestApproval,
            budget,
            &self.runtime.owners,
        )?;
        let read = server.read_cursor_model_parameters(
            current_dir,
            model,
            model,
            name,
            description,
            is_default,
        );
        let close = server.process.request_normal_close();
        match (read, close) {
            (Ok(read), Ok(())) => Ok(read),
            (Err(primary), Ok(())) => Err(primary),
            (Ok(_), Err(error)) => {
                Err(error
                    .context("Cursor model parameter session could not be released after reading"))
            }
            (Err(primary), Err(close_error)) => {
                let mut primary =
                    sdable_core::error::ErrorScope::named("refresh_agent_models").capture(primary);
                primary.handling_failed(
                    sdable_core::error::ErrorScope::named("agentTransportFailed")
                        .capture(close_error),
                );
                Err(primary.into())
            }
        }
    }
}

impl AcpServer {
    pub(super) fn catalog_cursor_models(
        &self,
        _session_id: &str,
        open_result: &Value,
    ) -> Result<Vec<agents::AgentModelOption>, ErrorInput> {
        let shared = &provider_definition(AcpProviderId::Cursor).shared;
        let initial_model = cursor_initial_model(open_result);
        if let Ok(result) = self.request("cursor/list_available_models", json!({}))
            && let Some(entries) = result.get("models").and_then(Value::as_array)
        {
            let models = entries
                .iter()
                .filter_map(|entry| {
                    let id = entry.get("value").and_then(Value::as_str)?;
                    let name = entry
                        .get("name")
                        .and_then(Value::as_str)
                        .unwrap_or(id)
                        .to_string();
                    Some(model_option_from_config(
                        shared,
                        id,
                        name,
                        None,
                        initial_model == Some(id),
                        &json!({}),
                    ))
                })
                .collect::<Vec<_>>();
            if !models.is_empty() {
                return Ok(models);
            }
        }
        let (_, advertised) = advertised_session_models(open_result, "model", &self.display_name)?;
        Ok(advertised
            .into_iter()
            .map(|(id, name, description)| {
                model_option_from_config(
                    shared,
                    &id,
                    name,
                    description,
                    initial_model == Some(id.as_str()),
                    &json!({}),
                )
            })
            .collect())
    }

    pub(in crate::agent_runtime) fn read_cursor_model_parameters(
        &self,
        cwd: &Path,
        model: &str,
        id: &str,
        name: String,
        description: Option<String>,
        is_default: bool,
    ) -> Result<(agents::AgentModelOption, bool), ErrorInput> {
        self.with_catalog_session(cwd, |session_id, open_result| {
            let model_config =
                acp_config_option(open_result, AcpSessionConfigCategory::Model, "model");
            if cursor_model_configuration_read_only(open_result) {
                // The session only exposes the current model. Report what is readable
                // without submitting a configuration change.
                let configuration = self.session_configuration(session_id)?;
                let option = cursor_current_model_option(self, &configuration, model)?;
                return Ok((option, true));
            }
            let mut current = open_result.clone();
            if model_config
                .and_then(|option| option.get("currentValue"))
                .and_then(Value::as_str)
                != Some(model)
            {
                self.set_session_config_option(
                    session_id,
                    &mut current,
                    AcpSessionConfigCategory::Model,
                    "model",
                    json!(model),
                )?;
            }
            let configuration = self.session_configuration(session_id)?;
            Ok((
                self.model_option_from_session_configuration(
                    id,
                    name,
                    description,
                    is_default,
                    &configuration,
                ),
                false,
            ))
        })
    }
}

pub(super) fn cursor_model_configuration_read_only(configuration: &Value) -> bool {
    acp_config_option(configuration, AcpSessionConfigCategory::Model, "model")
        .and_then(|option| option.get("type"))
        .and_then(Value::as_str)
        != Some("select")
}

fn cursor_current_model_option(
    server: &AcpServer,
    configuration: &Value,
    requested_model: &str,
) -> Result<agents::AgentModelOption, ErrorInput> {
    let current = acp_config_option(configuration, AcpSessionConfigCategory::Model, "model")
        .and_then(|option| option.get("currentValue"))
        .and_then(Value::as_str)
        .ok_or_else(|| {
            ErrorInput::message(format!(
                "{} ACP session did not expose its current model",
                server.display_name
            ))
        })?;
    Ok(server.model_option_from_session_configuration(
        current,
        current.to_string(),
        None,
        current == requested_model,
        configuration,
    ))
}

#[allow(clippy::too_many_arguments)]
pub(super) fn read_draft_model_parameters(
    server: &AcpServer,
    existing_session: Option<&str>,
    cwd: &Path,
    writable_roots: &[PathBuf],
    mcp_launcher: Option<&AcpMcpLauncher>,
    bridge: Option<&AcpMcpBridge>,
    _default_model: &str,
    model: &str,
    name: String,
    description: Option<String>,
    is_default: bool,
) -> Result<DraftModelParameters, ErrorInput> {
    if let Some(existing) = existing_session {
        let configuration = server.session_configuration(existing)?;
        if cursor_model_configuration_read_only(&configuration) {
            return Ok(DraftModelParameters {
                provider_session_id: None,
                option: cursor_current_model_option(server, &configuration, model)?,
                read_only: true,
            });
        }
        server.configure_session(existing, model, None, None)?;
        let configuration = server.session_configuration(existing)?;
        return Ok(DraftModelParameters {
            provider_session_id: None,
            option: server.model_option_from_session_configuration(
                model,
                name,
                description,
                is_default,
                &configuration,
            ),
            read_only: false,
        });
    }
    let opened = server.new_session_unconfigured(
        cwd,
        None,
        writable_roots,
        mcp_launcher,
        bridge,
        &mut |_, _| Ok(()),
    )?;
    let configuration = server.session_configuration(&opened.session_id)?;
    let read_only = cursor_model_configuration_read_only(&configuration);
    let option = if read_only {
        cursor_current_model_option(server, &configuration, model)?
    } else {
        server.configure_session(&opened.session_id, model, None, None)?;
        let configuration = server.session_configuration(&opened.session_id)?;
        server.model_option_from_session_configuration(
            model,
            name,
            description,
            is_default,
            &configuration,
        )
    };
    crate::runtime_log::agent_timing::session_open(
        &server.sdable_session_id,
        "session/new",
        "new",
        opened.started.elapsed().as_millis() as u64,
    );
    Ok(DraftModelParameters {
        provider_session_id: Some(opened.session_id),
        option,
        read_only,
    })
}

fn cursor_initial_model(open_result: &Value) -> Option<&str> {
    open_result
        .pointer("/models/currentModelId")
        .and_then(Value::as_str)
        .or_else(|| {
            acp_config_option(open_result, AcpSessionConfigCategory::Model, "model")
                .and_then(|option| option.get("currentValue"))
                .and_then(Value::as_str)
        })
}

#[cfg(all(test, target_os = "macos"))]
mod closing_tests;

#[cfg(all(test, target_os = "macos"))]
#[path = "../../../../../../quality/cases/rust/desktop/agent_runtime/cursor_close_live_tests.rs"]
mod live_tests;
