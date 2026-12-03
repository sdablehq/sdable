use super::*;
use sdable_core::session::{InteractionContinuation, QueuedMessageInput, SessionStore, TurnId};

pub(super) fn command(id: &str) -> String {
    agent_runtime::SessionController::interaction_continuation_command(id)
}

pub(super) fn publish(
    previous: &SessionStore,
    id: &str,
    input: Option<QueuedMessageInput>,
    persist: impl FnOnce(SessionStore) -> Result<(), ErrorInput>,
) -> Result<InteractionContinuation, ErrorInput> {
    let item = previous
        .interaction(id)
        .ok_or("Interaction is unavailable")?;
    let source = item
        .source_session_id
        .as_ref()
        .ok_or("Interaction source Session is unknown")?;
    previous
        .session(source)
        .ok_or("Interaction source Session is unavailable")?;
    let mut next = previous.clone();
    let continuation = if let Some(input) = input {
        let command = command(id);
        let turn = TurnId::from(command.clone());
        let continuation = InteractionContinuation {
            command_id: command,
            turn_id: Some(turn.clone()),
            error: None,
        };
        next.record_interaction_continuation(id, continuation.clone())?;
        next.enqueue_message(source, turn, input)?;
        continuation
    } else {
        let mut prior = item.continuation.ok_or("Continuation is unavailable")?;
        let target = prior
            .turn_id
            .as_ref()
            .ok_or("Queued continuation is unavailable")?;
        next.retry_queued_message(source, target)?;
        next.record_interaction_dispatch_error(source, target, None);
        prior.error = None;
        prior
    };
    persist(next)?;
    Ok(continuation)
}

#[cfg(test)]
mod tests;
