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
