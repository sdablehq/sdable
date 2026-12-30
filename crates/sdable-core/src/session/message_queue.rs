use super::*;
use crate::error::ErrorInput;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QueuedMessageInput {
    #[serde(default)]
    pub intent_snapshot: Option<IntentPromptSnapshot>,
    pub model: String,
    pub reasoning_effort: Option<String>,
    pub service_tier: Option<String>,
    pub content: String,
    pub images: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub image_offsets: Vec<usize>,
    pub output_locale: String,
    pub permission_mode: String,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum QueueMessageState {
    Pending,
    Suspended,
    Dispatching,
    Dispatched,
    Removed,
    Steering,
    Uncertain,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QueuedMessage {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub structured: Option<StructuredInput>,
    pub turn_id: TurnId,
    #[serde(default, skip_deserializing, skip_serializing_if = "Option::is_none")]
    pub transcript_sequence: Option<u64>,
    pub input: QueuedMessageInput,
    pub original_input: QueuedMessageInput,
    #[serde(default)]
    pub original_input_digest: String,
    pub revision: u64,
    pub state: QueueMessageState,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum QueuePauseReason {
    Interrupted,
    Failed,
    Recovered,
    TurnEnded,
    Uncertain,
}
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MessageQueue {
    /// Keyed by the original queued input. Queue ownership is independent of delivery.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub prompt_delivery: BTreeMap<TurnId, PromptDelivery>,
    pub paused: bool,
    #[serde(default)]
    pub pause_reason: Option<QueuePauseReason>,
    pub error: Option<String>,
    pub messages: Vec<QueuedMessage>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PromptDelivery {
    NotSent,
    Admitted,
    Accepted,
    Rejected,
    Unknown,
}

impl MessageQueue {
    pub(super) fn observe_prompt(&mut self, id: &TurnId, delivery: PromptDelivery) {
        if !self
            .messages
            .iter()
            .any(|m| &m.turn_id == id && m.state == QueueMessageState::Dispatched)
        {
            return;
        }
        if matches!(
            self.prompt_delivery.get(id),
            None | Some(PromptDelivery::Admitted | PromptDelivery::Unknown)
        ) {
            self.prompt_delivery.insert(id.clone(), delivery);
        }
    }

    pub(super) fn suspend_unadmitted(&mut self) {
        for message in &mut self.messages {
            if matches!(
                message.state,
                QueueMessageState::Pending | QueueMessageState::Dispatching
            ) {
                message.state = QueueMessageState::Suspended;
                message.revision += 1;
            }
        }
    }
}
impl QueuedMessage {
    pub fn matches_original_input(&self, input: &QueuedMessageInput) -> Result<bool, ErrorInput> {
        Ok(self.original_input_digest == SessionStore::queued_input_digest(input)?)
    }
}

impl SessionStore {
    pub(super) fn queued_input_digest(input: &QueuedMessageInput) -> Result<String, ErrorInput> {
        let mut normalized = input.clone();
        let legacy = vec![utf16_len(&normalized.content); normalized.images.len()];
        if normalized.image_offsets == legacy {
            normalized.image_offsets.clear();
        }
        serde_json::to_string(&normalized)
            .map(|json| stable_id(&json.replace(",\"subagentModelPreference\":null", "")))
            .map_err(ErrorInput::from)
    }

    pub(super) fn scrub_terminal_queue_input(&mut self, turn_id: &TurnId) {
        for queue in self.message_queues.values_mut() {
            if let Some(message) = queue
                .messages
                .iter_mut()
                .find(|message| &message.turn_id == turn_id)
            {
                if message.original_input_digest.is_empty() {
                    if let Ok(digest) = Self::queued_input_digest(&message.original_input) {
                        message.original_input_digest = digest;
                    }
                }
                message.input.content.clear();
                message.input.images.clear();
                message.input.image_offsets.clear();
                message.original_input.content.clear();
                message.original_input.images.clear();
                message.original_input.image_offsets.clear();
            }
        }
    }
    pub fn message_queue(&self, id: &SessionId) -> Result<MessageQueue, String> {
        self.session(id).ok_or("Session is missing")?;
        let mut queue = self.message_queues.get(id).cloned().unwrap_or_default();
        let sequences = self
            .anchors_for_session(id)
            .into_iter()
            .map(|event| (event.event_id, event.sequence))
            .collect::<std::collections::HashMap<_, _>>();
        for message in &mut queue.messages {
            message.transcript_sequence = sequences
                .get(&queue_transcript_anchor_id(&message.turn_id))
                .copied();
        }
        Ok(queue)
    }
    pub fn queue_has_unresolved_steering(&self, id: &SessionId) -> bool {
        self.message_queues.get(id).is_some_and(|queue| {
            queue.messages.iter().any(|message| {
                matches!(
                    message.state,
                    QueueMessageState::Steering | QueueMessageState::Uncertain
                )
            })
        })
    }

    pub(super) fn editable_queue_owner(&self, id: &SessionId) -> Result<(), String> {
        let owner = self.session(id).ok_or("Session is missing")?;
        if owner.is_legacy() || owner.status == SessionStatus::Archived {
            return Err("Session is not available for messages".into());
        }
        Ok(())
    }
    pub fn queued_message(&self, id: &SessionId, turn: &TurnId) -> Option<&QueuedMessage> {
        self.message_queues
            .get(id)?
            .messages
            .iter()
            .find(|message| &message.turn_id == turn)
    }

    pub fn enqueue_message(
        &mut self,
        id: &SessionId,
        turn_id: TurnId,
        input: QueuedMessageInput,
    ) -> Result<(), ErrorInput> {
        self.enqueue_with_blocks(id, turn_id, input, None)
    }

    pub fn enqueue_with_blocks(
        &mut self,
        id: &SessionId,
        turn_id: TurnId,
        input: QueuedMessageInput,
        structured: Option<StructuredInput>,
    ) -> Result<(), ErrorInput> {
        if let Some(blocks) = &structured {
            if !self.session(id).is_some_and(|s| s.can_explore()) {
                return Err("This session cannot receive experiment annotations".into());
            }
            blocks.validate(&input.content)?;
        }
        if self
            .session(id)
            .and_then(|session| session.trigger.map(AgentTrigger::intent))
            == Some(AgentIntent::Review)
        {
            return Err("Review Sessions only accept Host-controlled review turns".into());
        }
        self.enqueue_message_inner(id, turn_id, input, structured)
    }

    pub fn enqueue_review_continuation(
        &mut self,
        id: &SessionId,
        turn_id: TurnId,
        input: QueuedMessageInput,
    ) -> Result<(), ErrorInput> {
        if self.session(id).and_then(|s| s.trigger) != Some(AgentTrigger::EvidenceReview) {
            return Err("Continuation requires an independent reviewer".into());
        }
        self.enqueue_message_inner(id, turn_id, input, None)
    }

    fn enqueue_message_inner(
        &mut self,
        id: &SessionId,
        turn_id: TurnId,
        input: QueuedMessageInput,
        structured: Option<StructuredInput>,
    ) -> Result<(), ErrorInput> {
        self.editable_queue_owner(id).map_err(ErrorInput::message)?;
        if input
            .intent_snapshot
            .as_ref()
            .map(|snapshot| snapshot.intent)
            != self
                .session(id)
                .and_then(|session| session.trigger.map(AgentTrigger::intent))
        {
            return Err("Queued activity does not match its Session".into());
        }
        if input.content.trim().is_empty() && input.images.is_empty() {
            return Err("Message is empty".into());
        }
        if input.content.len() > 64 * 1024 || input.model.is_empty() {
            return Err("Invalid message input".into());
        }
        if !validate_image_offsets(&input.content, input.images.len(), &input.image_offsets) {
            return Err("Invalid message image positions".into());
        }
        for (owner, queue) in &self.message_queues {
            if let Some(existing) = queue
                .messages
                .iter()
                .find(|message| message.turn_id == turn_id)
            {
                return if owner == id
                    && existing.structured == structured
                    && existing.matches_original_input(&input)?
                {
                    Ok(())
                } else {
                    Err("Message identity already belongs to different input".into())
                };
            }
        }
        if self.turn(&turn_id).is_some() {
            return Err("Turn identity already exists".into());
        }
        let queue = self.message_queues.entry(id.clone()).or_default();
        if !self
            .turns
            .values()
            .any(|turn| &turn.session_id == id && turn.status == AgentTurnStatus::Cancelling)
            && !queue.messages.iter().any(|message| {
                matches!(
                    message.state,
                    QueueMessageState::Pending
                        | QueueMessageState::Dispatching
                        | QueueMessageState::Steering
                        | QueueMessageState::Uncertain
                )
            })
        {
            queue.paused = false;
            queue.pause_reason = None;
            queue.error = None;
        }
        let publish = !queue.messages.iter().any(|message| {
            matches!(
                message.state,
                QueueMessageState::Pending
                    | QueueMessageState::Dispatching
                    | QueueMessageState::Steering
                    | QueueMessageState::Uncertain
            )
        }) && !self
            .turns
            .values()
            .any(|turn| &turn.session_id == id && !turn.status.is_terminal());
        let original_input_digest = Self::queued_input_digest(&input)?;
        queue.messages.push(QueuedMessage {
            structured,
            turn_id: turn_id.clone(),
            transcript_sequence: None,
            original_input: input.clone(),
            original_input_digest,
            input,
            revision: 0,
            state: QueueMessageState::Pending,
        });
        if publish {
            self.publish_queued_message(id, &turn_id)?;
        }
        Ok(())
    }
    pub fn queued_message_source(&self, id: &SessionId, turn_id: &TurnId) -> SessionMessageSource {
        if self
            .delegated_facts
            .get(turn_id.as_str())
            .is_some_and(|fact| &fact.target_session_id == id)
        {
            return SessionMessageSource::Delegated;
        }
        if self
            .interaction_continuation_for_turn(id, turn_id)
            .is_some()
        {
            SessionMessageSource::Sdable
        } else {
            SessionMessageSource::Composer
        }
    }

    pub(super) fn publish_queued_message(
        &mut self,
        id: &SessionId,
        turn_id: &TurnId,
    ) -> Result<u64, ErrorInput> {
        let event_id = queue_transcript_anchor_id(turn_id);
        if let Some(anchor) = self.anchor(id, &event_id) {
            return Ok(anchor.sequence);
        }
        let content = self
            .message_queues
            .get(id)
            .and_then(|queue| {
                queue
                    .messages
                    .iter()
                    .find(|message| &message.turn_id == turn_id)
            })
            .ok_or("Message is missing")?
            .input
            .content
            .clone();
        let anchor = self
            .admit_human_anchor(
                id,
                turn_id,
                &event_id,
                SessionAnchorKind::UserMessage,
                self.queued_message_source(id, turn_id),
                &content,
            )
            .map_err(ErrorInput::from)?;
        let sequence = anchor.sequence;
        Ok(sequence)
    }
    pub fn revise_queued_message(
        &mut self,
        id: &SessionId,
        turn_id: &TurnId,
        revision: u64,
        content: Option<String>,
    ) -> Result<(), String> {
        let image_offsets = content.as_ref().map(|content| {
            let images = self
                .message_queues
                .get(id)
                .and_then(|queue| {
                    queue
                        .messages
                        .iter()
                        .find(|message| &message.turn_id == turn_id)
                })
                .map_or(0, |message| message.input.images.len());
            vec![utf16_len(content); images]
        });
        self.revise_queued_message_with_image_offsets(id, turn_id, revision, content, image_offsets)
    }
    pub fn revise_queued_message_with_image_offsets(
        &mut self,
        id: &SessionId,
        turn_id: &TurnId,
        revision: u64,
        content: Option<String>,
        image_offsets: Option<Vec<usize>>,
    ) -> Result<(), String> {
        self.editable_queue_owner(id)?;
        if content.is_some()
            && self
                .anchor(id, &queue_transcript_anchor_id(turn_id))
                .is_some()
        {
            return Err("Message is already in the Transcript; refresh before editing".into());
        }
        let message = self
            .message_queues
            .get_mut(id)
            .and_then(|queue| {
                queue
                    .messages
                    .iter_mut()
                    .find(|message| &message.turn_id == turn_id)
            })
            .ok_or("Message is missing")?;
        if message.revision != revision
            || !(matches!(
                message.state,
                QueueMessageState::Pending | QueueMessageState::Suspended
            ) || (message.state == QueueMessageState::Uncertain && content.is_none()))
        {
            return Err("Message changed or dispatch started; refresh before editing".into());
        }
        if let Some(content) = content {
            if message.structured.is_some()
                || content.len() > 64 * 1024
                || (content.trim().is_empty() && message.input.images.is_empty())
            {
                return Err("Invalid message input".into());
            }
            let image_offsets = image_offsets.unwrap_or_default();
            if !validate_image_offsets(&content, message.input.images.len(), &image_offsets) {
                return Err("Invalid message image positions".into());
            }
            message.input.content = content;
            message.input.image_offsets = image_offsets;
        } else {
            message.state = QueueMessageState::Removed;
            message.structured = None;
            message.input.content.clear();
            message.input.images.clear();
            message.input.image_offsets.clear();
            message.original_input.content.clear();
            message.original_input.images.clear();
            message.original_input.image_offsets.clear();
        }
        message.revision += 1;
        Ok(())
    }
    pub fn pause_message_queue(&mut self, id: &SessionId, error: Option<String>) {
        let queue = self.message_queues.entry(id.clone()).or_default();
        queue.suspend_unadmitted();
        queue.paused = true;
        queue.pause_reason = Some(QueuePauseReason::Interrupted);
        queue.error = error;
        let held: Vec<_> = queue
            .messages
            .iter()
            .filter(|message| message.state == QueueMessageState::Suspended)
            .map(|message| message.turn_id.clone())
            .collect();
        for turn in held {
            self.record_unadmitted_continuation(
                id,
                &turn,
                "Continuation stopped before admission; explicitly retry this intent",
            );
        }
    }
    pub fn pause_queue_admission_failure(
        &mut self,
        id: &SessionId,
        turn: &TurnId,
        error: String,
    ) -> bool {
        let queue = self.message_queues.entry(id.clone()).or_default();
        if !queue
            .messages
            .iter()
            .any(|message| &message.turn_id == turn && message.state == QueueMessageState::Pending)
        {
            return false;
        }
        queue.suspend_unadmitted();
        queue.paused = true;
        queue.pause_reason = Some(QueuePauseReason::Failed);
        queue.error = Some(error.clone());
        let held: Vec<_> = queue
            .messages
            .iter()
            .filter(|message| message.state == QueueMessageState::Suspended)
            .map(|message| message.turn_id.clone())
            .collect();
        for held_turn in held {
            self.record_unadmitted_continuation(id, &held_turn, &error);
        }
        true
    }
    pub fn record_queue_admission_retry(
        &mut self,
        id: &SessionId,
        turn: &TurnId,
        error: String,
    ) -> bool {
        let Some(queue) = self.message_queues.get_mut(id) else {
            return false;
        };
        if !queue
            .messages
            .iter()
            .any(|message| &message.turn_id == turn && message.state == QueueMessageState::Pending)
        {
            return false;
        }
        queue.error = Some(error);
        true
    }
    pub fn mark_queue_dispatch_uncertain(
        &mut self,
        id: &SessionId,
        turn: &TurnId,
        error: String,
    ) -> bool {
        if self.turn(turn).is_some() {
            return false;
        }
        let Some(queue) = self.message_queues.get_mut(id) else {
            return false;
        };
        let Some(message) = queue.messages.iter_mut().find(|message| {
            &message.turn_id == turn && message.state == QueueMessageState::Dispatching
        }) else {
            return false;
        };
        message.state = QueueMessageState::Uncertain;
        message.revision += 1;
        queue.suspend_unadmitted();
        queue.paused = true;
        queue.pause_reason = Some(QueuePauseReason::Uncertain);
        queue.error = Some(error.clone());
        self.record_unadmitted_continuation(id, turn, &error);
        true
    }
    fn record_unadmitted_continuation(&mut self, source: &SessionId, turn: &TurnId, reason: &str) {
        if self
            .interaction_continuation_for_turn(source, turn)
            .and_then(|item| item.continuation)
            .is_some_and(|intent| intent.error.is_none())
        {
            let failure = crate::error::ErrorScope::named("enqueue_session_message").capture(
                SessionError::InvalidSessionTransition.with_cause(ErrorInput::message(reason)),
            );
            let envelope = serde_json::json!({"code":failure.code.get(),"data":failure.diagnostic_data(),"message":failure.technical_detail});
            self.record_interaction_dispatch_error(source, turn, Some(envelope));
        }
    }
    pub fn resume_message_queue(&mut self, id: &SessionId) -> Result<(), ErrorInput> {
        self.editable_queue_owner(id).map_err(ErrorInput::message)?;
        let queue = self.message_queues.entry(id.clone()).or_default();
        if queue.messages.iter().any(|message| {
            matches!(
                message.state,
                QueueMessageState::Steering | QueueMessageState::Uncertain
            )
        }) {
            return Err("Resolve uncertain steering input before resuming".into());
        }
        for message in &mut queue.messages {
            if message.state == QueueMessageState::Suspended {
                message.state = QueueMessageState::Pending;
                message.revision += 1;
            }
        }
        queue.paused = false;
        queue.pause_reason = None;
        queue.error = None;
        Ok(())
    }
    pub fn settle_unknown_delivery(&mut self, id: &SessionId) -> Result<bool, ErrorInput> {
        self.editable_queue_owner(id).map_err(ErrorInput::message)?;
        if self
            .turns
            .values()
            .any(|turn| &turn.session_id == id && !turn.status.is_terminal())
        {
            return Err(ErrorInput::from(
                SessionError::ActiveTurnExists(id.clone())
                    .with_cause("The original execution has not durably settled"),
            ));
        }
        let Some(queue) = self.message_queues.get_mut(id) else {
            return Ok(false);
        };
        if queue.messages.iter().any(|message| {
            matches!(
                message.state,
                QueueMessageState::Pending
                    | QueueMessageState::Dispatching
                    | QueueMessageState::Steering
                    | QueueMessageState::Uncertain
            )
        }) {
            return Err(ErrorInput::message(
                "A queued delivery still has unresolved responsibility; retry after it settles",
            ));
        }
        if !queue.paused {
            return Ok(false);
        }
        queue.paused = false;
        Ok(true)
    }

    pub fn retry_queued_message(
        &mut self,
        id: &SessionId,
        turn_id: &TurnId,
    ) -> Result<(), ErrorInput> {
        let invalid = |detail: &str| {
            ErrorInput::from(
                SessionError::InvalidSessionTransition.with_cause(ErrorInput::message(detail)),
            )
        };
        let owner = self
            .session(id)
            .ok_or_else(|| SessionError::SessionNotFound(id.clone()))?;
        if owner.is_legacy() || owner.status == SessionStatus::Archived {
            return Err(invalid("Session is unavailable for continuation"));
        }
        if self.turn(turn_id).is_some() {
            return Err(invalid("This queued intent already has an admitted Turn"));
        }
        let source = self.queued_message_source(id, turn_id);
        let queue = self
            .message_queues
            .get_mut(id)
            .ok_or_else(|| invalid("Queue is unavailable"))?;
        if queue.messages.iter().any(|message| {
            matches!(
                message.state,
                QueueMessageState::Dispatching
                    | QueueMessageState::Steering
                    | QueueMessageState::Uncertain
            )
        }) {
            return Err(SessionError::ActiveTurnExists(id.clone())
                .with_cause("Resolve in-flight admission before retrying")
                .into());
        }
        let message = queue
            .messages
            .iter_mut()
            .find(|message| &message.turn_id == turn_id)
            .ok_or_else(|| {
                SessionError::TurnNotFound(turn_id.clone())
                    .with_cause("Queued intent is unavailable")
            })?;
        if !matches!(
            message.state,
            QueueMessageState::Pending | QueueMessageState::Suspended
        ) {
            return Err(invalid("Queued intent cannot be retried on this basis"));
        }
        if source == SessionMessageSource::Sdable {
            let event_id = queue_transcript_anchor_id(turn_id);
            if let Some(anchor) = self.anchors.get_mut(id).and_then(|anchors| {
                anchors
                    .iter_mut()
                    .find(|anchor| anchor.event_id == event_id)
            }) && anchor.source != Some(SessionMessageSource::Sdable)
            {
                let original = SessionAnchor {
                    event_id: event_id.clone(),
                    session_id: id.clone(),
                    sequence: anchor.sequence,
                    turn_id: Some(turn_id.clone()),
                    kind: SessionAnchorKind::UserMessage,
                    source: Some(SessionMessageSource::Composer),
                    provider_turn_id: None,
                    interrupted: false,
                    replaces_event_id: None,
                    active: true,
                };
                if *anchor != original {
                    return Err(SessionError::EventPayloadMismatch(event_id).into());
                }
                anchor.source = Some(source);
            }
        }
        if message.state == QueueMessageState::Pending {
            return Ok(());
        }
        message.state = QueueMessageState::Pending;
        message.revision += 1;
        Ok(())
    }

    pub fn claim_queued_message(
        &mut self,
        id: &SessionId,
    ) -> Result<Option<QueuedMessage>, ErrorInput> {
        self.editable_queue_owner(id).map_err(ErrorInput::message)?;
        if self
            .turns
            .values()
            .any(|turn| &turn.session_id == id && !turn.status.is_terminal())
        {
            return Ok(None);
        }
        let queue = self.message_queues.entry(id.clone()).or_default();
        if queue.messages.iter().any(|message| {
            matches!(
                message.state,
                QueueMessageState::Dispatching
                    | QueueMessageState::Steering
                    | QueueMessageState::Uncertain
            )
        }) {
            return Ok(None);
        }
        let Some(message) = queue
            .messages
            .iter_mut()
            .find(|message| message.state == QueueMessageState::Pending)
        else {
            return Ok(None);
        };
        if !queue.paused {
            queue.error = None;
        }
        message.state = QueueMessageState::Dispatching;
        message.revision += 1;
        let mut claimed = message.clone();
        claimed.transcript_sequence = Some(self.publish_queued_message(id, &claimed.turn_id)?);
        Ok(Some(claimed))
    }
    pub fn release_queued_message(&mut self, id: &SessionId, turn_id: &TurnId, error: String) {
        if self.turn(turn_id).is_some() {
            return;
        }
        let queue = self.message_queues.entry(id.clone()).or_default();
        if !queue.messages.iter().any(|message| {
            &message.turn_id == turn_id && message.state == QueueMessageState::Dispatching
        }) {
            return;
        }
        queue.suspend_unadmitted();
        queue.paused = true;
        if queue.pause_reason != Some(QueuePauseReason::Interrupted) {
            queue.pause_reason = Some(QueuePauseReason::Failed);
        }
        queue.error = Some(error);
    }

    pub fn requeue_unadmitted_claim(
        &mut self,
        id: &SessionId,
        turn_id: &TurnId,
        error: String,
    ) -> bool {
        if self.turn(turn_id).is_some() {
            return false;
        }
        let Some(queue) = self.message_queues.get_mut(id) else {
            return false;
        };
        let Some(message) = queue.messages.iter_mut().find(|message| {
            &message.turn_id == turn_id && message.state == QueueMessageState::Dispatching
        }) else {
            return false;
        };
        message.state = QueueMessageState::Pending;
        message.revision += 1;
        queue.error = Some(error);
        true
    }
    pub(super) fn admit_queued_message(
        &mut self,
        id: &SessionId,
        turn_id: &TurnId,
    ) -> Result<(), SessionError> {
        if let Some(queue) = self.message_queues.get_mut(id) {
            if queue.messages.iter().any(|message| {
                &message.turn_id == turn_id && message.state == QueueMessageState::Suspended
            }) {
                return Err(SessionError::ActiveTurnExists(id.clone()));
            }
            if queue.messages.iter().any(|message| {
                matches!(
                    message.state,
                    QueueMessageState::Steering | QueueMessageState::Uncertain
                )
            }) {
                return Err(SessionError::ActiveTurnExists(id.clone()));
            }
            if let Some(message) = queue
                .messages
                .iter_mut()
                .find(|message| message.state == QueueMessageState::Dispatching)
            {
                if &message.turn_id != turn_id {
                    return Err(SessionError::ActiveTurnExists(id.clone()));
                }
                message.state = QueueMessageState::Dispatched;
                message.revision += 1;
            }
        }
        Ok(())
    }
    pub(super) fn recover_message_queues(&mut self) -> bool {
        let mut changed = false;
        let mut recovered = Vec::new();
        for (source, queue) in &mut self.message_queues {
            if queue.messages.iter().any(|message| {
                matches!(
                    message.state,
                    QueueMessageState::Pending
                        | QueueMessageState::Dispatching
                        | QueueMessageState::Steering
                        | QueueMessageState::Uncertain
                )
            }) {
                if !queue.paused || queue.pause_reason.is_none() {
                    queue.pause_reason = Some(QueuePauseReason::Recovered);
                }
                queue.paused = true;
                for message in &mut queue.messages {
                    if message.state == QueueMessageState::Pending {
                        message.state = QueueMessageState::Suspended;
                        message.revision += 1;
                    }
                    if message.state == QueueMessageState::Steering {
                        message.state = QueueMessageState::Uncertain;
                        queue.pause_reason = Some(QueuePauseReason::Uncertain);
                        message.revision += 1;
                        queue.error = Some("Steering result unknown after restart; do not resend without checking the conversation".into());
                    }
                    if message.state == QueueMessageState::Dispatching {
                        message.state = if self.turns.contains_key(&message.turn_id) {
                            QueueMessageState::Dispatched
                        } else {
                            QueueMessageState::Suspended
                        };
                        message.revision += 1;
                    }
                }
                recovered.extend(
                    queue
                        .messages
                        .iter()
                        .filter(|message| {
                            matches!(
                                message.state,
                                QueueMessageState::Suspended | QueueMessageState::Uncertain
                            )
                        })
                        .map(|message| (source.clone(), message.turn_id.clone(), message.state)),
                );
                changed = true;
            }
        }
        for (source, turn, state) in recovered {
            let reason = if state == QueueMessageState::Uncertain {
                "Continuation admission is uncertain after restart; inspect the conversation before retrying"
            } else {
                "Continuation was not admitted before restart; explicitly retry only this intent"
            };
            self.record_unadmitted_continuation(&source, &turn, reason);
        }
        changed
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod continuation_tests;

pub(super) fn queue_transcript_anchor_id(turn: &TurnId) -> String {
    format!("user:{}", turn.as_str())
}
