use super::*;
use sdable_core::error::{ErrorInput, ErrorScope, ScopedError};

#[cfg(test)]
mod attribution_tests;

#[allow(clippy::too_many_arguments)]
pub(super) fn settle_agent_turn(
    _controller: &agent_runtime::SessionController,
    run_result: Result<agents::AgentTurnOutput, agents::AgentTurnFailure>,
    assistant_event_id: String,
    _session_id: sdable_core::session::SessionId,
    _provider_workspace: String,
    _output_locale: sdable_core::session_context::OutputLocale,
    correction_target: Option<sdable_core::session::SessionCorrectionTarget>,
    user_event_id: String,
    content: String,
    active_turn_guard: &mut agent_runtime::SessionTurnGuard,
) -> Result<sdable_core::session::AgentTurn, ErrorInput> {
    match run_result {
        Ok(turn) => {
            let interrupted = active_turn_guard.cancellation_requested()? || turn.interrupted;
            let correction =
                correction_target.map(|target| agent_runtime::TurnCorrectionSettlement {
                    target,
                    user_event_id,
                    content,
                });
            let output = agent_runtime::TurnOutputSettlement {
                assistant_event_id,
                assistant_message: turn.assistant_message,
                parts: turn.parts,
                provider_turn_id: turn.provider_turn_id,
                provider_turns: turn.provider_turns,
                correction,
            };
            active_turn_guard.settle(if interrupted {
                agent_runtime::SessionTurnSettlement::Interrupted(output)
            } else {
                agent_runtime::SessionTurnSettlement::Completed(output)
            })
        }
        Err(failure) => {
            let outcome_unknown = failure.outcome_unknown;
            let primary_error = failure.into_error();
            let summary = primary_error.as_error().to_string();
            let correction =
                correction_target.map(|target| agent_runtime::TurnCorrectionSettlement {
                    target,
                    user_event_id,
                    content,
                });
            let failure = agent_runtime::TurnFailureSettlement {
                assistant_event_id,
                diagnostic: summary,
                correction,
            };
            let settlement = if outcome_unknown {
                agent_runtime::SessionTurnSettlement::Unknown(failure)
            } else {
                agent_runtime::SessionTurnSettlement::Failed(failure)
            };
            match active_turn_guard.settle(settlement) {
                Ok(_) => Err(primary_error),
                Err(settlement_error) => Err(ErrorInput::combined(
                    "Agent failure and terminal handling both encountered errors",
                    vec![
                        primary_error,
                        settlement_error.context("Agent failure settlement encountered an error"),
                    ],
                )),
            }
        }
    }
}

pub(super) fn settle_with_primary<T>(
    mut primary: Option<ScopedError>,
    settle: impl FnOnce(&mut Option<ScopedError>) -> Result<T, ErrorInput>,
) -> Result<T, ErrorInput> {
    crate::response::unwind::sync(
        "agentTurnSettlement",
        std::panic::AssertUnwindSafe(|| settle(&mut primary)),
    )
    .map_err(ErrorInput::from)
    .and_then(|result| result)
    .map_err(|handling| match primary {
        Some(mut primary) => {
            let handling = ErrorScope::named("errorHandlingFailed").capture(handling);
            if primary.error_id() == handling.error_id() {
                handling.into()
            } else {
                primary.handling_failed(handling);
                primary.into()
            }
        }
        None => handling,
    })
}
