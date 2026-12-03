use super::*;
use crate::agents::AgentToolInvocationBinding;

pub(super) const KEY: &str = "sdable.com/tool-invocation";

fn failure(input: impl Into<ErrorInput>) -> ErrorInput {
    let mut error =
        sdable_core::error::ErrorScope::named("agentTransportFailed").capture(input.into());
    error.context["toolInvocation"] = json!({"phase":"attribution"});
    error.into()
}

pub(super) fn from_update(
    update: &Value,
    provider: AcpProviderId,
) -> Result<Option<AgentToolInvocationBinding>, ErrorInput> {
    if !matches!(
        update["sessionUpdate"].as_str(),
        Some("tool_call" | "tool_call_update")
    ) {
        return Ok(None);
    }
    let provider_result = (provider == AcpProviderId::Codex)
        .then(|| update.pointer("/rawOutput/result/_meta")?.get(KEY))
        .flatten();
    let Some(value) = update
        .get("_meta")
        .and_then(|meta| meta.get(KEY))
        .or(provider_result)
    else {
        return Ok(None);
    };
    if value.get("version").and_then(Value::as_u64) != Some(1) {
        return Err(failure("Invalid MCP tool attribution version"));
    }
    let identity = agents::ToolInvocation::from_bridge("", value)
        .map_err(failure)?
        .ok_or_else(|| failure("MCP tool attribution omitted invocationId"))?;
    let part_id = update
        .get("toolCallId")
        .and_then(Value::as_str)
        .filter(|id| !id.is_empty())
        .ok_or_else(|| failure("MCP tool attribution omitted toolCallId"))?;
    Ok(Some(AgentToolInvocationBinding {
        invocation_id: identity.invocation_id,
        part_id: part_id.into(),
    }))
}

pub(super) fn validate(
    snapshot: &AgentTurnSnapshot,
    part_id: &str,
    binding: Option<&AgentToolInvocationBinding>,
) -> Result<(), ErrorInput> {
    if snapshot
        .parts
        .iter()
        .any(|part| part.id == part_id && part.kind != SessionMessagePartKind::ToolCall)
    {
        return Err(failure("ACP toolCallId belongs to a non-tool Part"));
    }
    if let Some(binding) = binding {
        if snapshot
            .tool_invocation_bindings
            .iter()
            .any(|old| old.invocation_id == binding.invocation_id && old.part_id != binding.part_id)
        {
            return Err(failure("MCP invocation already belongs to another Part"));
        }
    }
    Ok(())
}

pub(super) fn binding_failure(
    session: &SessionId,
    binding: &AgentToolInvocationBinding,
    input: impl Into<ErrorInput>,
) -> ErrorInput {
    let mut error =
        sdable_core::error::ErrorScope::named("agentTransportFailed").capture(failure(input));
    error.context["toolInvocation"]["sessionId"] = json!(session);
    error.context["toolInvocation"]["invocationId"] = json!(binding.invocation_id);
    error.context["toolInvocation"]["partId"] = json!(binding.part_id);
    error.into()
}

pub(super) fn persistent_owner(
    store: &SessionStore,
    session: &SessionId,
    binding: &AgentToolInvocationBinding,
    expected_turn: Option<&sdable_core::session::TurnId>,
) -> Result<sdable_core::session::AgentTurn, ErrorInput> {
    let resolve = || -> Result<sdable_core::session::AgentTurn, ErrorInput> {
        let turn_id = store
            .tool_source_turn(session, &binding.invocation_id)
            .map_err(ErrorInput::source)?
            .ok_or("MCP invocation has no persistent fact in this Session")?;
        let turn = store
            .turn(&turn_id)
            .filter(|turn| &turn.session_id == session)
            .ok_or("MCP source Turn is unavailable in this Session")?;
        if expected_turn.is_some_and(|expected| expected != &turn.id) {
            return Err("MCP invocation belongs to another Core Turn".into());
        }
        Ok(turn)
    };
    resolve().map_err(|error| binding_failure(session, binding, error))
}

pub(super) fn history_owner(
    store: &SessionStore,
    session: &SessionId,
    replay: &ReplayedMessage,
) -> Result<Option<sdable_core::session::AgentTurn>, ErrorInput> {
    let mut owner = None;
    for binding in &replay.tool_invocation_bindings {
        if replay.event.kind != SessionEventKind::AssistantMessage {
            return Err(binding_failure(
                session,
                binding,
                "MCP attribution belongs to a non-assistant message",
            ));
        }
        let turn = persistent_owner(
            store,
            session,
            binding,
            owner
                .as_ref()
                .map(|prior: &sdable_core::session::AgentTurn| &prior.id),
        )?;
        owner = Some(turn);
    }
    Ok(owner)
}

#[cfg(test)]
mod tests;
