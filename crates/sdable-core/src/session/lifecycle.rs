use super::*;

impl SessionStore {
    pub fn session_for_open_command(&self, command_id: &str) -> Option<AgentSession> {
        match self.command_outcomes.get(command_id)? {
            SessionCommandOutcome::Session(session) => self.session(&session.id),
            _ => None,
        }
    }
    pub fn open_global_session(
        &mut self,
        project_id: &ProjectId,
        session_space: SessionSpace,
        adapter: String,
        command_id: String,
    ) -> Result<AgentSession, SessionError> {
        self.open_scoped_session(
            project_id,
            session_space,
            None,
            Vec::new(),
            None,
            None,
            adapter,
            command_id,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn open_change_session(
        &mut self,
        project_id: &ProjectId,
        change_id: ChangeId,
        context_change_ids: Vec<ChangeId>,
        created_stage: Stage,
        attempt_id: Option<AttemptId>,
        adapter: String,
        command_id: String,
    ) -> Result<AgentSession, SessionError> {
        self.open_scoped_session(
            project_id,
            SessionSpace::Changes,
            Some(SessionSubject::Change { change_id }),
            context_change_ids,
            Some(created_stage),
            attempt_id,
            adapter,
            command_id,
        )
    }

    pub fn open_subject_session(
        &mut self,
        project_id: &ProjectId,
        session_space: SessionSpace,
        subject: SessionSubject,
        adapter: String,
        command_id: String,
    ) -> Result<AgentSession, SessionError> {
        self.open_scoped_session(
            project_id,
            session_space,
            Some(subject),
            Vec::new(),
            None,
            None,
            adapter,
            command_id,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn open_scoped_session(
        &mut self,
        project_id: &ProjectId,
        session_space: SessionSpace,
        subject: Option<SessionSubject>,
        context_change_ids: Vec<ChangeId>,
        created_stage: Option<Stage>,
        attempt_id: Option<AttemptId>,
        adapter: String,
        command_id: String,
    ) -> Result<AgentSession, SessionError> {
        if context_change_ids.len() > crate::session_context::CONTEXT_CHANGE_LIMIT
            || (session_space != SessionSpace::Changes && !context_change_ids.is_empty())
            || !Self::valid_session_binding(
                session_space,
                subject.as_ref(),
                created_stage,
                attempt_id.as_ref(),
            )
        {
            return Err(SessionError::InvalidSessionTransition);
        }
        let payload = scoped_open_payload(
            project_id, session_space, subject.as_ref(), &context_change_ids,
            created_stage, attempt_id.as_ref(), &adapter,
        );
        if let Some(outcome) = self.existing_command(&command_id, &payload)? {
            return match outcome {
                SessionCommandOutcome::Session(session) => Ok(session),
                SessionCommandOutcome::Sessions(_)
                | SessionCommandOutcome::DelegatedFollowup { .. } => {
                    Err(SessionError::DuplicateCommand(command_id))
                }
            };
        }
        let session = AgentSession {
            trigger: None,
            id: scoped_open_id(&command_id, &payload),
            parent_session_id: None,
            delegated_from_turn_id: None,
            delegated_task: None,
            delegated_order: None,
            project_id: project_id.clone(),
            session_space: Some(session_space),
            subject,
            context_change_ids,
            created_stage,
            attempt_id,
            adapter,
            title: None,
            model: None,
            reasoning_effort: None,
            service_tier: None,
            status: SessionStatus::Disconnected,
            revision: 0,
            last_error: None,
            provider_session_id: None,
            provider_workspace: None,
            delegated_workspace: None,
            last_read_sequence: None,
        };
        self.sessions.insert(session.id.clone(), session.clone());
        self.record_command(
            command_id,
            &payload,
            SessionCommandOutcome::Session(session.clone()),
        );
        Ok(session)
    }

    fn valid_session_binding(
        session_space: SessionSpace,
        subject: Option<&SessionSubject>,
        created_stage: Option<Stage>,
        attempt_id: Option<&AttemptId>,
    ) -> bool {
        match (session_space, subject) {
            (SessionSpace::Changes, Some(SessionSubject::Change { .. })) => created_stage.is_some(),
            (SessionSpace::Changes, None) => created_stage.is_none() && attempt_id.is_none(),
            (SessionSpace::Specs, Some(SessionSubject::Spec { key }))
            | (SessionSpace::Principles, Some(SessionSubject::Principle { key })) => {
                created_stage.is_none() && attempt_id.is_none() && !key.trim().is_empty()
            }
            (SessionSpace::Specs | SessionSpace::Principles, None)
            | (SessionSpace::Guide | SessionSpace::Settings, None) => {
                created_stage.is_none() && attempt_id.is_none()
            }
            _ => false,
        }
    }

    pub fn record_connection(
        &mut self,
        session_id: &SessionId,
        command_id: String,
        expected_revision: u64,
        status: SessionStatus,
        error: Option<String>,
    ) -> Result<AgentSession, SessionError> {
        if !matches!(
            status,
            SessionStatus::Connected | SessionStatus::Connecting | SessionStatus::Disconnected
        ) {
            return Err(SessionError::InvalidSessionTransition);
        }
        let session = self
            .sessions
            .get(session_id)
            .cloned()
            .ok_or_else(|| SessionError::SessionNotFound(session_id.clone()))?;
        let payload = format!(
            "connection|{}|{}|{}|{:?}|{:?}",
            session_id.as_str(),
            expected_revision,
            session.adapter,
            status,
            error
        );
        if let Some(outcome) = self.existing_command(&command_id, &payload)? {
            return match outcome {
                SessionCommandOutcome::Session(session) => Ok(session),
                SessionCommandOutcome::Sessions(_)
                | SessionCommandOutcome::DelegatedFollowup { .. } => {
                    Err(SessionError::DuplicateCommand(command_id))
                }
            };
        }
        if session.revision != expected_revision {
            return Err(SessionError::StaleRevision {
                expected: expected_revision,
                actual: session.revision,
            });
        }
        if session.status == SessionStatus::Archived {
            return Err(SessionError::InvalidSessionTransition);
        }
        let preserve_start_failure =
            status == SessionStatus::Disconnected && self.has_child_start_failure(session_id);
        let session = self
            .sessions
            .get_mut(session_id)
            .expect("session checked above");
        session.status = status;
        session.revision += 1;
        if !preserve_start_failure {
            session.last_error = error;
        }
        let result = session.clone();
        self.record_command(
            command_id,
            &payload,
            SessionCommandOutcome::Session(result.clone()),
        );
        Ok(result)
    }

    fn require_inactive_root_family(&self, session_id: &SessionId) -> Result<(), SessionError> {
        let session = self
            .sessions
            .get(session_id)
            .ok_or_else(|| SessionError::SessionNotFound(session_id.clone()))?;
        if session.parent_session_id.is_some()
            || self.active_turn_for_session(session_id).is_some()
            || self
                .children_of(session_id)
                .iter()
                .any(|child| self.subagent_is_active(&child.id))
        {
            return Err(SessionError::InvalidSessionTransition);
        }
        Ok(())
    }

    pub fn archive_session(
        &mut self,
        session_id: &SessionId,
        command_id: String,
        expected_revision: u64,
    ) -> Result<AgentSession, SessionError> {
        let session = self
            .sessions
            .get(session_id)
            .cloned()
            .ok_or_else(|| SessionError::SessionNotFound(session_id.clone()))?;
        let payload = format!("archive|{}|{}", session_id.as_str(), expected_revision);
        if let Some(outcome) = self.existing_command(&command_id, &payload)? {
            return match outcome {
                SessionCommandOutcome::Session(session) => Ok(session),
                SessionCommandOutcome::Sessions(_)
                | SessionCommandOutcome::DelegatedFollowup { .. } => {
                    Err(SessionError::DuplicateCommand(command_id))
                }
            };
        }
        if session.revision != expected_revision {
            return Err(SessionError::StaleRevision {
                expected: expected_revision,
                actual: session.revision,
            });
        }
        self.require_inactive_root_family(session_id)?;
        if session.status == SessionStatus::Archived {
            self.record_command(
                command_id,
                &payload,
                SessionCommandOutcome::Session(session.clone()),
            );
            return Ok(session);
        }
        let session = self
            .sessions
            .get_mut(session_id)
            .expect("session checked above");
        session.status = SessionStatus::Archived;
        session.revision += 1;
        session.last_error = None;
        let result = session.clone();
        for child in self.children_of(session_id) {
            if let Some(stored) = self.sessions.get_mut(&child.id) {
                stored.status = SessionStatus::Archived;
                stored.revision += 1;
            }
        }
        self.record_command(
            command_id,
            &payload,
            SessionCommandOutcome::Session(result.clone()),
        );
        Ok(result)
    }

    pub fn delete_session(
        &mut self,
        session_id: &SessionId,
        command_id: String,
        expected_revision: u64,
    ) -> Result<(), SessionError> {
        let payload = format!("delete|{}|{}", session_id.as_str(), expected_revision);
        if let Some(outcome) = self.existing_command(&command_id, &payload)? {
            return match outcome {
                SessionCommandOutcome::Sessions(_) => Ok(()),
                SessionCommandOutcome::Session(_)
                | SessionCommandOutcome::DelegatedFollowup { .. } => {
                    Err(SessionError::DuplicateCommand(command_id))
                }
            };
        }
        let session = self
            .sessions
            .get(session_id)
            .cloned()
            .ok_or_else(|| SessionError::SessionNotFound(session_id.clone()))?;
        if session.revision != expected_revision {
            return Err(SessionError::StaleRevision {
                expected: expected_revision,
                actual: session.revision,
            });
        }
        self.require_inactive_root_family(session_id)?;
        let mut removed = self
            .children_of(session_id)
            .into_iter()
            .map(|child| child.id)
            .collect::<BTreeSet<_>>();
        removed.insert(session_id.clone());
        for id in &removed {
            self.sessions.remove(id);
            self.anchors.remove(id);
            self.message_queues.remove(id);
            self.pending_delegated_followups.remove(id);
            self.definition_proposals
                .retain(|_, proposal| &proposal.session_id != id);
            self.definition_review_facts
                .retain(|_, fact| &fact.session_id != id);
            self.definition_save_commands
                .retain(|_, command| &command.session_id != id);
            self.interaction_responses
                .retain(|_, response| &response.session_id != id);
            self.delegated_facts
                .retain(|_, fact| &fact.source_session_id != id && &fact.target_session_id != id);
            self.pending_delegated_messages
                .retain(|fact_id, _| self.delegated_facts.contains_key(fact_id));
            self.pending_parent_deliveries
                .retain(|_, delivery| self.delegated_facts.contains_key(&delivery.result_fact_id));
        }
        self.remove_turns_for_sessions(&removed);
        self.record_command(
            command_id,
            &payload,
            SessionCommandOutcome::Sessions(Vec::new()),
        );
        Ok(())
    }

    pub fn archive_all(
        &mut self,
        project_id: &ProjectId,
        command_id: String,
    ) -> Result<Vec<AgentSession>, SessionError> {
        let payload = format!("archive-all|{}", project_id.as_str());
        if let Some(outcome) = self.existing_command(&command_id, &payload)? {
            return match outcome {
                SessionCommandOutcome::Sessions(sessions) => Ok(sessions),
                SessionCommandOutcome::Session(_)
                | SessionCommandOutcome::DelegatedFollowup { .. } => {
                    Err(SessionError::DuplicateCommand(command_id))
                }
            };
        }

        let session_ids = self
            .sessions
            .values()
            .filter(|session| {
                &session.project_id == project_id
                    && matches!(
                        session.status,
                        SessionStatus::Connecting | SessionStatus::Connected
                    )
            })
            .map(|session| session.id.clone())
            .collect::<Vec<_>>();
        let mut archived = Vec::with_capacity(session_ids.len());
        for session_id in session_ids {
            let session = self
                .sessions
                .get_mut(&session_id)
                .expect("session checked above");
            session.status = SessionStatus::Archived;
            session.revision += 1;
            session.last_error = None;
            archived.push(session.clone());
        }
        self.record_command(
            command_id,
            &payload,
            SessionCommandOutcome::Sessions(archived.clone()),
        );
        Ok(archived)
    }
}

#[cfg(test)]
mod tests;

pub(crate) fn target_open_id(target: &crate::session_controller::SessionTarget, command: &str) -> SessionId {
    scoped_open_id(command, &scoped_open_payload(
        &target.project_id, target.session_space, target.subject.as_ref(), &target.context_change_ids,
        target.created_stage, target.attempt_id.as_ref(), &target.adapter,
    ))
}

fn scoped_open_id(command: &str, payload: &str) -> SessionId {
    SessionId::from(stable_id(&format!("session|{command}|{payload}")))
}

fn scoped_open_payload(
    project: &ProjectId,
    space: SessionSpace,
    subject: Option<&SessionSubject>,
    related: &[ChangeId],
    stage: Option<Stage>,
    attempt: Option<&AttemptId>,
    adapter: &str,
) -> String {
    format!("open|{}|{space:?}|{subject:?}|{related:?}|{stage:?}|{attempt:?}|{adapter}", project.as_str())
}
