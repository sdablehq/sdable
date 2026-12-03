use super::*;
use sdable_core::error::ErrorInput;
use sdable_core::session::SessionMessagePhase;
use serde_json::Value;

const KEY: &str = "/_meta/sdable/messagePhase";

fn normalized(value: &Value) -> Result<Option<SessionMessagePhase>, ErrorInput> {
    match value.pointer(KEY) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Object(metadata)) => {
            if metadata.get("version").and_then(Value::as_u64) != Some(1) {
                return Err("ACP Sdable messagePhase version is unsupported".into());
            }
            match metadata.get("value").and_then(Value::as_str) {
                Some("commentary") => Ok(Some(SessionMessagePhase::Commentary)),
                Some("finalAnswer") => Ok(Some(SessionMessagePhase::FinalAnswer)),
                _ => Err("ACP Sdable messagePhase value is invalid".into()),
            }
        }
        Some(_) => Err("ACP Sdable messagePhase must be a versioned object".into()),
    }
}

pub(super) fn normalize(
    provider: AcpProviderId,
    update: &Value,
) -> Result<Option<(SessionMessagePhase, &'static str)>, ErrorInput> {
    let shared = normalized(update)?;
    let private = provider_definition(provider).local.message_phase(update)?;
    match (shared, private) {
        (Some(left), Some(right)) if left != right => {
            Err("ACP message phase conflicts between Sdable and Provider metadata".into())
        }
        (Some(phase), _) => Ok(Some((
            phase,
            "session/update _meta.sdable.messagePhase v1 observation",
        ))),
        (_, Some(phase)) => Ok(Some((
            phase,
            "session/update Provider adapter validated message phase observation",
        ))),
        (None, None) => Ok(None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn chunk(text: &str, phase: Value) -> Value {
        json!({"method":"session/update","params":{"update":{
            "sessionUpdate":"agent_message_chunk", "messageId":"shared",
            "content":{"type":"text","text":text},
            "_meta":{"sdable":{"messagePhase":phase}}
        }}})
    }

    #[test]
    fn generic_phase_is_consumed_for_every_provider() {
        for provider in [
            AcpProviderId::Codex,
            AcpProviderId::Claude,
            AcpProviderId::Cursor,
            AcpProviderId::OpenCode,
            AcpProviderId::Custom,
        ] {
            let mut snapshot = AgentTurnSnapshot::default();
            use connection_capabilities::{
                CapabilityStatus, ConnectionCapabilities, ConnectionCapability,
            };
            let mut capabilities = ConnectionCapabilities::negotiate(
                &json!({"agentCapabilities":{}}),
                provider_definition(provider),
            );
            assert_eq!(
                capabilities.facts[&ConnectionCapability::MessagePhase].status,
                CapabilityStatus::Unknown
            );
            let before = capabilities.facts.clone();
            apply_acp_session_update_with_capabilities(
                &mut snapshot,
                &chunk("Answer", json!({"version":1,"value":"finalAnswer"})),
                provider,
                &mut capabilities,
            )
            .unwrap();
            assert_eq!(
                capabilities.facts[&ConnectionCapability::MessagePhase].status,
                CapabilityStatus::Supported
            );
            assert!(
                capabilities.facts[&ConnectionCapability::MessagePhase]
                    .source
                    .contains("_meta.sdable.messagePhase v1 observation")
            );
            for (key, fact) in before {
                if key != ConnectionCapability::MessagePhase {
                    assert_eq!(capabilities.facts[&key], fact);
                }
            }
            assert_eq!(
                snapshot.parts[0].message_phase,
                Some(SessionMessagePhase::FinalAnswer)
            );
        }
    }

    #[test]
    fn generic_phase_requires_explicit_version_and_value() {
        for (phase, message) in [
            (
                json!({"version":2,"value":"commentary"}),
                "ACP Sdable messagePhase version is unsupported",
            ),
            (
                json!({"version":1,"value":"other"}),
                "ACP Sdable messagePhase value is invalid",
            ),
            (
                json!({"version":1}),
                "ACP Sdable messagePhase value is invalid",
            ),
            (
                json!("commentary"),
                "ACP Sdable messagePhase must be a versioned object",
            ),
        ] {
            let mut snapshot = AgentTurnSnapshot::default();
            let error = apply_acp_session_update(
                &mut snapshot,
                &chunk("Answer", phase),
                AcpProviderId::Custom,
            )
            .unwrap_err();
            assert_eq!(error.as_error().to_string(), message);
            assert!(snapshot.parts.is_empty());
        }
    }

    #[test]
    fn provider_private_and_generic_phase_must_agree() {
        let mut snapshot = AgentTurnSnapshot::default();
        let update = json!({"method":"session/update","params":{"update":{
            "sessionUpdate":"agent_message_chunk", "messageId":"shared",
            "content":{"type":"text","text":"Answer"},
            "_meta":{
                "codex":{"phase":"commentary"},
                "sdable":{"messagePhase":{"version":1,"value":"finalAnswer"}}
            }
        }}});
        let error =
            apply_acp_session_update(&mut snapshot, &update, AcpProviderId::Codex).unwrap_err();
        assert_eq!(
            error.as_error().to_string(),
            "ACP message phase conflicts between Sdable and Provider metadata"
        );
        assert!(snapshot.parts.is_empty());
    }
}
