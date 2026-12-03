use super::*;
use sdable_core::session::{SessionId, TurnId};

const KEY: &str = "sdable.com/tool-invocation";

pub(super) fn project(
    controller: &agent_runtime::SessionController,
    session: &SessionId,
    turn: &TurnId,
    mut outcome: agents::ToolOutcome,
) -> Result<agents::ToolOutcome, ErrorInput> {
    if let Some(meta) = outcome
        .meta
        .as_mut()
        .and_then(serde_json::Value::as_object_mut)
    {
        meta.remove(KEY);
    }
    let read_owner = || -> Result<Option<String>, ErrorInput> {
        let invocation = agents::current_tool_invocation()
            .ok_or("Material attribution requires an authenticated invocation")?;
        let store = controller.read_session(session)?;
        let owner = store.tool_source_turn(session, &invocation.invocation_id)?;
        match owner {
            None => Ok(None),
            Some(owner) if owner == *turn => Ok(Some(invocation.invocation_id)),
            Some(_) => Err("Material invocation belongs to another Core Turn".into()),
        }
    };
    let invocation = match read_owner() {
        Ok(invocation) => invocation,
        Err(input) => {
            let mut error = crate::response::transport_error(
                sdable_core::error::ErrorScope::named("agentToolFailed"),
                input,
            );
            match serde_json::to_value(&outcome) {
                Ok(value) => error.context["completedToolOutcome"] = value,
                Err(serialization) => error.handling_failed(
                    sdable_core::error::ErrorScope::named("errorHandlingFailed")
                        .capture(serialization),
                ),
            }
            return Err(error.into());
        }
    };
    if let Some(invocation) = invocation {
        let meta = outcome.meta.get_or_insert_with(|| serde_json::json!({}));
        meta[KEY] = serde_json::json!({"version":1,"invocationId":invocation});
    }
    Ok(outcome)
}

#[cfg(test)]
mod tests;
