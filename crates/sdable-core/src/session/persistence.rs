use super::*;

impl SessionStore {
    pub fn recover_legacy_change_bindings(
        &mut self,
        bindings: &[(ProjectId, SessionId, ChangeId)],
        valid_changes: &BTreeSet<(ProjectId, ChangeId)>,
    ) -> usize {
        let mut candidates = BTreeMap::<(ProjectId, SessionId), BTreeSet<ChangeId>>::new();
        for (project_id, session_id, change_id) in bindings {
            if valid_changes.contains(&(project_id.clone(), change_id.clone())) {
                candidates
                    .entry((project_id.clone(), session_id.clone()))
                    .or_default()
                    .insert(change_id.clone());
            }
        }

        let recover = |session: &mut AgentSession| {
            if session.session_space.is_some() || session.subject.is_some() {
                return false;
            }
            let Some(change_ids) =
                candidates.get(&(session.project_id.clone(), session.id.clone()))
            else {
                return false;
            };
            if change_ids.len() != 1 {
                return false;
            }
            let change_id = change_ids.first().expect("one recovery candidate");
            session.session_space = Some(SessionSpace::Changes);
            session.subject = Some(SessionSubject::Change {
                change_id: (*change_id).clone(),
            });
            true
        };

        let recovered_ids = self
            .sessions
            .values_mut()
            .filter_map(|session| recover(session).then(|| session.id.clone()))
            .collect::<BTreeSet<_>>();
        for outcome in self.command_outcomes.values_mut() {
            match outcome {
                SessionCommandOutcome::Session(session)
                | SessionCommandOutcome::DelegatedFollowup { session, .. } => {
                    if recovered_ids.contains(&session.id) {
                        recover(session);
                    }
                }
                SessionCommandOutcome::Sessions(sessions) => {
                    for session in sessions {
                        if recovered_ids.contains(&session.id) {
                            recover(session);
                        }
                    }
                }
            }
        }
        recovered_ids.len()
    }

    pub fn sessions_for_project(&self, project_id: &ProjectId) -> Vec<AgentSession> {
        self.sessions
            .values()
            .filter(|session| &session.project_id == project_id)
            .cloned()
            .collect()
    }

    pub fn delete_for_change(
        &mut self,
        project_id: &ProjectId,
        change_id: &ChangeId,
    ) -> Vec<SessionId> {
        let mut session_ids = self
            .sessions
            .values()
            .filter(|session| {
                &session.project_id == project_id && session.change_id() == Some(change_id)
            })
            .map(|session| session.id.clone())
            .collect::<BTreeSet<_>>();
        for outcome in self.command_outcomes.values() {
            match outcome {
                SessionCommandOutcome::Session(session)
                | SessionCommandOutcome::DelegatedFollowup { session, .. } => {
                    if &session.project_id == project_id && session.change_id() == Some(change_id) {
                        session_ids.insert(session.id.clone());
                    }
                }
                SessionCommandOutcome::Sessions(sessions) => {
                    session_ids.extend(sessions.iter().filter_map(|session| {
                        (&session.project_id == project_id
                            && session.change_id() == Some(change_id))
                        .then(|| session.id.clone())
                    }));
                }
            }
        }
        self.sessions
            .retain(|session_id, _| !session_ids.contains(session_id));
        self.definition_preparation_reservations
            .retain(|(session_id, _, _), _| !session_ids.contains(session_id));
        self.anchors
            .retain(|session_id, _| !session_ids.contains(session_id));
        self.definition_proposals
            .retain(|_, proposal| !session_ids.contains(&proposal.session_id));
        self.definition_review_facts
            .retain(|_, fact| !session_ids.contains(&fact.session_id));
        self.definition_save_commands
            .retain(|_, command| !session_ids.contains(&command.session_id));
        self.interactions.retain(|id, item| {
            let keep = !(&item.project_id == project_id
                && item.change_id.as_ref() == Some(change_id))
                && item
                    .source_session_id
                    .as_ref()
                    .is_none_or(|id| !session_ids.contains(id));
            if !keep && let Some(change) = item.human_gate() {
                self.human_gate_changes
                    .insert((change.clone(), id.clone()), false);
            }
            keep
        });
        self.interaction_responses
            .retain(|_, response| !session_ids.contains(&response.session_id));
        self.delegated_facts.retain(|_, fact| {
            !session_ids.contains(&fact.source_session_id)
                && !session_ids.contains(&fact.target_session_id)
        });
        self.pending_delegated_messages
            .retain(|id, _| self.delegated_facts.contains_key(id));
        self.pending_parent_deliveries
            .retain(|_, delivery| self.delegated_facts.contains_key(&delivery.result_fact_id));
        self.message_queues
            .retain(|session_id, _| !session_ids.contains(session_id));
        self.pending_delegated_followups
            .retain(|session_id, _| !session_ids.contains(session_id));
        self.remove_turns_for_sessions(&session_ids);
        self.command_outcomes.retain(|_, outcome| match outcome {
            SessionCommandOutcome::Session(session)
            | SessionCommandOutcome::DelegatedFollowup { session, .. } => {
                !session_ids.contains(&session.id)
            }
            SessionCommandOutcome::Sessions(sessions) => {
                sessions.retain(|session| !session_ids.contains(&session.id));
                !sessions.is_empty()
            }
        });
        self.command_payloads
            .retain(|command_id, _| self.command_outcomes.contains_key(command_id));
        session_ids.into_iter().collect()
    }

    pub(super) fn remove_turns_for_sessions(&mut self, sessions: &BTreeSet<SessionId>) {
        for (id, _) in self
            .turns
            .extract_if(.., |_, turn| sessions.contains(&turn.session_id))
        {
            self.definition_preparations.remove(&id);
            self.part_categories.remove(&id);
            self.pending_action_receipts.remove(&id);
        }
    }

    pub fn remove_context_change(&mut self, project_id: &ProjectId, change_id: &ChangeId) {
        let clean = |session: &mut AgentSession| {
            if &session.project_id == project_id {
                let previous_len = session.context_change_ids.len();
                session.context_change_ids.retain(|id| id != change_id);
                if session.context_change_ids.len() != previous_len {
                    session.revision += 1;
                }
            }
        };
        for session in self.sessions.values_mut() {
            clean(session);
        }
        for outcome in self.command_outcomes.values_mut() {
            match outcome {
                SessionCommandOutcome::Session(session)
                | SessionCommandOutcome::DelegatedFollowup { session, .. } => clean(session),
                SessionCommandOutcome::Sessions(sessions) => sessions.iter_mut().for_each(clean),
            }
        }
    }

    pub fn established_sessions_for_project(&self, project_id: &ProjectId) -> Vec<AgentSession> {
        self.sessions
            .values()
            .filter(|session| {
                &session.project_id == project_id && self.is_established_session(&session.id)
            })
            .cloned()
            .collect()
    }

    pub fn session(&self, session_id: &SessionId) -> Option<AgentSession> {
        self.sessions.get(session_id).cloned()
    }

    pub fn correction_target(
        &self,
        session_id: &SessionId,
        user_event_id: &str,
    ) -> Result<SessionCorrectionTarget, SessionError> {
        let anchors = self
            .anchors
            .get(session_id)
            .ok_or_else(|| SessionError::SessionNotFound(session_id.clone()))?;
        let active = anchors
            .iter()
            .filter(|anchor| anchor.active)
            .collect::<Vec<_>>();
        let [.., user, assistant] = active.as_slice() else {
            return Err(SessionError::InvalidSessionTransition);
        };
        if user.event_id != user_event_id
            || user.kind != SessionAnchorKind::UserMessage
            || assistant.kind != SessionAnchorKind::AssistantTurn
            || !assistant.interrupted
            || assistant.provider_turn_id.is_none()
            || assistant
                .turn_id
                .as_ref()
                .and_then(|id| self.turn(id))
                .is_some_and(|turn| turn.action_execution_id.is_some())
        {
            return Err(SessionError::InvalidSessionTransition);
        }
        Ok(SessionCorrectionTarget {
            user_event: (*user).clone(),
            assistant_event: (*assistant).clone(),
            provider_turn_id: assistant.provider_turn_id.clone().expect("checked above"),
        })
    }

    pub(super) fn commit_correction_internal(
        &mut self,
        session_id: &SessionId,
        expected_user_event_id: &str,
        corrected_user: SessionEvent,
        corrected_assistant: SessionEvent,
    ) -> Result<(), SessionError> {
        let target = self.correction_target(session_id, expected_user_event_id)?;
        if corrected_user.kind != SessionEventKind::UserMessage
            || corrected_assistant.kind != SessionEventKind::AssistantMessage
            || corrected_user.sequence != target.user_event.sequence
            || corrected_assistant.sequence != target.assistant_event.sequence
            || corrected_user.replaces_event_id.as_deref() != Some(expected_user_event_id)
            || corrected_user.event_id == corrected_assistant.event_id
            || corrected_user.event_id.trim().is_empty()
            || corrected_assistant.event_id.trim().is_empty()
            || self
                .sessions
                .get(session_id)
                .is_none_or(|session| session.status == SessionStatus::Archived)
            || self.anchors.values().flatten().any(|anchor| {
                anchor.event_id == corrected_user.event_id
                    || anchor.event_id == corrected_assistant.event_id
            })
        {
            return Err(SessionError::InvalidSessionTransition);
        }
        let turn_id = corrected_user
            .event_id
            .strip_prefix("user:")
            .filter(|id| !id.is_empty())
            .map(|id| TurnId::from(id.to_owned()))
            .ok_or(SessionError::InvalidSessionTransition)?;
        let mut replacement = corrected_assistant.clone();
        replacement.replaces_event_id = Some(target.assistant_event.event_id.clone());
        self.stage_visible_message(session_id, HistoryEntry::new(corrected_user.clone()))?;
        self.stage_visible_message(session_id, HistoryEntry::new(replacement))?;
        let anchors = self
            .anchors
            .get_mut(session_id)
            .expect("target checked above");
        for anchor in anchors.iter_mut() {
            if anchor.event_id == target.user_event.event_id
                || anchor.event_id == target.assistant_event.event_id
            {
                anchor.active = false;
            }
        }
        self.append_anchor(SessionAnchor {
            event_id: corrected_user.event_id,
            session_id: session_id.clone(),
            sequence: 0,
            turn_id: Some(turn_id.clone()),
            kind: SessionAnchorKind::UserMessage,
            source: corrected_user.source,
            provider_turn_id: None,
            interrupted: false,
            replaces_event_id: corrected_user.replaces_event_id,
            active: true,
        })?;
        self.append_anchor(SessionAnchor {
            event_id: corrected_assistant.event_id,
            session_id: session_id.clone(),
            sequence: 0,
            turn_id: Some(turn_id),
            kind: SessionAnchorKind::AssistantTurn,
            source: corrected_assistant.source,
            provider_turn_id: corrected_assistant.provider_turn_id,
            interrupted: corrected_assistant.interrupted,
            replaces_event_id: corrected_assistant.replaces_event_id,
            active: true,
        })?;
        if let Some(session) = self.sessions.get_mut(session_id) {
            if target.user_event.sequence == 0 {
                session.title = session_title(&corrected_user.content);
            }
            session.revision += 1;
        }
        Ok(())
    }
}
