use super::*;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DelegatedFactKind {
    Message {
        delivery_digest: String,
    },
    StopRequested {
        target_turn_id: Option<TurnId>,
    },
    Result {
        parent_turn_id: TurnId,
        child_turn_id: TurnId,
        status: Option<AgentTurnStatus>,
        error: Option<String>,
        delivery_digest: Option<String>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DelegatedFact {
    pub id: String,
    pub source_session_id: SessionId,
    pub source_turn_id: TurnId,
    pub target_session_id: SessionId,
    pub sequence: u64,
    pub kind: DelegatedFactKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ParentDeliveryState {
    Pending,
    Uncertain,
    Settled,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PendingParentDelivery {
    pub continuation_turn_id: TurnId,
    pub result_fact_id: String,
    pub content: Option<String>,
    pub claimed_by_turn_id: Option<TurnId>,
    pub state: ParentDeliveryState,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PendingDelegatedMessage {
    pub fact_id: String,
    pub content: Option<String>,
    pub claimed_by_turn_id: Option<TurnId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DelegatedFactAdmission {
    pub fact: DelegatedFact,
    pub created: bool,
}

impl SessionStore {
    pub fn delegated_fact(&self, id: &str) -> Option<DelegatedFact> {
        self.delegated_facts.get(id).cloned()
    }

    pub fn pending_delegated_message(&self, id: &str) -> Option<PendingDelegatedMessage> {
        self.pending_delegated_messages.get(id).cloned()
    }

    pub fn delegated_facts_for_target(&self, target: &SessionId) -> Vec<DelegatedFact> {
        self.delegated_facts
            .values()
            .filter(|fact| &fact.target_session_id == target)
            .cloned()
            .collect()
    }

    pub fn delegated_facts_from_source(&self, source: &SessionId) -> Vec<DelegatedFact> {
        self.delegated_facts
            .values()
            .filter(|fact| &fact.source_session_id == source)
            .cloned()
            .collect()
    }

    fn insert_delegated_fact(
        &mut self,
        mut fact: DelegatedFact,
        anchor_kind: SessionAnchorKind,
    ) -> Result<DelegatedFactAdmission, SessionError> {
        if let Some(prior) = self.delegated_facts.get(&fact.id) {
            return if prior.source_session_id == fact.source_session_id
                && prior.source_turn_id == fact.source_turn_id
                && prior.target_session_id == fact.target_session_id
                && prior.kind == fact.kind
            {
                Ok(DelegatedFactAdmission {
                    fact: prior.clone(),
                    created: false,
                })
            } else {
                Err(SessionError::EventPayloadMismatch(fact.id))
            };
        }
        let anchor = self.append_anchor(SessionAnchor {
            event_id: fact.id.clone(),
            session_id: fact.target_session_id.clone(),
            sequence: 0,
            turn_id: Some(fact.source_turn_id.clone()),
            kind: anchor_kind,
            source: Some(SessionMessageSource::Delegated),
            provider_turn_id: None,
            interrupted: false,
            replaces_event_id: None,
            active: true,
        })?;
        fact.sequence = anchor.sequence;
        self.delegated_facts.insert(fact.id.clone(), fact.clone());
        Ok(DelegatedFactAdmission {
            fact,
            created: true,
        })
    }

    pub fn delegated_message_id(
        source: &SessionId,
        source_turn: &TurnId,
        invocation_id: &str,
    ) -> String {
        format!(
            "delegation-message:{}:{}:{invocation_id}",
            source.as_str(),
            source_turn.as_str()
        )
    }

    pub fn record_delegated_message(
        &mut self,
        source: &SessionId,
        source_turn: &TurnId,
        target: &SessionId,
        invocation_id: &str,
        text: &str,
    ) -> Result<DelegatedFactAdmission, SessionError> {
        if invocation_id.trim().is_empty() || text.trim().is_empty() || text.len() > 20_000 {
            return Err(SessionError::InvalidSessionTransition.with_cause(delegated_fact_rejection("A message requires nonempty content, a direct parent/child target, and an active source Turn")));
        }
        let source_session = self
            .session(source)
            .ok_or_else(|| SessionError::SessionNotFound(source.clone()))?;
        let target_session = self
            .session(target)
            .ok_or_else(|| SessionError::SessionNotFound(target.clone()))?;
        let direct = source_session.parent_session_id.as_ref() == Some(target)
            || target_session.parent_session_id.as_ref() == Some(source);
        if !direct
            || !self
                .turn(source_turn)
                .is_some_and(|turn| &turn.session_id == source && !turn.status.is_terminal())
        {
            return Err(SessionError::InvalidSessionTransition.with_cause(delegated_fact_rejection("A message requires nonempty content, a direct parent/child target, and an active source Turn")));
        }
        let fact = self.insert_delegated_fact(
            DelegatedFact {
                id: Self::delegated_message_id(source, source_turn, invocation_id),
                source_session_id: source.clone(),
                source_turn_id: source_turn.clone(),
                target_session_id: target.clone(),
                sequence: 0,
                kind: DelegatedFactKind::Message {
                    delivery_digest: format!("sha256:{:x}", Sha256::digest(text.as_bytes())),
                },
            },
            SessionAnchorKind::DelegatedMessage,
        )?;
        if fact.created {
            self.pending_delegated_messages.insert(
                fact.fact.id.clone(),
                PendingDelegatedMessage {
                    fact_id: fact.fact.id.clone(),
                    content: Some(text.into()),
                    claimed_by_turn_id: None,
                },
            );
        }
        Ok(fact)
    }

    pub fn record_delegated_stop_boundary(
        &mut self,
        target: &SessionId,
    ) -> Result<(), SessionError> {
        let latest = self
            .delegated_facts
            .values()
            .filter(|fact| {
                &fact.target_session_id == target
                    && matches!(fact.kind, DelegatedFactKind::Message { .. })
            })
            .max_by_key(|fact| fact.sequence);
        let Some(latest) = latest else {
            return Ok(());
        };
        if self
            .last_delegated_stop(target)
            .is_some_and(|stop| latest.sequence <= stop)
        {
            return Ok(());
        }
        self.append_anchor(SessionAnchor {
            event_id: format!("delegated-stop-boundary:{}:{}", target.as_str(), latest.id),
            session_id: target.clone(),
            sequence: 0,
            turn_id: None,
            kind: SessionAnchorKind::DelegatedStop,
            source: None,
            provider_turn_id: None,
            interrupted: false,
            replaces_event_id: None,
            active: true,
        })?;
        Ok(())
    }

    fn last_delegated_stop(&self, target: &SessionId) -> Option<u64> {
        self.anchors
            .get(target)?
            .iter()
            .rev()
            .find(|anchor| anchor.kind == SessionAnchorKind::DelegatedStop)
            .map(|anchor| anchor.sequence)
    }

    fn receivable_message(
        &self,
        fact: &DelegatedFact,
        target: &SessionId,
        turn: &TurnId,
        stop: Option<u64>,
    ) -> Option<&PendingDelegatedMessage> {
        if &fact.target_session_id != target
            || stop.is_some_and(|sequence| fact.sequence <= sequence)
            || !matches!(fact.kind, DelegatedFactKind::Message { .. })
        {
            return None;
        }
        let message = self.pending_delegated_messages.get(&fact.id)?;
        if message.content.is_none()
            || message
                .claimed_by_turn_id
                .as_ref()
                .is_some_and(|bound| bound != turn)
        {
            return None;
        }
        let receipt = self.message_queues.get(target).and_then(|queue| {
            queue
                .messages
                .iter()
                .find(|entry| entry.turn_id.as_str() == fact.id)
        });
        if receipt.is_some_and(|receipt| {
            receipt.state != QueueMessageState::Removed || message.claimed_by_turn_id.is_some()
        }) {
            return None;
        }
        Some(message)
    }

    pub fn pending_delegated_messages_for_turn(
        &self,
        target: &SessionId,
        target_turn: &TurnId,
    ) -> Vec<PendingDelegatedMessage> {
        if !self
            .turn(target_turn)
            .is_some_and(|turn| &turn.session_id == target && !turn.status.is_terminal())
        {
            return Vec::new();
        }
        let stop = self.last_delegated_stop(target);
        self.delegated_facts
            .values()
            .filter_map(|fact| self.receivable_message(fact, target, target_turn, stop))
            .cloned()
            .collect()
    }

    pub fn claim_delegated_message_ids(
        &mut self,
        target: &SessionId,
        target_turn: &TurnId,
        ids: &[String],
    ) -> Result<Vec<PendingDelegatedMessage>, SessionError> {
        if !self
            .turn(target_turn)
            .is_some_and(|turn| &turn.session_id == target && !turn.status.is_terminal())
        {
            return Err(SessionError::InvalidSessionTransition);
        }
        if ids.iter().collect::<BTreeSet<_>>().len() != ids.len() {
            return Err(SessionError::InvalidSessionTransition);
        }
        let stop = self.last_delegated_stop(target);
        let mut claimed = Vec::new();
        for id in ids {
            self.delegated_facts
                .get(id)
                .and_then(|fact| self.receivable_message(fact, target, target_turn, stop))
                .ok_or(SessionError::InvalidSessionTransition)?;
        }
        for id in ids {
            let message = self
                .pending_delegated_messages
                .get_mut(id)
                .expect("validated");
            message.claimed_by_turn_id = Some(target_turn.clone());
            claimed.push(message.clone());
        }
        Ok(claimed)
    }

    pub fn record_delegated_stop(
        &mut self,
        parent: &SessionId,
        source_turn: &TurnId,
        child: &SessionId,
        invocation_id: &str,
        target_turn: Option<TurnId>,
    ) -> Result<DelegatedFactAdmission, SessionError> {
        if invocation_id.trim().is_empty()
            || self.child_for_parent(parent, child).is_err()
            || !self
                .turn(source_turn)
                .is_some_and(|turn| &turn.session_id == parent && !turn.status.is_terminal())
            || target_turn
                .as_ref()
                .is_some_and(|id| self.turn(id).is_some_and(|turn| &turn.session_id != child))
        {
            return Err(SessionError::InvalidSessionTransition.with_cause(
                delegated_fact_rejection(
                    "Stop requires a bound child and the parent active source Turn",
                ),
            ));
        }
        self.insert_delegated_fact(
            DelegatedFact {
                id: format!(
                    "delegation-stop:{}:{}:{invocation_id}",
                    parent.as_str(),
                    source_turn.as_str()
                ),
                source_session_id: parent.clone(),
                source_turn_id: source_turn.clone(),
                target_session_id: child.clone(),
                sequence: 0,
                kind: DelegatedFactKind::StopRequested {
                    target_turn_id: target_turn,
                },
            },
            SessionAnchorKind::DelegatedStop,
        )
    }

    pub fn record_delegated_result(
        &mut self,
        parent: &SessionId,
        parent_turn: &TurnId,
        child: &SessionId,
        child_turn: &TurnId,
        delivery_prompt: &str,
    ) -> Result<DelegatedFactAdmission, SessionError> {
        self.child_for_parent(parent, child)?;
        if !self
            .turn(parent_turn)
            .is_some_and(|turn| &turn.session_id == parent)
        {
            return Err(SessionError::InvalidSessionTransition);
        }
        let child_result = self.turn(child_turn);
        if child_result
            .as_ref()
            .is_some_and(|turn| &turn.session_id != child || !turn.status.is_terminal())
            || (child_result.is_none()
                && self
                    .session(child)
                    .is_none_or(|session| session.last_error.is_none()))
        {
            return Err(SessionError::InvalidSessionTransition);
        }
        let digest = (!delivery_prompt.is_empty())
            .then(|| format!("sha256:{:x}", Sha256::digest(delivery_prompt.as_bytes())));
        let fact_id = format!("delegation-result:{}", child_turn.as_str());
        let continuation = TurnId::from(format!("subagent-result:{}", child_turn.as_str()));
        if let Some(prior) = self.delegated_facts.get(&fact_id).cloned() {
            let DelegatedFactKind::Result {
                parent_turn_id,
                child_turn_id,
                status,
                error,
                delivery_digest,
            } = &prior.kind
            else {
                return Err(SessionError::EventPayloadMismatch(fact_id));
            };
            if parent_turn_id != parent_turn
                || child_turn_id != child_turn
                || &prior.source_session_id != child
                || &prior.target_session_id != parent
                || *status != child_result.as_ref().map(|turn| turn.status)
                || child_result
                    .as_ref()
                    .is_some_and(|turn| turn.error.is_some() && *error != turn.error)
                || (delivery_digest.is_some() && digest.is_some() && *delivery_digest != digest)
            {
                return Err(SessionError::EventPayloadMismatch(fact_id));
            }
            if delivery_digest.is_none() && digest.is_some() {
                let mut updated = prior.clone();
                if let DelegatedFactKind::Result {
                    delivery_digest, ..
                } = &mut updated.kind
                {
                    *delivery_digest = digest;
                }
                self.delegated_facts
                    .insert(fact_id.clone(), updated.clone());
                self.pending_parent_deliveries.insert(
                    continuation.clone(),
                    PendingParentDelivery {
                        continuation_turn_id: continuation,
                        result_fact_id: fact_id,
                        content: Some(delivery_prompt.into()),
                        claimed_by_turn_id: None,
                        state: ParentDeliveryState::Pending,
                    },
                );
                return Ok(DelegatedFactAdmission {
                    fact: updated,
                    created: true,
                });
            }
            return Ok(DelegatedFactAdmission {
                fact: prior,
                created: false,
            });
        }
        let result_error = child_result
            .as_ref()
            .and_then(|turn| turn.error.clone())
            .or_else(|| self.session(child).and_then(|session| session.last_error));
        let fact = self.insert_delegated_fact(
            DelegatedFact {
                id: fact_id.clone(),
                source_session_id: child.clone(),
                source_turn_id: child_turn.clone(),
                target_session_id: parent.clone(),
                sequence: 0,
                kind: DelegatedFactKind::Result {
                    parent_turn_id: parent_turn.clone(),
                    child_turn_id: child_turn.clone(),
                    status: child_result.as_ref().map(|turn| turn.status),
                    error: result_error,
                    delivery_digest: digest,
                },
            },
            SessionAnchorKind::DelegatedResult,
        )?;
        if fact.created {
            self.pending_parent_deliveries.insert(
                continuation.clone(),
                PendingParentDelivery {
                    continuation_turn_id: continuation,
                    result_fact_id: fact_id,
                    content: (!delivery_prompt.is_empty()).then(|| delivery_prompt.into()),
                    claimed_by_turn_id: None,
                    state: ParentDeliveryState::Pending,
                },
            );
        }
        Ok(fact)
    }

    pub fn parent_delivery(&self, continuation: &TurnId) -> Option<PendingParentDelivery> {
        self.pending_parent_deliveries.get(continuation).cloned()
    }

    pub fn pending_parent_deliveries_for_turn(
        &self,
        parent: &SessionId,
        target_turn: &TurnId,
    ) -> Vec<PendingParentDelivery> {
        if !self
            .turn(target_turn)
            .is_some_and(|turn| &turn.session_id == parent && !turn.status.is_terminal())
        {
            return Vec::new();
        }
        self.pending_parent_deliveries
            .values()
            .filter(|delivery| {
                delivery.content.is_some()
                    && delivery.state == ParentDeliveryState::Pending
                    && (delivery.claimed_by_turn_id.is_none()
                        || delivery.claimed_by_turn_id.as_ref() == Some(target_turn))
                    && self
                        .delegated_facts
                        .get(&delivery.result_fact_id)
                        .is_some_and(|fact| &fact.target_session_id == parent)
            })
            .cloned()
            .collect()
    }

    pub fn undelivered_parent_results(&self, parent: &SessionId) -> Vec<PendingParentDelivery> {
        self.pending_parent_deliveries
            .values()
            .filter(|delivery| {
                delivery.content.is_some()
                    && delivery.state == ParentDeliveryState::Pending
                    && self
                        .delegated_facts
                        .get(&delivery.result_fact_id)
                        .is_some_and(|fact| &fact.target_session_id == parent)
            })
            .cloned()
            .collect()
    }

    pub fn claim_parent_delivery_ids(
        &mut self,
        parent: &SessionId,
        target_turn: &TurnId,
        ids: &[String],
    ) -> Result<Vec<PendingParentDelivery>, SessionError> {
        if !self
            .turn(target_turn)
            .is_some_and(|turn| &turn.session_id == parent && !turn.status.is_terminal())
            || ids.iter().collect::<BTreeSet<_>>().len() != ids.len()
        {
            return Err(SessionError::InvalidSessionTransition);
        }
        for id in ids {
            let delivery = self
                .pending_parent_deliveries
                .values()
                .find(|delivery| &delivery.result_fact_id == id)
                .ok_or(SessionError::InvalidSessionTransition)?;
            if delivery.content.is_none()
                || delivery.state != ParentDeliveryState::Pending
                || delivery
                    .claimed_by_turn_id
                    .as_ref()
                    .is_some_and(|claimed| claimed != target_turn)
                || !self
                    .delegated_facts
                    .get(id)
                    .is_some_and(|fact| &fact.target_session_id == parent)
            {
                return Err(SessionError::InvalidSessionTransition);
            }
        }
        let mut claimed = Vec::new();
        for id in ids {
            let delivery = self
                .pending_parent_deliveries
                .values_mut()
                .find(|delivery| &delivery.result_fact_id == id)
                .expect("validated");
            delivery.claimed_by_turn_id = Some(target_turn.clone());
            claimed.push(delivery.clone());
        }
        Ok(claimed)
    }
}

fn delegated_fact_rejection(message: &str) -> crate::error::ErrorInput {
    crate::error::ErrorInput::source(crate::error::OperationRejection {
        message: message.into(),
        data: None,
        source: None,
    })
}
