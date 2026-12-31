use super::*;

pub(super) type SteeringClaim = (
    sdable_core::session::QueuedMessage,
    TurnId,
    crate::agent_runtime::SteeringConnection,
);

pub(super) fn enqueue(
    state: &RegistryState,
    id: &SessionId,
    turn: TurnId,
    input: QueuedMessageInput,
    structured: Option<sdable_core::session::StructuredInput>,
) -> Result<Result<Option<SteeringClaim>, ErrorInput>, ErrorInput> {
    let candidate = state.sessions.steering_candidate(id);
    super::bound_workspace::require_available_for_input(state, id, &turn)?;
    mutate_admitted(state, id, |store| {
        let input = prepare_input(state, store, id, &turn, input)?;
        let replay = store.queued_message(id, &turn).is_some();
        store.enqueue_with_blocks(id, turn.clone(), input, structured)?;
        if replay || !crate::agent_runtime::SessionController::steering_turn_active(store, id) {
            return Ok(Ok(None));
        }
        let claim = (|| {
            let Some((expected_turn, connection)) = candidate? else {
                return Ok(None);
            };
            if !store
                .active_turn_for_session(id)
                .is_some_and(|turn| turn.id == expected_turn)
            {
                return Ok(None);
            }
            let revision = store
                .queued_message(id, &turn)
                .ok_or("Queued message is missing")?
                .revision;
            Ok(claim_steering_input(store, id, &turn, revision)
                .ok()
                .map(|(message, active_turn)| (message, active_turn, connection)))
        })();
        Ok(claim)
    })
}

pub(super) fn claim(
    state: &RegistryState,
    id: &SessionId,
) -> Result<Option<sdable_core::session::QueuedMessage>, ErrorInput> {
    mutate_admitted(state, id, |store| store.claim_queued_message(id))
}

fn claim_steering_input(
    store: &mut SessionStore,
    id: &SessionId,
    message: &TurnId,
    revision: u64,
) -> Result<(sdable_core::session::QueuedMessage, TurnId), ErrorInput> {
    let turn = store
        .active_turn_for_session(id)
        .ok_or("No active Turn to steer")?;
    // Steering inherits the live Turn's settings. Leave a different selection
    // pending for the dispatcher, which applies the queued snapshot on start.
    let input = &store
        .queued_message(id, message)
        .ok_or("Queued message is missing")?
        .input;
    if turn.model.as_deref() != Some(input.model.as_str())
        || turn.reasoning_effort != input.reasoning_effort
        || turn.service_tier != input.service_tier
        || turn.permission_mode.as_deref() != Some(input.permission_mode.as_str())
    {
        return Err("Queued input requires a Turn with different execution settings".into());
    }
    let claimed = store.claim_steering_message(id, message, revision, &turn.id)?;
    Ok((claimed, turn.id))
}

pub(super) fn claim_pending(
    state: &RegistryState,
    id: &SessionId,
    message: &TurnId,
) -> Result<Option<SteeringClaim>, ErrorInput> {
    let Some((expected, connection)) = state.sessions.steering_candidate(id)? else {
        return Ok(None);
    };
    mutate_admitted(state, id, |store| {
        if !crate::agent_runtime::SessionController::steering_turn_active(store, id)
            || store
                .active_turn_for_session(id)
                .is_none_or(|turn| turn.id != expected)
            || store.queue_has_unresolved_steering(id)
        {
            return Ok(None);
        }
        let Some(pending) = store
            .queued_message(id, message)
            .filter(|entry| entry.state == sdable_core::session::QueueMessageState::Pending)
        else {
            return Ok(None);
        };
        let revision = pending.revision;
        Ok(claim_steering_input(store, id, message, revision)
            .ok()
            .map(|(claimed, active)| (claimed, active, connection)))
    })
}

#[cfg(test)]
mod tests;
