use super::ProviderNativeObservation;
use crate::agent_runtime::*;
use sdable_core::error::ErrorInput;
use sdable_core::session::SessionProviderTurn;
use serde::{Deserialize, Serialize};

pub(crate) const KEY: &str = "sdable.com/native-facts";

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct NativeTurn {
    pub id: String,
    pub started_at_ms: Option<u64>,
    pub completed_at_ms: Option<u64>,
    pub duration_ms: Option<u64>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct NativeFacts {
    version: u64,
    pub session_id: String,
    pub turn: NativeTurn,
    pub item_id: Option<String>,
    request_id: Option<String>,
    binding: Option<bool>,
    invocation_id: Option<String>,
    mcp_server: Option<String>,
    mcp_tool: Option<String>,
}

impl NativeFacts {
    pub(crate) fn from_update(update: &Value) -> Result<Option<Self>, ErrorInput> {
        let Some(value) = update.get("_meta").and_then(|meta| meta.get(KEY)) else {
            return Ok(None);
        };
        let diagnose = |input: ErrorInput| {
            let mut error =
                sdable_core::error::ErrorScope::named("agentTransportFailed").capture(input);
            error.context["nativeFacts"] = json!({"phase":"validation",
                "providerSessionId": value.get("sessionId"),
                "providerTurnId": value.pointer("/turn/id"), "itemId": value.get("itemId")});
            ErrorInput::from(error)
        };
        let facts: Self = serde_json::from_value(value.clone())
            .map_err(|error| diagnose(ErrorInput::source(error)))?;
        if facts.version != 1
            || facts.session_id.is_empty()
            || facts.turn.id.is_empty()
            || facts.item_id.as_ref().is_some_and(String::is_empty)
        {
            return Err(diagnose("Invalid native conversation facts".into()));
        }
        Ok(Some(facts))
    }

    pub(crate) fn tool_binding(
        &self,
    ) -> Result<Option<crate::agents::AgentNativeToolBinding>, ErrorInput> {
        match (
            &self.invocation_id,
            &self.mcp_server,
            &self.mcp_tool,
            &self.item_id,
        ) {
            (Some(invocation), Some(server), Some(tool), Some(item))
                if server == "sdable" && !invocation.is_empty() =>
            {
                Ok(Some(crate::agents::AgentNativeToolBinding {
                    provider_session_id: self.session_id.clone(),
                    provider_turn_id: self.turn.id.clone(),
                    provider_item_id: item.clone(),
                    invocation_id: invocation.clone(),
                    tool_name: tool.clone(),
                }))
            }
            (None, None, None, _) => Ok(None),
            _ => Err(self.failure("Native MCP invocation receipt is invalid")),
        }
    }

    fn failure(&self, detail: &str) -> ErrorInput {
        let mut error =
            sdable_core::error::ErrorScope::named("agentTransportFailed").message(detail);
        error.context["nativeFacts"] = json!({"phase":"identity", "providerSessionId": self.session_id,
            "providerTurnId": self.turn.id, "itemId": self.item_id});
        error.into()
    }
}

pub(crate) fn parse(
    update: &Value,
) -> Result<Option<crate::agent_runtime::native_facts::NativeFacts>, ErrorInput> {
    NativeFacts::from_update(update)?
        .map(|facts| facts.normalize())
        .transpose()
}
impl NativeFacts {
    fn normalize(&self) -> Result<crate::agent_runtime::native_facts::NativeFacts, ErrorInput> {
        Ok(crate::agent_runtime::native_facts::NativeFacts {
            session_id: self.session_id.clone(),
            turn: crate::agent_runtime::native_facts::NativeTurn {
                id: self.turn.id.clone(),
                started_at_ms: self.turn.started_at_ms,
                completed_at_ms: self.turn.completed_at_ms,
                duration_ms: self.turn.duration_ms,
            },
            item_id: self.item_id.clone(),
            tool_binding: self.tool_binding()?,
        })
    }
}
pub(crate) fn supported(capabilities: &Value) -> bool {
    capabilities
        .get("_meta")
        .and_then(|meta| meta.get(KEY))
        .is_some_and(|meta| meta.get("version").and_then(Value::as_u64) == Some(1))
}

pub(crate) struct LiveNativeFacts {
    session_id: String,
    request_id: String,
    bound: BTreeSet<String>,
    observed: Vec<SessionProviderTurn>,
    bindings: Vec<crate::agents::AgentNativeToolBinding>,
}
impl LiveNativeFacts {
    pub(crate) fn new(session_id: &str, request_id: &str) -> Self {
        Self {
            session_id: session_id.into(),
            request_id: request_id.into(),
            bound: BTreeSet::new(),
            observed: Vec::new(),
            bindings: Vec::new(),
        }
    }
    pub(crate) fn apply(
        &mut self,
        snapshot: &mut AgentTurnSnapshot,
        notification: &Value,
        capabilities: &mut connection_capabilities::ConnectionCapabilities,
    ) -> Result<bool, ErrorInput> {
        let Some(update) = notification.pointer("/params/update") else {
            return Ok(false);
        };
        let Some(facts) = NativeFacts::from_update(update)? else {
            return Ok(false);
        };
        if facts.request_id.as_deref() != Some(&self.request_id)
            || facts.session_id != self.session_id
        {
            return Ok(false);
        }
        if notification
            .pointer("/params/sessionId")
            .and_then(Value::as_str)
            != Some(&self.session_id)
        {
            return Err(facts.failure("Native facts belong to another Provider Session"));
        }
        let mut admitted = capabilities.clone();
        let Some(normalized) = facts.normalize()?.admit(
            &mut admitted,
            "Provider adapter validated live native observation",
        ) else {
            return Ok(false);
        };
        let category_changed = crate::agent_runtime::native_facts::apply_part_identity(
            snapshot,
            notification,
            &normalized,
            AcpProviderId::Codex,
        )?;
        *capabilities = admitted;
        let turn_changed = crate::agent_runtime::native_facts::merge_turn(
            &mut self.observed,
            normalized.provider_turn(),
        );
        let binding_changed = crate::agent_runtime::native_facts::merge_binding(
            &mut self.bindings,
            normalized.tool_binding,
        );
        let newly_bound = facts.binding == Some(true) && self.bound.insert(facts.turn.id.clone());
        let published_changed = newly_bound
            || (self.bound.contains(&facts.turn.id) && (turn_changed || binding_changed));
        if published_changed {
            snapshot.provider_turns = self
                .observed
                .iter()
                .filter(|turn| self.bound.contains(&turn.provider_turn_id))
                .cloned()
                .collect();
            snapshot.native_tool_bindings = self
                .bindings
                .iter()
                .filter(|binding| self.bound.contains(&binding.provider_turn_id))
                .cloned()
                .collect();
        }
        Ok(category_changed || published_changed)
    }
}

impl ProviderNativeObservation for LiveNativeFacts {
    fn prompt_meta(&self) -> Value {
        json!({(KEY):{"version":1,"requestId":self.request_id}})
    }
    fn apply(
        &mut self,
        snapshot: &mut AgentTurnSnapshot,
        notification: &Value,
        capabilities: &mut connection_capabilities::ConnectionCapabilities,
    ) -> Result<bool, ErrorInput> {
        LiveNativeFacts::apply(self, snapshot, notification, capabilities)
    }
}
#[cfg(test)]
mod tests;
