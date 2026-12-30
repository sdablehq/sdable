use sdable_core::error::ErrorInput;
use sdable_core::session::{
    AgentTurnPhase, AgentTurnStatus, DelegatedFactKind, QueueMessageState, SessionAnchorKind,
    SessionId, SessionMessageSource, SessionStore, TurnId,
};

pub(super) enum AgentProviderRoute {
    Fresh,
    Bound {
        provider_id: String,
        workspace: String,
    },
    Unavailable(&'static str),
}

impl AgentProviderRoute {
    pub(super) fn require_available(&self) -> Result<(), ErrorInput> {
        match self {
            Self::Unavailable(reason) => Err((*reason).into()),
            Self::Fresh | Self::Bound { .. } => Ok(()),
        }
    }

    pub(super) fn dispatch_session_id(
        self,
        workspace: &std::path::Path,
    ) -> Result<Option<String>, ErrorInput> {
        match self {
            Self::Fresh => Ok(None),
            Self::Bound {
                provider_id,
                workspace: bound_workspace,
            } if bound_workspace == workspace.to_string_lossy() => Ok(Some(provider_id)),
            Self::Bound { .. } => {
                Err("Provider Session Workspace no longer matches this Session".into())
            }
            Self::Unavailable(reason) => Err(reason.into()),
        }
    }
}

pub(super) fn provider_route(
    store: &SessionStore,
    session_id: &SessionId,
) -> Result<AgentProviderRoute, ErrorInput> {
    let session = store.session(session_id).ok_or("Session is missing")?;
    if let Some((provider_id, workspace)) = session.provider_binding() {
        return Ok(AgentProviderRoute::Bound {
            provider_id: provider_id.into(),
            workspace: workspace.into(),
        });
    }
    if session.provider_session_id.is_some() || session.provider_workspace.is_some() {
        return Ok(AgentProviderRoute::Unavailable(
            "Provider Session identity is incomplete",
        ));
    }

    let turns = store.turns_for_session(session_id);
    let accepted_first_turn = turns.len() == 1
        && turns[0].phase == AgentTurnPhase::Accepted
        && turns[0].status == AgentTurnStatus::Starting
        && turns[0].outcome.is_none()
        && turns[0].provider_turn_id.is_none();
    let turns_are_pre_dispatch = turns.is_empty() || accepted_first_turn;
    let accepted_first_turn_id = accepted_first_turn.then(|| &turns[0].id);
    if turns_are_pre_dispatch
        && initial_turn_inputs_are_pre_dispatch(store, session_id, accepted_first_turn_id)?
    {
        Ok(AgentProviderRoute::Fresh)
    } else {
        Ok(AgentProviderRoute::Unavailable(
            "Provider Session identity is unavailable for existing conversation history",
        ))
    }
}

fn initial_turn_inputs_are_pre_dispatch(
    store: &SessionStore,
    session_id: &SessionId,
    accepted_first_turn_id: Option<&TurnId>,
) -> Result<bool, ErrorInput> {
    let queue = store
        .message_queue(session_id)
        .map_err(sdable_core::error::ErrorInput::message)?;
    let suspended_before_admission = |id: &TurnId, state: QueueMessageState| {
        state == QueueMessageState::Suspended
            && store.turn(id).is_none()
            && store.queued_message_source(session_id, id) == SessionMessageSource::Composer
    };
    let queue_is_pre_dispatch = queue.messages.iter().all(|message| {
        matches!(
            message.state,
            QueueMessageState::Pending
                | QueueMessageState::Dispatching
                | QueueMessageState::Removed
        ) || suspended_before_admission(&message.turn_id, message.state)
            || (accepted_first_turn_id == Some(&message.turn_id)
                && message.state == QueueMessageState::Dispatched)
    });
    let anchors = store.anchors_for_session(session_id);
    let anchors_are_pre_dispatch = anchors.iter().all(|anchor| {
        if anchor.provider_turn_id.is_some() {
            return false;
        }
        if anchor.kind == SessionAnchorKind::DelegatedMessage {
            let Some(fact) = store.delegated_fact(&anchor.event_id) else {
                return false;
            };
            let Some(pending) = store.pending_delegated_message(&anchor.event_id) else {
                return false;
            };
            return anchor.source == Some(SessionMessageSource::Delegated)
                && fact.target_session_id == *session_id
                && fact.sequence == anchor.sequence
                && anchor.turn_id.as_ref() == Some(&fact.source_turn_id)
                && matches!(fact.kind, DelegatedFactKind::Message { .. })
                && pending.fact_id == fact.id
                && pending.content.is_some()
                && pending.claimed_by_turn_id.is_none();
        }
        if anchor.kind == SessionAnchorKind::DelegatedStop {
            return true;
        }
        if !matches!(
            anchor.kind,
            SessionAnchorKind::UserMessage | SessionAnchorKind::HumanCommand
        ) {
            return false;
        }
        let Some(turn_id) = anchor.turn_id.as_ref() else {
            return false;
        };
        (accepted_first_turn_id == Some(turn_id))
            || (anchor.source == Some(SessionMessageSource::Composer)
                && queue.messages.iter().any(|message| {
                    message.turn_id == *turn_id
                        && (matches!(
                            message.state,
                            QueueMessageState::Pending | QueueMessageState::Dispatching
                        ) || suspended_before_admission(turn_id, message.state))
                }))
    });
    Ok(queue_is_pre_dispatch && anchors_are_pre_dispatch)
}

fn initial_provider_session_is_establishing(
    store: &SessionStore,
    session_id: &SessionId,
    active_turn_id: Option<&TurnId>,
) -> Result<bool, ErrorInput> {
    let session = store.session(session_id).ok_or("Session is missing")?;
    if session.provider_session_id.is_some() || session.provider_workspace.is_some() {
        return Ok(false);
    }
    let turns = store.turns_for_session(session_id);
    let [turn] = turns.as_slice() else {
        return Ok(false);
    };
    if active_turn_id != Some(&turn.id)
        || turn.provider_turn_id.is_some()
        || turn.outcome.is_some()
        || !matches!(
            (turn.phase, turn.status),
            (AgentTurnPhase::Accepted, AgentTurnStatus::Starting)
                | (AgentTurnPhase::Dispatching, AgentTurnStatus::Running)
                | (AgentTurnPhase::Dispatching, AgentTurnStatus::Cancelling)
        )
    {
        return Ok(false);
    }
    initial_turn_inputs_are_pre_dispatch(store, session_id, Some(&turn.id))
}

pub(super) fn history_status(
    store: &SessionStore,
    session_id: &SessionId,
    active_turn_id: Option<&TurnId>,
) -> Result<Option<crate::AgentHistoryStatus>, ErrorInput> {
    let route = provider_route(store, session_id)?;
    match route {
        AgentProviderRoute::Bound { .. } => Ok(None),
        AgentProviderRoute::Fresh => {
            if initial_provider_session_is_establishing(store, session_id, active_turn_id)? {
                Ok(Some(crate::AgentHistoryStatus::Establishing))
            } else {
                Ok(None)
            }
        }
        AgentProviderRoute::Unavailable(reason) => {
            if initial_provider_session_is_establishing(store, session_id, active_turn_id)? {
                Ok(Some(crate::AgentHistoryStatus::Establishing))
            } else {
                Ok(Some(crate::AgentHistoryStatus::Unavailable {
                    reason: reason.into(),
                    retryable: false,
                }))
            }
        }
    }
}

#[cfg(test)]
mod tests;
