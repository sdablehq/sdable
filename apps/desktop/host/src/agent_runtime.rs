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
    io::{BufRead, BufReader},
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
pub(crate) mod notifications;
mod permission;
pub(crate) use permission::{
    resolve_permission, supported_permission_modes_for, validate_permission_mode_for,
};
pub mod connection_capabilities;
mod delegation;
mod dispatch;
mod execution_binding;
use dispatch::Dispatch;
pub(crate) use execution_binding::adapter_uses_official_sdk;
mod cursor_sdk;
mod sdk_contract;
mod sdk_host;
use sdk_host::SdkHost;
mod provider_capabilities;
pub(crate) use delegation::require_managed_delegation;
pub(crate) use provider_capabilities::{adapter_uses_node_runtime, supports_durable_correction};
mod model_discovery;
pub(crate) use model_discovery::model_discovery_error;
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

mod acp_history;
mod acp_history_replay;
mod acp_host;
mod agent_input;
pub(crate) use agent_input::{
    AcpPrompt, AgentInputBinding, AgentInputClaim, AgentInputDisplay, PredefinedHumanInput,
    PreparedAgentInput, prompt_answer_observation,
};
mod acp_mcp_bridge;

mod input_replay;
mod steering;
pub use steering::SteeringAvailability;
pub(crate) use steering::{STEERING_TURN_ENDED_DIAGNOSTIC, SteeringConnection, SteeringResult};
mod acp_elicitation;
mod acp_permission;
mod acp_process;
use acp_process::AcpProcessOwners;
mod acp_profiles;
mod acp_session_config;
mod acp_transport;
mod acp_turn_session;
mod acp_updates;
mod native_facts;
mod native_history;
mod observation;
pub(crate) mod structured;
mod tool_invocation;
pub use native_history::{
    AgentNativeHistoryPage, AgentNativeHistoryRequest, AgentNativeHistoryScope,
};
mod connection_shutdown;
mod mcp_registry;
pub(crate) use mcp_registry::clear_turn_surface;
pub(crate) use mcp_registry::publish_surface_with_delivery as publish_turn_surface_with_delivery;
mod preparation;
mod session_controller;
mod supervisor;
mod warmup;
pub(crate) use preparation::{
    PROBE_TRANSPORT_CLOSE_TIMEOUT, PreparationIntent, PreparedAgentConnection, stale_preparation,
};
pub(crate) use supervisor::ConnectorOccupancy;

mod turn_material;
use acp_host::*;
use acp_mcp_bridge::*;
use acp_profiles::*;
use acp_transport::*;
use acp_updates::*;
pub use session_controller::*;
use supervisor::*;
pub(crate) use turn_material::TurnMaterial as ReworkPrompt;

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

mod acp_process_tree;
