use super::*;

mod continuation;

pub const MAX_ACTIVE_SUBAGENTS_PER_PARENT: usize = 3;

pub fn initial_delegated_turn_id(child_id: &SessionId) -> TurnId {
    TurnId::from(format!("subagent:{}:initial", child_id.as_str()))
}

fn create_payload(
    parent_id: &SessionId,
    source_turn_id: &TurnId,
    task: &str,
    adapter: &str,
    model: &str,
    requested_reasoning_effort: Option<&str>,
    service_tier: Option<&str>,
) -> String {
    serde_json::json!({
        "parentSessionId": parent_id,
        "sourceTurnId": source_turn_id,
        "task": task,
        "adapter": adapter,
        "model": model,
        "reasoningEffort": requested_reasoning_effort,
        "serviceTier": service_tier,
    })
    .to_string()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DelegationAdmission {
    pub session: AgentSession,
    pub created: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DelegationFollowupAdmission {
    pub session: AgentSession,
    pub turn_id: TurnId,
    pub created: bool,
}

impl SessionStore {
    pub fn delegated_session_receipt(
        &self,
        parent_id: &SessionId,
        source_turn_id: &TurnId,
        invocation_id: &str,
        task: &str,
        adapter: &str,
        model: &str,
        requested_reasoning_effort: Option<&str>,
        service_tier: Option<&str>,
    ) -> Result<Option<AgentSession>, SessionError> {
        let command_id = format!("delegation:{invocation_id}");
        let payload = create_payload(
            parent_id,
            source_turn_id,
            task,
            adapter,
            model,
            requested_reasoning_effort,
            service_tier,
        );
        match self.existing_command(&command_id, &payload)? {
            Some(SessionCommandOutcome::Session(snapshot)) => Ok(Some(
                self.sessions
                    .get(&snapshot.id)
                    .cloned()
                    .ok_or(SessionError::InvalidSessionTransition)?,
            )),
            Some(_) => Err(SessionError::DuplicateCommand(command_id)),
            None => Ok(None),
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn admit_delegated_session(
        &mut self,
        parent_id: &SessionId,
        source_turn_id: &TurnId,
        invocation_id: &str,
        task: &str,
        adapter: &str,
        model: &str,
        reasoning_effort: Option<String>,
        service_tier: Option<String>,
    ) -> Result<DelegationAdmission, SessionError> {
        self.admit_delegated_session_with_requested_effort(
            parent_id,
            source_turn_id,
            invocation_id,
            task,
            adapter,
            model,
            reasoning_effort.as_deref(),
            reasoning_effort.clone(),
            service_tier,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn admit_delegated_session_with_requested_effort(
        &mut self,
        parent_id: &SessionId,
        source_turn_id: &TurnId,
        invocation_id: &str,
        task: &str,
        adapter: &str,
        model: &str,
        requested_reasoning_effort: Option<&str>,
        reasoning_effort: Option<String>,
        service_tier: Option<String>,
    ) -> Result<DelegationAdmission, SessionError> {
        if invocation_id.trim().is_empty()
            || task.trim().is_empty()
            || adapter.trim().is_empty()
            || model.trim().is_empty()
        {
            return Err(
                SessionError::InvalidSessionTransition.with_cause(delegation_rejection(
                    "Subagent identity, task, Agent, and model must be nonempty",
                )),
            );
        }
        let command_id = format!("delegation:{invocation_id}");
        let payload = create_payload(
            parent_id,
            source_turn_id,
            task,
            adapter,
            model,
            requested_reasoning_effort,
            service_tier.as_deref(),
        );
        if let Some(outcome) = self.existing_command(&command_id, &payload)? {
            return match outcome {
                SessionCommandOutcome::Session(snapshot) => Ok(DelegationAdmission {
                    session: self
                        .sessions
                        .get(&snapshot.id)
                        .cloned()
                        .ok_or(SessionError::InvalidSessionTransition)?,
                    created: false,
                }),
                SessionCommandOutcome::Sessions(_)
                | SessionCommandOutcome::DelegatedFollowup { .. } => {
                    Err(SessionError::DuplicateCommand(command_id))
                }
            };
        }
        let parent = self
            .sessions
            .get(parent_id)
            .cloned()
            .ok_or_else(|| SessionError::SessionNotFound(parent_id.clone()))?;
        let source = self
            .turns
            .get(source_turn_id)
            .ok_or_else(|| SessionError::TurnNotFound(source_turn_id.clone()))?;
        if parent.parent_session_id.is_some()
            || parent.is_legacy()
            || parent.status == SessionStatus::Archived
            || self.message_queues.get(parent_id).is_some_and(|queue| {
                queue.messages.iter().any(|message| {
                    matches!(
                        message.state,
                        QueueMessageState::Dispatching
                            | QueueMessageState::Steering
                            | QueueMessageState::Uncertain
                    )
                })
            })
            || source.session_id != *parent_id
            || !matches!(
                source.status,
                AgentTurnStatus::Starting | AgentTurnStatus::Running
            )
        {
            return Err(
                SessionError::InvalidSessionTransition.with_cause(delegation_rejection(
                    "The source Turn is not accepting subagent creation",
                )),
            );
        }
        let children = self.children_of(parent_id);
        let active_children = children
            .iter()
            .filter(|child| {
                self.child_is_active(
                    child,
                    self.active_turn_for_session(&child.id).is_some(),
                    !self.turns_for_session(&child.id).is_empty(),
                )
            })
            .count();
        if active_children >= MAX_ACTIVE_SUBAGENTS_PER_PARENT {
            return Err(
                SessionError::InvalidSessionTransition.with_cause(delegation_rejection(
                    "The parent already has the maximum number of active subagents",
                )),
            );
        }
        let order = children
            .iter()
            .filter_map(|child| child.delegated_order)
            .max()
            .unwrap_or(0)
            + 1;
        let id = SessionId::from(stable_id(&format!("{command_id}|{payload}")));
        if self.sessions.contains_key(&id) {
            return Err(SessionError::InvalidSessionTransition);
        }
        let child = AgentSession {
            id: id.clone(),
            parent_session_id: Some(parent_id.clone()),
            delegated_from_turn_id: Some(source_turn_id.clone()),
            delegated_task: Some(task.to_string()),
            delegated_order: Some(order),
            delegated_workspace: None,
            trigger: parent.trigger,
            project_id: parent.project_id,
            session_space: parent.session_space,
            subject: parent.subject,
            context_change_ids: parent.context_change_ids,
            created_stage: parent.created_stage,
            attempt_id: parent.attempt_id,
            adapter: adapter.to_string(),
            title: session_title(task),
            model: Some(model.to_string()),
            reasoning_effort,
            service_tier,
            status: SessionStatus::Disconnected,
            revision: 0,
            last_error: None,
            provider_session_id: None,
            provider_workspace: None,
            last_read_sequence: None,
        };
        self.sessions.insert(id, child.clone());
        self.record_command(
            command_id,
            &payload,
            SessionCommandOutcome::Session(child.clone()),
        );
        Ok(DelegationAdmission {
            session: child,
            created: true,
        })
    }

    pub fn children_of(&self, parent_id: &SessionId) -> Vec<AgentSession> {
        let mut children = self
            .sessions
            .values()
            .filter(|session| session.parent_session_id.as_ref() == Some(parent_id))
            .cloned()
            .collect::<Vec<_>>();
        children.sort_by(|left, right| {
            left.delegated_order
                .cmp(&right.delegated_order)
                .then(left.id.cmp(&right.id))
        });
        children
    }

    pub fn has_pending_delegated_followup(&self, child_id: &SessionId) -> bool {
        self.pending_delegated_followups.contains_key(child_id)
    }

    pub fn pending_delegated_followup_turn(&self, child_id: &SessionId) -> Option<TurnId> {
        self.pending_delegated_followups.get(child_id).cloned()
    }

    pub fn has_child_start_failure(&self, child_id: &SessionId) -> bool {
        self.sessions.get(child_id).is_some_and(|child| {
            child.parent_session_id.is_some()
                && child.last_error.is_some()
                && self.turns_for_session(child_id).is_empty()
        })
    }

    pub(crate) fn child_is_active(
        &self,
        child: &AgentSession,
        active_turn: bool,
        has_turn: bool,
    ) -> bool {
        child.parent_session_id.is_some()
            && child.status != SessionStatus::Archived
            && (active_turn
                || self.pending_delegated_followups.contains_key(&child.id)
                || (!has_turn && child.last_error.is_none()))
    }

    pub fn subagent_is_active(&self, child_id: &SessionId) -> bool {
        self.sessions.get(child_id).is_some_and(|child| {
            self.child_is_active(
                child,
                self.active_turn_for_session(child_id).is_some(),
                !self.turns_for_session(child_id).is_empty(),
            )
        })
    }

    pub fn child_for_parent(
        &self,
        parent_id: &SessionId,
        child_id: &SessionId,
    ) -> Result<AgentSession, SessionError> {
        self.sessions
            .get(child_id)
            .filter(|child| child.parent_session_id.as_ref() == Some(parent_id))
            .cloned()
            .ok_or_else(|| {
                SessionError::InvalidSessionTransition.with_cause(delegation_rejection(
                    "The requested Session is not a child of this parent",
                ))
            })
    }

    pub fn bind_delegated_workspace(
        &mut self,
        child_id: &SessionId,
        canonical_workspace: String,
    ) -> Result<AgentSession, SessionError> {
        if canonical_workspace.trim().is_empty()
            || !std::path::Path::new(&canonical_workspace).is_absolute()
        {
            return Err(SessionError::InvalidSessionTransition);
        }
        let child = self
            .sessions
            .get_mut(child_id)
            .ok_or_else(|| SessionError::SessionNotFound(child_id.clone()))?;
        if child.parent_session_id.is_none() || child.status == SessionStatus::Archived {
            return Err(SessionError::InvalidSessionTransition);
        }
        match child.delegated_workspace.as_deref() {
            Some(existing) if existing == canonical_workspace => Ok(child.clone()),
            Some(_) => Err(SessionError::InvalidSessionTransition),
            None => {
                child.delegated_workspace = Some(canonical_workspace);
                child.revision += 1;
                Ok(child.clone())
            }
        }
    }

    pub fn mark_delegation_start_failed(
        &mut self,
        child_id: &SessionId,
        error: String,
    ) -> Result<AgentSession, SessionError> {
        if self.has_child_start_failure(child_id) {
            let child = self
                .session(child_id)
                .ok_or_else(|| SessionError::SessionNotFound(child_id.clone()))?;
            if child.status == SessionStatus::Archived {
                return Err(SessionError::InvalidSessionTransition);
            }
            return Ok(child);
        }
        let result = self.set_delegation_failure(child_id, error)?;
        let initial_turn_id = initial_delegated_turn_id(child_id);
        if self.turn(&initial_turn_id).is_none() {
            self.record_managed_child_result(child_id, &initial_turn_id)?;
        }
        Ok(result)
    }

    fn set_delegation_failure(
        &mut self,
        child_id: &SessionId,
        error: String,
    ) -> Result<AgentSession, SessionError> {
        let child = self
            .sessions
            .get_mut(child_id)
            .ok_or_else(|| SessionError::SessionNotFound(child_id.clone()))?;
        if child.parent_session_id.is_none() || child.status == SessionStatus::Archived {
            return Err(SessionError::InvalidSessionTransition);
        }
        child.last_error = Some(error);
        child.revision += 1;
        Ok(child.clone())
    }

    pub(super) fn require_child_turn_capacity(
        &self,
        child_id: &SessionId,
    ) -> Result<(), SessionError> {
        let child = self
            .sessions
            .get(child_id)
            .ok_or_else(|| SessionError::SessionNotFound(child_id.clone()))?;
        let parent_id = child
            .parent_session_id
            .as_ref()
            .ok_or(SessionError::InvalidSessionTransition)?;
        let parent = self
            .sessions
            .get(parent_id)
            .ok_or(SessionError::InvalidSessionTransition)?;
        if parent.status == SessionStatus::Archived
            || child.status == SessionStatus::Archived
            || child.delegated_workspace.is_none()
        {
            return Err(SessionError::InvalidSessionTransition.with_cause(delegation_rejection("The parent or child is not accepting a follow-up; wait for active work to settle")));
        }
        let occupied = self
            .children_of(parent_id)
            .iter()
            .filter(|candidate| candidate.id != *child_id)
            .filter(|candidate| {
                self.child_is_active(
                    candidate,
                    self.active_turn_for_session(&candidate.id).is_some(),
                    !self.turns_for_session(&candidate.id).is_empty(),
                )
            })
            .count();
        if occupied >= MAX_ACTIVE_SUBAGENTS_PER_PARENT {
            return Err(
                SessionError::InvalidSessionTransition.with_cause(delegation_rejection(
                    "The parent already has the maximum number of active subagents",
                )),
            );
        }
        Ok(())
    }

    pub fn admit_active_delegated_followup(
        &mut self,
        parent: &SessionId,
        source: &TurnId,
        child: &SessionId,
        invocation: &str,
        content: &str,
    ) -> Result<Option<DelegatedFactAdmission>, SessionError> {
        let message_invocation = format!("followup:{invocation}");
        let id = Self::delegated_message_id(parent, source, &message_invocation);
        if !self.delegated_facts.contains_key(&id) {
            let Some(active) = self.active_turn_for_session(child) else {
                return Ok(None);
            };
            if self
                .delegated_followup_receipt(parent, source, child, invocation, content)?
                .is_some()
            {
                return Ok(None);
            }
            self.child_for_parent(parent, child)?;
            self.require_child_turn_capacity(child)?;
            if active.status == AgentTurnStatus::Cancelling
                || self.queue_has_unresolved_steering(parent)
                || self.queue_has_unresolved_steering(child)
            {
                return Err(SessionError::InvalidSessionTransition.with_cause(
                    delegation_rejection(
                        "The parent or child has unresolved work; wait before following up",
                    ),
                ));
            }
        }
        self.record_delegated_message(parent, source, child, &message_invocation, content)
            .map(Some)
    }

    pub fn admit_delegated_followup(
        &mut self,
        parent_id: &SessionId,
        source_turn_id: &TurnId,
        child_id: &SessionId,
        invocation_id: &str,
        content: &str,
    ) -> Result<DelegationFollowupAdmission, SessionError> {
        if invocation_id.trim().is_empty() || content.trim().is_empty() {
            return Err(
                SessionError::InvalidSessionTransition.with_cause(delegation_rejection(
                    "Follow-up identity and content must be nonempty",
                )),
            );
        }
        let command_id = format!("delegation-followup:{invocation_id}");
        let payload = serde_json::json!({
            "parentSessionId": parent_id,
            "sourceTurnId": source_turn_id,
            "childSessionId": child_id,
            "content": content,
        })
        .to_string();
        let turn_id = TurnId::from(stable_id(&format!("followup:{command_id}")));
        if let Some(outcome) = self.existing_command(&command_id, &payload)? {
            return match outcome {
                SessionCommandOutcome::DelegatedFollowup {
                    session: snapshot,
                    source_turn_id: accepted_source,
                } if accepted_source == *source_turn_id => Ok(DelegationFollowupAdmission {
                    session: self
                        .sessions
                        .get(&snapshot.id)
                        .cloned()
                        .ok_or(SessionError::InvalidSessionTransition)?,
                    turn_id,
                    created: false,
                }),
                _ => Err(SessionError::DuplicateCommand(command_id)),
            };
        }
        let parent = self
            .sessions
            .get(parent_id)
            .ok_or_else(|| SessionError::SessionNotFound(parent_id.clone()))?;
        let source = self
            .turns
            .get(source_turn_id)
            .ok_or_else(|| SessionError::TurnNotFound(source_turn_id.clone()))?;
        let child = self.child_for_parent(parent_id, child_id)?;
        if parent.status == SessionStatus::Archived
            || parent.parent_session_id.is_some()
            || source.session_id != *parent_id
            || !matches!(
                source.status,
                AgentTurnStatus::Starting | AgentTurnStatus::Running
            )
            || child.status == SessionStatus::Archived
            || (self.turns_for_session(child_id).is_empty() && child.last_error.is_none())
            || self.message_queues.get(parent_id).is_some_and(|queue| {
                queue.messages.iter().any(|message| {
                    matches!(
                        message.state,
                        QueueMessageState::Dispatching
                            | QueueMessageState::Steering
                            | QueueMessageState::Uncertain
                    )
                })
            })
            || self.pending_delegated_followups.contains_key(child_id)
            || self.active_turn_for_session(child_id).is_some()
            || self.message_queues.get(child_id).is_some_and(|queue| {
                queue.messages.iter().any(|message| {
                    matches!(
                        message.state,
                        QueueMessageState::Pending
                            | QueueMessageState::Dispatching
                            | QueueMessageState::Steering
                            | QueueMessageState::Uncertain
                    )
                })
            })
        {
            return Err(SessionError::InvalidSessionTransition.with_cause(delegation_rejection("The parent or child is not accepting a follow-up; wait for active work to settle")));
        }
        let occupied = self
            .children_of(parent_id)
            .iter()
            .filter(|candidate| {
                self.child_is_active(
                    candidate,
                    self.active_turn_for_session(&candidate.id).is_some(),
                    !self.turns_for_session(&candidate.id).is_empty(),
                )
            })
            .count();
        if occupied >= MAX_ACTIVE_SUBAGENTS_PER_PARENT {
            return Err(
                SessionError::InvalidSessionTransition.with_cause(delegation_rejection(
                    "The parent already has the maximum number of active subagents",
                )),
            );
        }
        self.pending_delegated_followups
            .insert(child_id.clone(), turn_id.clone());
        self.record_command(
            command_id,
            &payload,
            SessionCommandOutcome::DelegatedFollowup {
                session: child.clone(),
                source_turn_id: source_turn_id.clone(),
            },
        );
        Ok(DelegationFollowupAdmission {
            session: child,
            turn_id,
            created: true,
        })
    }

    pub fn delegated_followup_receipt(
        &self,
        parent_id: &SessionId,
        source_turn_id: &TurnId,
        child_id: &SessionId,
        invocation_id: &str,
        content: &str,
    ) -> Result<Option<DelegationFollowupAdmission>, SessionError> {
        let command_id = format!("delegation-followup:{invocation_id}");
        let payload = serde_json::json!({
            "parentSessionId": parent_id,
            "sourceTurnId": source_turn_id,
            "childSessionId": child_id,
            "content": content,
        })
        .to_string();
        match self.existing_command(&command_id, &payload)? {
            Some(SessionCommandOutcome::DelegatedFollowup {
                session: snapshot,
                source_turn_id: accepted_source,
            }) if accepted_source == *source_turn_id => Ok(Some(DelegationFollowupAdmission {
                session: self
                    .sessions
                    .get(&snapshot.id)
                    .cloned()
                    .ok_or(SessionError::InvalidSessionTransition)?,
                turn_id: TurnId::from(stable_id(&format!("followup:{command_id}"))),
                created: false,
            })),
            Some(_) => Err(SessionError::DuplicateCommand(command_id)),
            None => Ok(None),
        }
    }

    pub fn release_delegated_followup(
        &mut self,
        child_id: &SessionId,
        turn_id: &TurnId,
        error: String,
    ) -> Result<(), SessionError> {
        if self.pending_delegated_followups.get(child_id) != Some(turn_id) {
            return Err(SessionError::InvalidSessionTransition);
        }
        self.pending_delegated_followups.remove(child_id);
        self.set_delegation_failure(child_id, error)?;
        self.record_managed_child_result(child_id, turn_id)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests;

fn delegation_rejection(message: &str) -> crate::error::ErrorInput {
    crate::error::ErrorInput::source(crate::error::OperationRejection {
        message: message.into(),
        data: None,
        source: None,
    })
}
