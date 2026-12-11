use super::agent_input::AcpPrompt;
use super::cursor_sdk::{CursorSdkHost, CursorSteerOutcome};
use super::sdk_contract::SdkContractHost;
use super::{
    AcpStreamUpdate, AgentHistoryReadMode, AgentHistoryReadResult, AgentTurnOutput,
    AgentTurnRequest, AgentTurnSnapshot,
};
use crate::agents::AgentTurnFailure;
use sdable_core::error::ErrorInput;
use std::path::Path;
use std::sync::Arc;

/// The Host-owned runtime binding for an OfficialSdk Provider.
pub(super) enum SdkHost {
    Contract(Arc<SdkContractHost>),
    Cursor(Arc<CursorSdkHost>),
}

impl SdkHost {
    pub(super) fn contract(&self) -> Option<Arc<SdkContractHost>> {
        match self {
            Self::Contract(host) => Some(Arc::clone(host)),
            Self::Cursor(_) => None,
        }
    }

    pub(super) fn cursor(&self) -> Option<Arc<CursorSdkHost>> {
        match self {
            Self::Cursor(host) => Some(Arc::clone(host)),
            Self::Contract(_) => None,
        }
    }

    pub(super) fn adapter_id(&self) -> &str {
        match self {
            Self::Contract(host) => host.adapter_id(),
            Self::Cursor(host) => host.adapter_id(),
        }
    }

    pub(super) fn is_initialized(&self) -> bool {
        match self {
            Self::Contract(host) => host.is_initialized(),
            Self::Cursor(host) => host.is_initialized(),
        }
    }

    pub(super) fn supports_steering(&self) -> bool {
        match self {
            Self::Contract(host) => host.supports_steering(),
            Self::Cursor(host) => host.supports_steering(),
        }
    }

    pub(super) fn owned_session_ids(&self) -> Result<Vec<String>, ErrorInput> {
        match self {
            Self::Contract(host) => host.owned_session_ids(),
            Self::Cursor(host) => host.owned_session_ids(),
        }
    }

    pub(super) fn release_session(&self, session_id: &str) -> Result<(), ErrorInput> {
        match self {
            Self::Contract(host) => host.release_session(session_id),
            Self::Cursor(host) => host.release_session(session_id),
        }
    }

    pub(super) fn release_all(&self) {
        match self {
            Self::Contract(host) => host.release_all(),
            Self::Cursor(host) => host.release_all(),
        }
    }

    pub(super) fn read_history(&self) -> Result<AgentHistoryReadResult, ErrorInput> {
        match self {
            Self::Contract(host) => host.read_history(),
            Self::Cursor(host) => host.read_history(),
        }
    }

    pub(super) fn history_read_mode(&self) -> AgentHistoryReadMode {
        match self {
            Self::Contract(host) => host.history_read_mode(),
            Self::Cursor(host) => host.history_read_mode(),
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn run_turn_bound<P, F, G, H>(
        &self,
        session_id: &str,
        request: AgentTurnRequest<'_, P>,
        on_opened: &mut H,
        on_dispatched: &mut G,
        on_delta: &mut F,
    ) -> Result<AgentTurnOutput, AgentTurnFailure>
    where
        P: AcpPrompt,
        F: FnMut(&AgentTurnSnapshot, AcpStreamUpdate),
        G: FnMut() -> Result<(), ErrorInput>,
        H: FnMut(&str, &Path) -> Result<(), ErrorInput>,
    {
        match self {
            Self::Contract(host) => {
                host.run_turn_bound(session_id, request, on_opened, on_dispatched, on_delta)
            }
            Self::Cursor(host) => {
                host.run_turn_bound(session_id, request, on_opened, on_dispatched, on_delta)
            }
        }
    }

    pub(super) fn steer(
        &self,
        session_id: &str,
        text: String,
        claim_id: &str,
    ) -> Result<CursorSteerOutcome, ErrorInput> {
        match self {
            Self::Contract(_) => Err(ErrorInput::message(
                "SDK contract has no verified Steering delivery",
            )),
            Self::Cursor(host) => host.steer(session_id, text, claim_id),
        }
    }
}
