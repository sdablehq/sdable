use sdable_core::error::{ErrorInput, ErrorScope};
use serde::{Deserialize, Serialize};
use std::{error::Error, fmt};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum AgentSessionAccessReason {
    InUse,
}

#[derive(Debug)]
pub(crate) struct AgentSessionAccessBlocked {
    pub(crate) reason: AgentSessionAccessReason,
    cause: ErrorInput,
}

impl fmt::Display for AgentSessionAccessBlocked {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self.cause.as_error(), formatter)
    }
}

impl Error for AgentSessionAccessBlocked {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        Some(self.cause.as_error())
    }
}

pub(crate) fn session_access_blocked(
    cause: ErrorInput,
    reason: AgentSessionAccessReason,
) -> ErrorInput {
    ErrorInput::source(AgentSessionAccessBlocked { reason, cause })
}

pub(crate) fn session_access_reason(error: &ErrorInput) -> Option<AgentSessionAccessReason> {
    if let Some(blocked) = error.find_source::<AgentSessionAccessBlocked>() {
        return Some(blocked.reason);
    }
    let scoped = error.find_source::<sdable_core::error::ScopedError>()?;
    serde_json::from_value(
        scoped
            .context
            .get("agentSessionAccess")?
            .get("reason")?
            .clone(),
    )
    .ok()
}

pub(crate) fn is_expected_session_access_block(error: &ErrorInput) -> bool {
    session_access_reason(error).is_some()
        && ErrorScope::named("agentTurnFailed")
            .capture(error.clone())
            .diagnostic_data()["handlingErrors"]
            .as_array()
            .is_some_and(|errors| errors.is_empty())
}

#[cfg(test)]
mod tests;
