use crate::agents::{self, AgentTurnOutput, AgentTurnRequest, AgentTurnSnapshot};
use sdable_core::error::ErrorInput;
use sdable_core::{
    ProjectId,
    session::{
        SessionEvent, SessionEventKind, SessionId, SessionMessagePartKind,
        SessionMessagePartStatus, SessionStore,
    },
};
use serde::Serialize;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::{BufRead, BufReader, Write},
    path::{Path, PathBuf},
    process::{Child, ChildStdin, Command, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

mod acp_catalog;
mod acp_contract;
pub(crate) mod capabilities;
mod permission;
pub(crate) use permission::{
    resolve_permission, supported_permission_modes_for, validate_permission_mode_for,
};
pub mod connection_capabilities;
mod delegation;
#[cfg(test)]
#[path = "../../../../quality/cases/rust/desktop/agent_runtime/delegation_live_tests.rs"]
mod delegation_live_tests;
#[cfg(test)]
#[path = "../../../../quality/cases/rust/desktop/commands/evidence_review_submission_live.rs"]
mod evidence_review_submission_live;
#[cfg(test)]
#[path = "../../../../quality/cases/rust/desktop/commands/native_git_live.rs"]
mod native_git_live;
mod provider_capabilities;
pub(crate) use delegation::require_managed_delegation;
#[cfg(test)]
use delegation::validate_managed_delegation_runtime;
pub(crate) use provider_capabilities::supports_durable_correction;
mod model_discovery;
#[cfg(test)]
#[path = "../../../../quality/cases/rust/desktop/agent_runtime/opencode_adaptation_tests.rs"]
mod opencode_adaptation_tests;
#[cfg(test)]
#[path = "../../../../quality/cases/rust/desktop/agent_runtime/opencode_live_tests.rs"]
mod opencode_live_tests;
#[cfg(test)]
mod permission_tests;
mod providers;
mod sdable_frame;

use acp_contract::{
    AcpAuthMethod, AcpModelParameterKind, AcpNegotiatedCapabilities, AcpSessionConfigCategory,
    ProviderModelSelection, SharedProviderExtensions, acp_boolean_value, acp_config_option,
    acp_config_request_params, acp_model_parameter_option, acp_speed_supported, acp_speed_value,
};
use providers::{
    AcpProviderId, ProviderObservationChange, provider_definition, session_title_meta,
};

#[cfg(test)]
#[path = "../../../../quality/cases/rust/desktop/agent_runtime/acp_content_live_tests.rs"]
mod acp_content_live_tests;
mod acp_history;
#[cfg(test)]
#[path = "../../../../quality/cases/rust/desktop/agent_runtime/acp_history/input_match_live.rs"]
mod acp_history_input_match_live_tests;
#[cfg(test)]
#[path = "../../../../quality/cases/rust/desktop/agent_runtime/acp_history/live_tests.rs"]
mod acp_history_live_tests;
mod acp_history_replay;
mod acp_host;
mod agent_input;
#[cfg(test)]
#[path = "../../../../quality/cases/rust/desktop/agent_runtime/claude_image_live_tests.rs"]
mod claude_image_live_tests;
#[cfg(test)]
#[path = "../../../../quality/cases/rust/desktop/agent_runtime/input_images_live_tests.rs"]
mod input_images_live_tests;
#[cfg(test)]
#[path = "../../../../quality/cases/rust/desktop/agent_runtime/interaction_continuation_live_tests.rs"]
mod interaction_continuation_live_tests;
pub(crate) use agent_input::{
    AcpPrompt, AgentInputBinding, AgentInputClaim, AgentInputDisplay, PredefinedHumanInput,
    PreparedAgentInput, prompt_answer_observation,
};
mod acp_mcp_bridge;
#[cfg(feature = "definition-command-test-support")]
#[path = "agent_runtime/revision_probe_bridge.rs"]
pub(crate) mod revision_probe_bridge;

mod input_replay;
mod steering;
pub use steering::SteeringAvailability;
pub(crate) use steering::{STEERING_TURN_ENDED_DIAGNOSTIC, SteeringConnection, SteeringResult};
mod acp_elicitation;
mod acp_permission;
#[cfg(test)]
#[path = "../../../../quality/cases/rust/desktop/agent_runtime/permission_live_tests.rs"]
mod acp_permission_live_tests;
mod acp_process;
use acp_process::AcpProcessOwners;
#[cfg(all(test, target_os = "macos"))]
pub(crate) use acp_process::ownership_tests::close_with_progress;
mod acp_profiles;
mod acp_session_config;
mod acp_transport;
mod acp_turn_session;
mod acp_updates;
mod native_facts;
mod native_history;
mod tool_invocation;
pub use native_history::{
    AgentNativeHistoryPage, AgentNativeHistoryRequest, AgentNativeHistoryScope,
};
mod connection_shutdown;
mod mcp_registry;
pub(crate) use mcp_registry::clear_turn_surface;
#[cfg(any(test, feature = "definition-command-test-support"))]
pub(crate) use mcp_registry::publish as publish_turn_tools;
pub(crate) use mcp_registry::publish_surface_with_delivery as publish_turn_surface_with_delivery;
#[cfg(test)]
pub(crate) fn clear_turn_tools(session_id: &str) {
    mcp_registry::clear(session_id);
}
mod preparation;
mod session_controller;
mod supervisor;
mod warmup;
pub(crate) use preparation::{
    PROBE_TRANSPORT_CLOSE_TIMEOUT, PreparationIntent, PreparedAgentConnection, stale_preparation,
};
pub(crate) use supervisor::ConnectorOccupancy;

pub(crate) use acp_host::ReworkPrompt;
use acp_host::*;
#[cfg(any(test, feature = "definition-command-test-support"))]
pub(crate) use acp_mcp_bridge::bridge_response;
use acp_mcp_bridge::*;
use acp_profiles::*;
use acp_transport::*;
use acp_updates::*;
pub use session_controller::*;
use supervisor::*;

pub use acp_history_replay::ReplayedMessage;

#[derive(Debug, Clone)]
pub enum AgentHistoryReadResult {
    Page(AgentNativeHistoryPage),
    Replay(Vec<ReplayedMessage>),
    ResumeOnly,
    Unsupported,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentHistoryReadMode {
    Paginated,
    FullReplay,
    ResumeOnly,
    Unsupported,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentAdvertisedAuthMethod {
    pub id: String,
    pub name: String,
    pub kind: Option<String>,
    pub requires_terminal: bool,
}

impl From<AcpAuthMethod> for AgentAdvertisedAuthMethod {
    fn from(method: AcpAuthMethod) -> Self {
        Self {
            requires_terminal: method.requires_terminal(),
            id: method.id,
            name: method.name,
            kind: method.kind,
        }
    }
}

impl SessionController {
    pub(crate) fn discover_claude_models_with_budget(
        &self,
        node: &Path,
        connector: &Path,
        executable: &Path,
        current_dir: &Path,
        api_key: Option<&str>,
        budget: agents::ModelDiscoveryBudget,
    ) -> Result<Vec<agents::AgentModelOption>, ErrorInput> {
        let mut config = claude_acp_launch_config(
            node,
            connector,
            executable,
            current_dir,
            &current_dir.join("unused-sdable-mcp-host.mjs"),
            api_key,
        );
        config.args = vec![connector.as_os_str().to_owned()];
        self.discover_acp_models_with_budget(
            &config,
            current_dir,
            agents::AgentPermissionMode::default(),
            budget,
        )
    }

    pub(crate) fn discover_cursor_models_with_budget(
        &self,
        node: Option<&Path>,
        executable: &Path,
        current_dir: &Path,
        budget: agents::ModelDiscoveryBudget,
    ) -> Result<Vec<agents::AgentModelOption>, ErrorInput> {
        let config = direct_acp_launch_config(
            "cursor",
            "Cursor",
            AcpProviderId::Cursor,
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
    ) -> Result<agents::AgentModelOption, ErrorInput> {
        let config = direct_acp_launch_config(
            "cursor",
            "Cursor",
            AcpProviderId::Cursor,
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
        let read =
            server.read_model_parameters(current_dir, model, model, name, description, is_default);
        let close = server.process.request_normal_close();
        match (read, close) {
            (Ok(option), Ok(())) => Ok(option),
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

    pub(crate) fn discover_custom_models_with_budget(
        &self,
        custom: &agents::CustomAgentDefinition,
        executable: &Path,
        node: Option<&Path>,
        budget: agents::ModelDiscoveryBudget,
    ) -> Result<Vec<agents::AgentModelOption>, ErrorInput> {
        let current_dir = executable.parent().unwrap_or(Path::new("."));
        let config = custom_acp_launch_config(
            &custom.id,
            &custom.name,
            executable,
            &custom.args,
            &custom.env,
            node,
            &current_dir.join("unused-sdable-mcp-host.mjs"),
        );
        self.discover_acp_models_with_budget(
            &config,
            current_dir,
            agents::AgentPermissionMode::RequestApproval,
            budget,
        )
    }

    fn discover_acp_models_with_budget(
        &self,
        config: &AcpLaunchConfig,
        current_dir: &Path,
        permission_mode: agents::AgentPermissionMode,
        budget: agents::ModelDiscoveryBudget,
    ) -> Result<Vec<agents::AgentModelOption>, ErrorInput> {
        let server = AcpServer::start_discovery(
            config,
            config.default_model.as_str(),
            permission_mode,
            budget,
            &self.runtime.owners,
        )?;
        server.discover_model_catalog(current_dir)
    }
}

#[cfg(test)]
#[path = "../../../../quality/cases/rust/desktop/agent_runtime/codex_cancellation_live_tests.rs"]
mod codex_cancellation_live_tests;
#[cfg(all(test, unix))]
#[path = "../../../../quality/cases/rust/desktop/agent_runtime/codex_preparation_live_tests.rs"]
mod codex_preparation_live_tests;
#[cfg(test)]
#[path = "../../../../quality/cases/rust/desktop/agent_runtime/context_mcp_tests.rs"]
mod context_mcp_tests;
#[cfg(test)]
mod controller_tests;
#[cfg(all(test, unix))]
#[path = "../../../../quality/cases/rust/desktop/agent_runtime/cursor_parameterized_live_tests.rs"]
mod cursor_parameterized_live_tests;
#[cfg(test)]
mod cursor_tests;
#[cfg(test)]
mod custom_agent_tests;
#[cfg(test)]
mod delegation_controller_tests;
#[cfg(all(test, unix))]
#[path = "../../../../quality/cases/rust/desktop/agent_runtime/host_failure_live_tests.rs"]
mod host_failure_live_tests;
#[cfg(all(test, unix))]
#[path = "../../../../quality/cases/rust/desktop/agent_runtime/incremental_stream_live_tests.rs"]
mod incremental_stream_live_tests;
#[cfg(test)]
#[path = "../../../../quality/cases/rust/desktop/agent_runtime/lifecycle_live_tests.rs"]
mod lifecycle_live_tests;
#[cfg(test)]
#[path = "../../../../quality/cases/rust/desktop/agent_runtime/live_tests.rs"]
mod live_tests;
#[cfg(test)]
#[path = "../../../../quality/cases/rust/desktop/agent_runtime/mcp_bridge_tests.rs"]
mod mcp_bridge_tests;
#[cfg(test)]
#[path = "../../../../quality/cases/rust/desktop/agent_runtime/mcp_recovery_tests.rs"]
mod mcp_recovery_tests;
#[cfg(all(test, target_os = "macos"))]
#[path = "../../../../quality/cases/rust/desktop/agent_runtime/native_preview_live_tests.rs"]
mod native_preview_live_tests;
#[cfg(all(test, unix))]
#[path = "../../../../quality/cases/rust/desktop/agent_runtime/preview_lifecycle_live_tests.rs"]
mod preview_lifecycle_live_tests;
#[cfg(test)]
mod protocol_tests;
#[cfg(all(test, unix))]
mod retry_protocol_tests;
#[cfg(all(test, unix))]
#[path = "../../../../quality/cases/rust/desktop/agent_runtime/spec_impact_live_tests.rs"]
mod spec_impact_live_tests;
#[cfg(all(test, unix))]
#[path = "../../../../quality/cases/rust/desktop/agent_runtime/tool_facts_live_tests.rs"]
mod tool_facts_live_tests;
#[cfg(all(test, unix))]
#[path = "../../../../quality/cases/rust/desktop/agent_runtime/web_preview_live_tests.rs"]
mod web_preview_live_tests;

#[cfg(test)]
mod activity_kind_tests;
#[cfg(test)]
#[path = "../../../../quality/cases/rust/desktop/agent_runtime/context_compaction_tests.rs"]
mod context_compaction_tests;
#[cfg(all(test, unix))]
#[path = "../../../../quality/cases/rust/desktop/agent_runtime/context_preparation_live_tests.rs"]
mod context_preparation_live_tests;
#[cfg(test)]
mod message_phase_tests;
#[cfg(all(test, unix))]
mod reasoning_protocol_recovery_tests;

#[cfg(all(test, unix))]
mod connection_shutdown_tests;

#[cfg(all(test, unix))]
#[path = "../../../../quality/cases/rust/desktop/agent_runtime/workspace_execution_live_tests.rs"]
mod workspace_execution_live_tests;

mod acp_process_tree;

#[cfg(all(test, unix))]
#[path = "../../../../quality/cases/rust/desktop/agent_runtime/lifecycle_admission_live_tests.rs"]
mod lifecycle_admission_live_tests;
