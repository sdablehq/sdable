use super::*;
use sdable_core::{
    error::ErrorScope,
    session::{SessionError, SessionProviderTurn},
};

impl SessionController {
    pub(crate) fn record_native_observation(
        &self,
        session_id: &str,
        core_turn_id: &str,
        provider_session_id: &str,
        turns: &[SessionProviderTurn],
        bindings: &[agents::AgentNativeToolBinding],
        parts: &[sdable_core::session::SessionMessagePart],
        tool_bindings: &[agents::AgentToolInvocationBinding],
        duration_ms: Option<u64>,
    ) -> Result<(), ErrorInput> {
        let categories = super::part_categories::observed(provider_session_id, parts);
        let result: Result<(), ErrorInput> = (|| {
            let session = SessionId::from(session_id.to_owned());
            let turn = sdable_core::session::TurnId::from(core_turn_id.to_owned());
            let committed = self.with_session_owned(&session, |store| {
                let previous = store.clone();
                let mut next = previous.clone();
                let native_changed = Self::apply_native_observation(
                    &mut next,
                    &session,
                    &turn,
                    provider_session_id,
                    turns,
                    bindings,
                )?;
                if native_changed && !turns.is_empty() {
                    self.turn_authority
                        .apply(
                            &mut next,
                            TurnLifecycleCommand::PromptReceipt {
                                turn_id: turn.clone(),
                                delivery: sdable_core::session::PromptDelivery::Accepted,
                            },
                        )
                        .map_err(ErrorInput::source)?;
                }
                let categories_changed = next
                    .record_part_categories(&turn, provider_session_id, &categories)
                    .map_err(ErrorInput::source)?;
                let duration_changed =
                    next.record_provider_duration(&turn, provider_session_id, duration_ms)?;
                let tool_changed =
                    Self::apply_tool_observation(&mut next, &session, &turn, parts, tool_bindings)?;
                if !native_changed && !categories_changed && !tool_changed && !duration_changed {
                    return Ok(None);
                }
                store.persist(next.clone())?;
                Ok(Some((previous, next)))
            })?;
            if let Some((previous, next)) = committed {
                self.publish_native_observation_changes(&previous, &next, &session)?;
            }
            Ok(())
        })();
        result.map_err(|input| {
            let mut error = ErrorScope::named("agentTransportFailed").capture(input);
            error.context["nativeObservation"] = json!({
                "sessionId": session_id,
                "turnId": core_turn_id,
                "providerSessionId": provider_session_id,
            });
            error.into()
        })
    }
    pub(super) fn apply_native_observation(
        store: &mut SessionStore,
        session: &SessionId,
        turn: &sdable_core::session::TurnId,
        provider_session_id: &str,
        turns: &[SessionProviderTurn],
        bindings: &[agents::AgentNativeToolBinding],
    ) -> Result<bool, ErrorInput> {
        if store
            .turn(turn)
            .is_none_or(|turn| &turn.session_id != session)
        {
            return Err(ErrorInput::source(SessionError::InvalidSessionTransition));
        }
        let mut changed = store
            .record_provider_turns(turn, provider_session_id, turns)
            .map_err(ErrorInput::source)?;
        for binding in bindings {
            if binding.provider_session_id != provider_session_id {
                return Err(ErrorInput::source(SessionError::InvalidSessionTransition));
            }
            changed |= store
                .bind_tool_source(
                    session,
                    turn,
                    &binding.invocation_id,
                    &binding.provider_session_id,
                    &binding.provider_turn_id,
                    &binding.provider_item_id,
                )
                .map_err(ErrorInput::source)?;
        }
        Ok(changed)
    }

    pub(super) fn apply_tool_observation(
        store: &mut SessionStore,
        session: &SessionId,
        turn: &sdable_core::session::TurnId,
        parts: &[sdable_core::session::SessionMessagePart],
        bindings: &[agents::AgentToolInvocationBinding],
    ) -> Result<bool, ErrorInput> {
        if bindings.is_empty() {
            return Ok(false);
        }
        let owner = store
            .turn(turn)
            .ok_or_else(|| ErrorInput::source(SessionError::InvalidSessionTransition))?;
        let message = SessionEvent {
            provider_duration_ms: None,
            event_id: owner.event_id,
            sequence: 0,
            kind: SessionEventKind::AssistantMessage,
            content: String::new(),
            parts: parts.to_vec(),
            provider_turn_id: None,
            provider_turns: Vec::new(),
            interrupted: false,
            replaces_event_id: None,
            images: Vec::new(),
            image_offsets: Vec::new(),
            source: None,
        };
        let mut changed = false;
        for binding in bindings {
            crate::agent_runtime::tool_invocation::persistent_owner(
                store,
                session,
                binding,
                Some(turn),
            )?;
            changed |= store
                .bind_tool_source_to_part(
                    session,
                    turn,
                    &binding.invocation_id,
                    &binding.part_id,
                    &message,
                )
                .map_err(|error| {
                    crate::agent_runtime::tool_invocation::binding_failure(
                        session,
                        binding,
                        ErrorInput::source(error),
                    )
                })?;
        }
        Ok(changed)
    }

    pub(super) fn publish_native_observation_changes(
        &self,
        store: &SessionStore,
        next: &SessionStore,
        session: &SessionId,
    ) -> Result<(), ErrorInput> {
        let owner = next
            .session(session)
            .ok_or_else(|| ErrorInput::source(SessionError::InvalidSessionTransition))?;
        let interactions = next
            .interactions_for_session(session)
            .into_iter()
            .filter(|item| {
                store
                    .interaction(&item.interaction_id)
                    .is_some_and(|old| old.source_call != item.source_call)
            })
            .map(|item| item.interaction_id)
            .collect::<Vec<_>>();
        for plan in next.changed_plan_sources(store) {
            self.state_notifications.publish(
                crate::control_plane::session_realtime::SessionStateChange::project_plan(
                    &owner, plan,
                ),
            );
        }
        for (initiative, _version) in next.changed_initiative_sources(store) {
            self.state_notifications.publish(
                crate::control_plane::session_realtime::SessionStateChange::project_plan(
                    &owner, initiative,
                ),
            );
        }
        for request_id in interactions {
            self.publish_interaction(&owner, &request_id);
        }
        Ok(())
    }
}

#[cfg(test)]
mod activity_tests;
#[cfg(test)]
mod category_process_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod time_consumer_tests;
