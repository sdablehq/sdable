use super::ProviderNativeObservation;
use crate::agents::AgentTurnSnapshot;
use sdable_core::error::{ErrorInput, ErrorScope};
use serde_json::{Value, json};

pub(super) struct ClaudeNativeObservation {
    session_id: String,
    result: Option<(String, Option<u64>)>,
    ambiguous: bool,
}

impl ClaudeNativeObservation {
    pub(super) fn new(session_id: &str) -> Self {
        Self {
            session_id: session_id.into(),
            result: None,
            ambiguous: false,
        }
    }
}

impl ProviderNativeObservation for ClaudeNativeObservation {
    fn prompt_meta(&self) -> Value {
        json!({})
    }

    fn apply(
        &mut self,
        snapshot: &mut AgentTurnSnapshot,
        notification: &Value,
        capabilities: &mut crate::agent_runtime::connection_capabilities::ConnectionCapabilities,
    ) -> Result<bool, ErrorInput> {
        if notification.get("method").and_then(Value::as_str) != Some("_claude/sdkMessage")
            || notification
                .pointer("/params/sessionId")
                .and_then(Value::as_str)
                != Some(&self.session_id)
        {
            return Ok(false);
        }
        let Some(message) = notification.pointer("/params/message") else {
            return Ok(false);
        };
        if message.get("type").and_then(Value::as_str) != Some("result") {
            return Ok(false);
        }
        if message.get("origin").is_some_and(|origin| {
            !origin.is_null() && origin.get("kind").and_then(Value::as_str) != Some("human")
        }) {
            return Ok(false);
        }
        if message.get("session_id").and_then(Value::as_str) != Some(&self.session_id) {
            return Ok(false);
        }
        let Some(id) = message
            .get("uuid")
            .and_then(Value::as_str)
            .filter(|id| !id.is_empty())
        else {
            return Ok(false);
        };
        let capability =
            crate::agent_runtime::connection_capabilities::ConnectionCapability::NativeDuration;
        if self.ambiguous || !capabilities.can_observe(capability) {
            return Ok(false);
        }
        if let Some((previous_id, _)) = &self.result
            && previous_id != id
        {
            self.ambiguous = true;
            return Ok(snapshot.provider_duration_ms.take().is_some());
        }
        let duration = match message.get("duration_ms") {
            None | Some(Value::Null) => None,
            Some(value) => Some(value.as_u64().ok_or_else(|| {
                ErrorInput::from(
                    ErrorScope::named("agentTransportFailed")
                        .message("Claude result duration_ms is invalid"),
                )
            })?),
        };
        if let Some((_, Some(previous_duration))) = &self.result {
            if duration.is_some_and(|duration| duration != *previous_duration) {
                return Err(ErrorScope::named("agentTransportFailed")
                    .message("Claude result duration changed for the same SDK message")
                    .into());
            }
            return Ok(false);
        }
        self.result = Some((id.into(), duration));
        let Some(duration) = duration else {
            return Ok(false);
        };
        if !capabilities.observe(
            capability,
            "Provider adapter validated live native result duration",
        ) {
            return Ok(false);
        }
        snapshot.provider_duration_ms = Some(duration);
        Ok(true)
    }
}
