use sdable_core::error::ErrorInput;
use std::{error::Error, fmt};

#[derive(Debug)]
pub(crate) struct AgentAuthenticationRequired {
    cause: ErrorInput,
}

impl fmt::Display for AgentAuthenticationRequired {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self.cause.as_error(), formatter)
    }
}

impl Error for AgentAuthenticationRequired {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        Some(self.cause.as_error())
    }
}

pub(crate) fn authentication_required(cause: ErrorInput) -> ErrorInput {
    ErrorInput::source(AgentAuthenticationRequired { cause })
}

pub(crate) fn authentication_requirement(
    error: &ErrorInput,
) -> Option<&AgentAuthenticationRequired> {
    error.find_source::<AgentAuthenticationRequired>()
}

pub(crate) fn is_expected_authentication(error: &ErrorInput) -> bool {
    let scoped =
        sdable_core::error::ErrorScope::named("refresh_agent_models").capture(error.clone());
    authentication_requirement(error).is_some()
        && scoped.diagnostic_data()["handlingErrors"]
            .as_array()
            .is_some_and(|errors| errors.is_empty())
}
