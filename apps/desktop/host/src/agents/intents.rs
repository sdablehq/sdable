use super::{
    AgentMetadataCache, AgentModelSelection, AgentRuntimeFingerprint, ModelDiscoveryState,
};
use sdable_core::error::ErrorInput;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub use sdable_core::session::{AgentIntent, AgentPermissionMode};
mod subagents;
pub use subagents::SubagentModelPreference;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IntentSelection {
    pub agent: String,
    pub model: String,
    pub reasoning_effort: Option<String>,
    pub service_tier: Option<String>,
    pub managed_execution_permission: Option<AgentPermissionMode>,
    pub runtime_fingerprint: AgentRuntimeFingerprint,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IntentSettings {
    pub selection: Option<IntentSelection>,
    pub prompt: Option<String>,
    pub prefer_subagents: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reuse_worker: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub observation: Option<ObservationPolicy>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ObservationPolicy {
    pub independent: bool,
    pub assist: bool,
}

impl Default for ObservationPolicy {
    fn default() -> Self {
        Self {
            independent: false,
            assist: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentIntentConfiguration {
    pub content_revision: u64,
    pub default_selections: Vec<IntentSelection>,
    pub intents: BTreeMap<AgentIntent, IntentSettings>,
    pub subagent_model_preference: SubagentModelPreference,
}

impl Default for AgentIntentConfiguration {
    fn default() -> Self {
        Self {
            content_revision: 0,
            default_selections: Vec::new(),
            intents: BTreeMap::new(),
            subagent_model_preference: SubagentModelPreference::default(),
        }
    }
}

impl AgentIntentConfiguration {
    pub fn storage_identity() -> sdable_core::configuration_storage::ConfigurationIdentity {
        sdable_core::configuration_storage::ConfigurationIdentity::application("app.agent-intents")
    }
    pub fn validate_storage(&self) -> Result<(), String> {
        if self.content_revision == 0
            && self.default_selections.is_empty()
            && self.intents.is_empty()
        {
            return Ok(());
        }
        self.validate()
    }
    pub fn validate(&self) -> Result<(), String> {
        if self.default_selections.is_empty() {
            return Err("at least one complete default selection is required".into());
        }
        if self
            .intents
            .get(&AgentIntent::Review)
            .is_some_and(|value| value.prefer_subagents)
        {
            return Err("review delegation is owned by Core and cannot be enabled".into());
        }
        for selection in &self.default_selections {
            validate_selection_fields(selection)?;
            if selection.managed_execution_permission.is_none() {
                return Err(
                    "every default Agent selection must declare its managed execution permission"
                        .into(),
                );
            }
        }
        for (intent, settings) in &self.intents {
            if *intent != AgentIntent::Observe && settings.observation.is_some() {
                return Err("Only Observe can configure observation".into());
            }
            if *intent == AgentIntent::Observe && settings.prefer_subagents {
                return Err("Observe cannot delegate work".into());
            }
            if *intent != AgentIntent::Execute && settings.reuse_worker == Some(true) {
                return Err("only the Execute settings may reuse the original worker".into());
            }
            let Some(selection) = settings.selection.as_ref() else {
                continue;
            };
            validate_selection_fields(selection)?;
            match (
                *intent == AgentIntent::Execute,
                selection.managed_execution_permission,
            ) {
                (true, None) => {
                    return Err(
                        "the Execute Agent selection must declare its managed execution permission"
                            .into(),
                    );
                }
                (false, Some(_)) => {
                    return Err(
                        "Non-execution selections must not carry a managed execution permission"
                            .into(),
                    );
                }
                _ => {}
            }
        }
        Ok(())
    }

    pub fn prompt(&self, intent: AgentIntent) -> &str {
        self.intents
            .get(&intent)
            .and_then(|settings| settings.prompt.as_deref())
            .unwrap_or("")
    }

    pub fn execute_reuses_worker(&self) -> bool {
        self.intents
            .get(&AgentIntent::Execute)
            .and_then(|settings| settings.reuse_worker)
            .unwrap_or(true)
    }

    pub fn turn_snapshot(
        &self,
        session: &sdable_core::session::AgentSession,
    ) -> Result<sdable_core::session::IntentPromptSnapshot, String> {
        let trigger = session
            .trigger
            .ok_or("Historical Session has no intent; open a new Session")?;
        self.validate()?;
        let role = crate::agent_runtime::capabilities::for_session(session);
        Ok(sdable_core::session::IntentPromptSnapshot {
            intent: trigger.intent(),
            configuration_revision: self.content_revision,
            prompt: role.stamp_prompt(&self.turn_prompt(session, &role)),
            subagent_model_preference: Some(self.subagent_model_preference),
        })
    }

    fn turn_prompt(
        &self,
        session: &sdable_core::session::AgentSession,
        role: &crate::agent_runtime::capabilities::SessionRoleContract,
    ) -> String {
        let intent = session
            .trigger
            .expect("validated activity identity")
            .intent();
        let guidance = self.prompt(intent);
        if intent == AgentIntent::Review {
            return sdable_core::evidence::review::turn_prompt(guidance);
        }
        let mut prompt = guidance.to_owned();
        if self
            .intents
            .get(&intent)
            .is_some_and(|settings| settings.prefer_subagents)
            && role.allows(crate::agent_runtime::capabilities::RoleGrant::ManageSubagents)
            && role.managed_delegation
        {
            if !prompt.is_empty() {
                prompt.push_str("\n\n");
            }
            prompt.push_str(subagents::COLLABORATION_GUIDANCE);
        }
        prompt
    }

    pub fn validate_managed_execution_permissions(
        &self,
        registered_modes: impl Fn(&str) -> Option<Vec<AgentPermissionMode>>,
    ) -> Result<(), ErrorInput> {
        for selection in self.executable_selections() {
            let permission = selection.managed_execution_permission.ok_or_else(|| {
                ErrorInput::message(format!(
                    "Executable Agent selection {} has no managed execution permission",
                    selection.agent
                ))
            })?;
            // An unchanged reference to a removed Agent has no current permission contract.
            // A registered Agent advertising no modes must still reject the selection.
            let Some(modes) = registered_modes(&selection.agent) else {
                continue;
            };
            if !modes.contains(&permission) {
                return Err(ErrorInput::message(format!(
                    "Managed execution permission {permission:?} for Agent {} is not supported; supported: {modes:?}. Choose a supported permission in Settings and retry.",
                    selection.agent
                )));
            }
        }
        Ok(())
    }

    fn executable_selections(&self) -> impl Iterator<Item = &IntentSelection> {
        self.default_selections.iter().chain(
            self.intents
                .get(&AgentIntent::Execute)
                .and_then(|settings| settings.selection.as_ref())
                .into_iter(),
        )
    }

    pub fn resolve(
        &self,
        intent: AgentIntent,
        metadata: &AgentMetadataCache,
        connection: Option<&super::AgentConfiguration>,
        eligible: impl Fn(&IntentSelection, AgentIntent) -> Result<(), ErrorInput>,
    ) -> IntentResolution {
        let fail = |reason: String| IntentResolution {
            intent,
            revision: self.content_revision,
            selection: None,
            display_target: None,
            failures: vec![reason],
            rejections: Vec::new(),
        };
        if let Err(reason) = self.validate() {
            return fail(reason);
        }
        let explicit = self
            .intents
            .get(&intent)
            .and_then(|value| value.selection.as_ref());
        let candidates = explicit
            .map(std::slice::from_ref)
            .unwrap_or(&self.default_selections);
        let mut failures = Vec::new();
        let mut rejections = Vec::new();
        for candidate in candidates {
            match validate_candidate(candidate, metadata, connection)
                .and_then(|_| eligible(candidate, intent))
            {
                Ok(()) => {
                    return IntentResolution {
                        intent,
                        revision: self.content_revision,
                        selection: Some(candidate.clone()),
                        display_target: Some(candidate.clone()),
                        failures,
                        rejections,
                    };
                }
                Err(error) => {
                    failures.push(format!("{}: {}", candidate.agent, error.as_error()));
                    rejections.push(RejectedCandidate {
                        agent: candidate.agent.clone(),
                        model: candidate.model.clone(),
                        reason: rejection_reason(candidate, metadata, connection),
                    });
                }
            }
        }
        IntentResolution {
            intent,
            revision: self.content_revision,
            selection: None,
            display_target: candidates.first().cloned(),
            failures,
            rejections,
        }
    }
}

fn validate_selection_fields(selection: &IntentSelection) -> Result<(), String> {
    if selection.agent.trim().is_empty()
        || selection.model.trim().is_empty()
        || selection.runtime_fingerprint.agent != selection.agent
        || selection.runtime_fingerprint.runtime.trim().is_empty()
        || selection
            .reasoning_effort
            .as_ref()
            .is_some_and(|value| value.trim().is_empty())
        || selection
            .service_tier
            .as_ref()
            .is_some_and(|value| value.trim().is_empty())
    {
        return Err("Agent intent selection is incomplete".into());
    }
    Ok(())
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IntentResolution {
    pub intent: AgentIntent,
    pub revision: u64,
    pub selection: Option<IntentSelection>,
    pub display_target: Option<IntentSelection>,
    pub failures: Vec<String>,
    pub rejections: Vec<RejectedCandidate>,
}

#[derive(Debug, Clone, Serialize)]
pub struct RejectedCandidate {
    pub agent: String,
    pub model: String,
    pub reason: RejectionReason,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum RejectionReason {
    Authentication,
    AuthenticationCheck,
    Connection,
    Runtime,
    Catalog,
    Model,
    Capability,
}

pub(crate) fn connection_issue(
    agent: &str,
    metadata: &AgentMetadataCache,
    connection: Option<&super::AgentConfiguration>,
) -> Option<RejectionReason> {
    use super::AgentAuthenticationPreparationState as Auth;
    if connection
        .is_some_and(|config| !config.enabled(agent) || config.definition_for(agent).is_none())
    {
        return Some(RejectionReason::Runtime);
    }
    if let Some(selected) = connection.and_then(|config| config.authentication_selection(agent))
        && let Ok(statuses) = metadata.authentication_inventory(agent)
        && let Some(status) = statuses
            .iter()
            .find(|status| status.authentication_id == selected)
    {
        match status.state {
            Auth::Error => return Some(RejectionReason::AuthenticationCheck),
            Auth::Missing => return Some(RejectionReason::Authentication),
            Auth::Ready | Auth::Unchecked => {}
        }
    }
    metadata
        .model_discovery
        .get(agent)
        .is_some_and(|d| d.state == ModelDiscoveryState::AuthenticationRequired)
        .then_some(RejectionReason::Authentication)
        .or_else(|| {
            metadata
                .connection_warnings
                .contains_key(agent)
                .then_some(RejectionReason::Connection)
        })
}

pub fn validate_candidate(
    selection: &IntentSelection,
    metadata: &AgentMetadataCache,
    connection: Option<&super::AgentConfiguration>,
) -> Result<AgentModelSelection, ErrorInput> {
    if connection.is_some_and(|config| !config.enabled(&selection.agent)) {
        return Err(super::tool_rejection(format!(
            "{} is disabled. Enable it in Agent Connections.",
            selection.agent
        )));
    }
    if let Some(reason) = connection_issue(&selection.agent, metadata, connection) {
        let message = match reason {
            RejectionReason::Runtime => {
                "is no longer registered; review the Agent selection in Settings"
            }
            RejectionReason::AuthenticationCheck => "authentication check failed",
            RejectionReason::Connection => "connection failed",
            _ => "requires authentication",
        };
        return Err(super::tool_rejection(format!(
            "{} {message}",
            selection.agent
        )));
    }
    validate_selection(selection, metadata)
}

fn rejection_reason(
    selection: &IntentSelection,
    metadata: &AgentMetadataCache,
    connection: Option<&super::AgentConfiguration>,
) -> RejectionReason {
    let agent = &selection.agent;
    if let Some(reason) = connection_issue(agent, metadata, connection) {
        return reason;
    }
    let Ok(entry) = metadata.configured_entry(agent) else {
        return RejectionReason::Connection;
    };
    if entry.runtime_fingerprint != selection.runtime_fingerprint {
        return RejectionReason::Runtime;
    }
    if metadata.usable_entry(agent).is_err() {
        return RejectionReason::Catalog;
    }
    if validate_selection(selection, metadata).is_err() {
        return RejectionReason::Model;
    }
    RejectionReason::Capability
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", tag = "state")]
pub enum IntentSelectionStatus {
    Unknown,
    Checking,
    Qualified,
    Unavailable { reason: String },
}

pub fn selection_status_for_connection(
    selection: &IntentSelection,
    metadata: &AgentMetadataCache,
    connection: Option<&super::AgentConfiguration>,
) -> IntentSelectionStatus {
    if connection_issue(&selection.agent, metadata, connection).is_some()
        && let Err(error) = validate_candidate(selection, metadata, connection)
    {
        return IntentSelectionStatus::Unavailable {
            reason: error.as_error().to_string(),
        };
    }
    selection_status(selection, metadata)
}

pub fn selection_status(
    selection: &IntentSelection,
    metadata: &AgentMetadataCache,
) -> IntentSelectionStatus {
    if !metadata.entries.contains_key(&selection.agent) {
        return IntentSelectionStatus::Unknown;
    }
    match metadata
        .model_discovery
        .get(&selection.agent)
        .map(|value| &value.state)
    {
        Some(ModelDiscoveryState::Loading) => return IntentSelectionStatus::Checking,
        None | Some(ModelDiscoveryState::Pending) => return IntentSelectionStatus::Unknown,
        _ => {}
    }
    match validate_selection(selection, metadata) {
        Ok(_) => IntentSelectionStatus::Qualified,
        Err(reason) => IntentSelectionStatus::Unavailable {
            reason: reason.as_error().to_string(),
        },
    }
}

pub fn validate_selection(
    selection: &IntentSelection,
    metadata: &AgentMetadataCache,
) -> Result<AgentModelSelection, ErrorInput> {
    let entry = metadata.usable_entry(&selection.agent)?;
    if selection.runtime_fingerprint != entry.runtime_fingerprint {
        return Err(super::tool_rejection(
            "Agent runtime changed; reselect this configuration",
        ));
    }
    let on_demand = super::uses_on_demand_model_discovery(&selection.agent);
    if on_demand && entry.models.is_empty() {
        return Ok(selection_values(selection));
    }
    let model = entry
        .models
        .iter()
        .find(|model| model.id == selection.model)
        .ok_or_else(|| {
            super::tool_rejection(format!(
                "model {} is not in the current catalog",
                selection.model
            ))
        })?;
    match selection.reasoning_effort.as_ref() {
        Some(value)
            if (!on_demand || !model.supported_reasoning_efforts.is_empty())
                && !model.supported_reasoning_efforts.contains(value) =>
        {
            return Err(super::tool_rejection(format!(
                "model {} does not support reasoning effort {value}",
                model.id
            )));
        }
        None if !on_demand && !model.supported_reasoning_efforts.is_empty() => {
            return Err(super::tool_rejection(format!(
                "model {} requires an explicit reasoning effort",
                model.id
            )));
        }
        _ => {}
    }
    if let Some(value) = selection.service_tier.as_ref()
        && (!on_demand || !model.supported_service_tiers.is_empty())
        && !model.supported_service_tiers.contains(value)
    {
        return Err(super::tool_rejection(format!(
            "model {} does not support service tier {value}",
            model.id
        )));
    }
    Ok(selection_values(selection))
}

fn selection_values(selection: &IntentSelection) -> AgentModelSelection {
    AgentModelSelection {
        model: selection.model.clone(),
        reasoning_effort: selection.reasoning_effort.clone(),
        service_tier: selection.service_tier.clone(),
    }
}

#[cfg(test)]
mod tests;
