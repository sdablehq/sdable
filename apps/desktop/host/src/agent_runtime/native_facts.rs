use super::*;
use sdable_core::error::ErrorInput;
use sdable_core::session::SessionProviderTurn;

#[derive(Debug, Clone)]
pub(super) struct NativeTurn {
    pub id: String,
    pub started_at_ms: Option<u64>,
    pub completed_at_ms: Option<u64>,
    pub duration_ms: Option<u64>,
}

#[derive(Debug, Clone)]
pub(super) struct NativeFacts {
    pub session_id: String,
    pub turn: NativeTurn,
    pub item_id: Option<String>,
    pub tool_binding: Option<crate::agents::AgentNativeToolBinding>,
}

impl NativeFacts {
    pub(super) fn from_update(
        update: &Value,
        provider: AcpProviderId,
    ) -> Result<Option<Self>, ErrorInput> {
        provider_definition(provider).local.native_facts(update)
    }

    pub(super) fn observe(
        notification: &Value,
        provider: AcpProviderId,
        capabilities: &mut connection_capabilities::ConnectionCapabilities,
    ) -> Result<Option<Self>, ErrorInput> {
        let Some(update) = notification.pointer("/params/update") else {
            return Ok(None);
        };
        let Some(facts) = Self::from_update(update, provider)? else {
            return Ok(None);
        };
        if notification
            .pointer("/params/sessionId")
            .and_then(Value::as_str)
            != Some(&facts.session_id)
        {
            return Err(facts.failure("Native facts belong to another Provider Session"));
        }
        Ok(facts.admit(
            capabilities,
            "Provider adapter validated native history observation",
        ))
    }

    pub(super) fn admit(
        mut self,
        capabilities: &mut connection_capabilities::ConnectionCapabilities,
        source: &str,
    ) -> Option<Self> {
        use connection_capabilities::ConnectionCapability as C;
        if !capabilities.observe(C::NativeTurnFacts, source) {
            return None;
        }
        if (self.turn.started_at_ms.is_some()
            || self.turn.completed_at_ms.is_some()
            || self.turn.duration_ms.is_some())
            && !capabilities.observe(C::NativeDuration, source)
        {
            self.turn.started_at_ms = None;
            self.turn.completed_at_ms = None;
            self.turn.duration_ms = None;
        }
        if self.tool_binding.is_some() && !capabilities.observe(C::McpIdentity, source) {
            self.tool_binding = None;
        }
        Some(self)
    }
    pub(super) fn failure(&self, detail: &str) -> ErrorInput {
        let mut error =
            sdable_core::error::ErrorScope::named("agentTransportFailed").message(detail);
        error.context["nativeFacts"] = json!({"phase":"identity", "providerSessionId": self.session_id,
            "providerTurnId": self.turn.id, "itemId": self.item_id});
        error.into()
    }
    pub(super) fn provider_turn(&self) -> SessionProviderTurn {
        SessionProviderTurn {
            provider_turn_id: self.turn.id.clone(),
            started_at_ms: self.turn.started_at_ms,
            completed_at_ms: self.turn.completed_at_ms,
            duration_ms: self.turn.duration_ms,
        }
    }
    pub(super) fn event_id(&self, kind: &str) -> String {
        format!(
            "provider-native:{}",
            json!([self.session_id, self.turn.id, self.item_id, kind])
        )
    }
}

pub(super) fn merge_turn(
    turns: &mut Vec<SessionProviderTurn>,
    incoming: SessionProviderTurn,
) -> bool {
    if let Some(turn) = turns
        .iter_mut()
        .find(|turn| turn.provider_turn_id == incoming.provider_turn_id)
    {
        let before = turn.clone();
        if incoming.started_at_ms.is_some() {
            turn.started_at_ms = incoming.started_at_ms;
        }
        if incoming.completed_at_ms.is_some() {
            turn.completed_at_ms = incoming.completed_at_ms;
        }
        if incoming.duration_ms.is_some() {
            turn.duration_ms = incoming.duration_ms;
        }
        *turn != before
    } else {
        turns.push(incoming);
        true
    }
}

pub(super) fn merge_binding(
    bindings: &mut Vec<crate::agents::AgentNativeToolBinding>,
    incoming: Option<crate::agents::AgentNativeToolBinding>,
) -> bool {
    let Some(binding) = incoming else {
        return false;
    };
    if bindings.contains(&binding) {
        return false;
    }
    bindings.push(binding);
    true
}

#[cfg(test)]
pub(super) fn apply(
    snapshot: &mut AgentTurnSnapshot,
    notification: &Value,
    provider: AcpProviderId,
) -> Result<bool, ErrorInput> {
    let Some(update) = notification.pointer("/params/update") else {
        return Ok(false);
    };
    let Some(facts) = NativeFacts::from_update(update, provider)? else {
        return Ok(false);
    };
    apply_facts(snapshot, notification, facts, provider)
}

#[cfg(test)]
pub(super) fn observed_update(
    snapshot: &mut AgentTurnSnapshot,
    notification: &Value,
    provider: AcpProviderId,
) -> Result<AcpStreamUpdate, ErrorInput> {
    let mut update = acp_updates::apply_acp_session_update_with_capabilities(
        snapshot,
        notification,
        provider,
        &mut connection_capabilities::ConnectionCapabilities::default(),
    )?;
    update.native_changed |= apply(snapshot, notification, provider)?;
    Ok(update)
}

pub(super) fn apply_facts(
    snapshot: &mut AgentTurnSnapshot,
    notification: &Value,
    facts: NativeFacts,
    provider: AcpProviderId,
) -> Result<bool, ErrorInput> {
    let category_changed = apply_part_identity(snapshot, notification, &facts, provider)?;
    let turn_changed = merge_turn(&mut snapshot.provider_turns, facts.provider_turn());
    let binding_changed = merge_binding(&mut snapshot.native_tool_bindings, facts.tool_binding);
    Ok(category_changed || turn_changed || binding_changed)
}

pub(super) fn apply_part_identity(
    snapshot: &mut AgentTurnSnapshot,
    notification: &Value,
    facts: &NativeFacts,
    provider: AcpProviderId,
) -> Result<bool, ErrorInput> {
    let update = notification
        .pointer("/params/update")
        .ok_or("Native facts omitted ACP update")?;
    if notification
        .pointer("/params/sessionId")
        .and_then(Value::as_str)
        != Some(&facts.session_id)
    {
        return Err(facts.failure("Native facts belong to another Provider Session"));
    }
    let id = match update.get("sessionUpdate").and_then(Value::as_str) {
        Some("agent_message_chunk") => update.get("messageId").and_then(Value::as_str).map(|id| {
            acp_updates::last_message_part_id(snapshot, id)
                .unwrap_or_else(|| format!("acp-message:{id}"))
        }),
        Some("agent_thought_chunk") => Some(acp_updates::reasoning_channel::part_id(
            snapshot,
            update
                .get("messageId")
                .and_then(Value::as_str)
                .filter(|id| !id.is_empty())
                .unwrap_or("default"),
            acp_updates::reasoning_channel::normalize(provider, update)?,
        )?),
        Some("tool_call" | "tool_call_update") => update
            .get("toolCallId")
            .and_then(Value::as_str)
            .map(str::to_owned),
        _ => None,
    };
    if let Some(part) = id.and_then(|id| snapshot.parts.iter_mut().find(|part| part.id == id)) {
        if part
            .provider_turn_id
            .as_ref()
            .is_some_and(|id| id != &facts.turn.id)
            || part
                .provider_item_id
                .as_ref()
                .zip(facts.item_id.as_ref())
                .is_some_and(|(old, new)| old != new)
        {
            return Err(facts.failure("Native identity changed for the same Part"));
        }
        let had_identity = part.provider_turn_id.is_some() && part.provider_item_id.is_some();
        part.provider_turn_id
            .get_or_insert_with(|| facts.turn.id.clone());
        if part.provider_item_id.is_none() {
            part.provider_item_id.clone_from(&facts.item_id);
        }
        return Ok(!had_identity
            && part.activity_kind.is_some()
            && part.provider_item_id.is_some());
    }
    Ok(false)
}
