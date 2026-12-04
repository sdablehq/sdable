use super::*;
use sdable_core::error::ErrorInput;

#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct ReplayInputMatch {
    pub version: u64,
    pub session_id: String,
    pub turn_id: String,
    pub event_id: String,
}

#[derive(Debug, Clone)]
pub struct ReplayedMessage {
    pub(super) provider: AcpProviderId,
    pub(crate) input_claim: Option<AgentInputClaim>,
    pub(crate) input_match: Option<ReplayInputMatch>,
    pub(crate) tool_invocation_bindings: Vec<agents::AgentToolInvocationBinding>,
    pub(crate) provider_session_id: Option<String>,
    pub(crate) event: SessionEvent,
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) message_id: Option<String>,
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) user_content: Vec<Value>,
}

#[cfg(test)]
impl From<SessionEvent> for ReplayedMessage {
    fn from(event: SessionEvent) -> Self {
        let user_content = if event.kind == SessionEventKind::UserMessage {
            vec![json!({"type":"text", "text":event.content})]
        } else {
            Vec::new()
        };
        Self {
            provider: AcpProviderId::Custom,
            input_claim: None,
            input_match: None,
            tool_invocation_bindings: Vec::new(),
            provider_session_id: None,
            event,
            message_id: None,
            user_content,
        }
    }
}

pub(super) struct ReplayMessages {
    provider: AcpProviderId,
    input_claim: Option<AgentInputClaim>,
    input_match: Option<ReplayInputMatch>,
    messages: Vec<ReplayedMessage>,
    user_content: Vec<Value>,
    user_message_id: Option<String>,
    assistant_message_id: Option<String>,
    assistant: AgentTurnSnapshot,
    native_source: Option<super::native_facts::NativeFacts>,
    connection_capabilities: Arc<Mutex<connection_capabilities::ConnectionCapabilities>>,
}

#[cfg(test)]
impl Default for ReplayMessages {
    fn default() -> Self {
        Self::new(Arc::new(Mutex::new(
            connection_capabilities::ConnectionCapabilities::default(),
        )))
    }
}

pub(super) fn replay_image_source(value: &Value) -> Option<String> {
    if value.get("type").and_then(Value::as_str) != Some("image") {
        return None;
    }
    value
        .get("data")
        .and_then(Value::as_str)
        .filter(|data| !data.is_empty())
        .zip(
            value
                .get("mimeType")
                .and_then(Value::as_str)
                .filter(|mime| !mime.is_empty()),
        )
        .map(|(data, mime)| format!("data:{mime};base64,{data}"))
        .or_else(|| {
            value
                .get("uri")
                .and_then(Value::as_str)
                .filter(|uri| !uri.is_empty())
                .map(str::to_owned)
        })
}

pub(super) fn ordered_image_offsets(blocks: &[Value]) -> Vec<usize> {
    let mut offsets = Vec::new();
    let mut position = 0;
    for block in blocks {
        if replay_image_source(block).is_some() {
            offsets.push(position);
        } else {
            position += sdable_core::session::utf16_len(&replay_content_text(block));
        }
    }
    offsets
}

pub(super) fn replay_content_text(value: &Value) -> String {
    if value.get("type").and_then(Value::as_str) == Some("resource_link") {
        if let Some(uri) = value.get("uri").and_then(Value::as_str) {
            return format!("\n<{uri}>\n");
        }
    }
    acp_content_text(value)
}

fn assistant_only(value: &Value) -> bool {
    value
        .pointer("/annotations/audience")
        .and_then(Value::as_array)
        .is_some_and(|audience| audience.len() == 1 && audience[0].as_str() == Some("assistant"))
}

impl ReplayMessages {
    pub(super) fn new(
        connection_capabilities: Arc<Mutex<connection_capabilities::ConnectionCapabilities>>,
    ) -> Self {
        Self {
            provider: AcpProviderId::Custom,
            input_claim: None,
            input_match: None,
            messages: Vec::new(),
            user_content: Vec::new(),
            user_message_id: None,
            assistant_message_id: None,
            assistant: AgentTurnSnapshot::default(),
            native_source: None,
            connection_capabilities,
        }
    }

    fn push(
        &mut self,
        kind: SessionEventKind,
        content: String,
        parts: Vec<sdable_core::session::SessionMessagePart>,
        message_id: Option<String>,
        input_match: Option<ReplayInputMatch>,
        user_content: Vec<Value>,
    ) {
        let sequence = self.messages.len() as u64;
        let native = self.native_source.as_ref();
        let provider_turns = native
            .map(|source| {
                self.assistant
                    .provider_turns
                    .iter()
                    .find(|turn| turn.provider_turn_id == source.turn.id)
                    .cloned()
                    .unwrap_or_else(|| source.provider_turn())
            })
            .into_iter()
            .collect();
        let native_kind = if kind == SessionEventKind::UserMessage {
            "user"
        } else {
            "assistant"
        };
        let tool_invocation_bindings = if kind == SessionEventKind::AssistantMessage {
            std::mem::take(&mut self.assistant.tool_invocation_bindings)
        } else {
            Vec::new()
        };
        let image_offsets = if kind == SessionEventKind::UserMessage {
            ordered_image_offsets(&user_content)
        } else {
            Vec::new()
        };
        self.messages.push(ReplayedMessage {
            provider: self.provider,
            input_claim: self.input_claim.clone(),
            input_match,
            tool_invocation_bindings,
            provider_session_id: native.map(|source| source.session_id.clone()),
            event: SessionEvent {
                provider_duration_ms: None,
                images: user_content
                    .iter()
                    .filter_map(replay_image_source)
                    .collect(),
                image_offsets,
                source: None,
                event_id: native
                    .map(|source| source.event_id(native_kind))
                    .unwrap_or_else(|| format!("provider-history:{sequence}")),
                sequence,
                kind,
                content,
                parts,
                provider_turn_id: native.map(|source| source.turn.id.clone()),
                provider_turns,
                interrupted: false,
                replaces_event_id: None,
            },
            message_id,
            user_content,
        });
    }

    fn finish_user(&mut self) {
        if self.user_content.is_empty() {
            return;
        }
        let blocks = std::mem::take(&mut self.user_content);
        let content = blocks.iter().map(replay_content_text).collect::<String>();
        let message_id = self.user_message_id.take();
        let input_match = self.input_match.take();
        self.push(
            SessionEventKind::UserMessage,
            content,
            Vec::new(),
            message_id,
            input_match,
            blocks,
        );
    }

    fn finish_assistant(&mut self) {
        let message_id = self.assistant_message_id.take();
        if self.assistant.parts.is_empty() {
            return;
        }
        for part in &mut self.assistant.parts {
            if part.status == SessionMessagePartStatus::Running
                && part.kind != SessionMessagePartKind::Text
            {
                part.status = SessionMessagePartStatus::Incomplete;
            }
        }
        agents::enforce_turn_tool_budget(&mut self.assistant.parts);
        let content = self.assistant.assistant_text();
        let parts = std::mem::take(&mut self.assistant.parts);
        self.assistant.acp_message_parts.clear();
        self.push(
            SessionEventKind::AssistantMessage,
            content,
            parts,
            message_id,
            None,
            Vec::new(),
        );
    }

    pub(super) fn update(
        &mut self,
        notification: &Value,
        provider: AcpProviderId,
    ) -> Result<(), ErrorInput> {
        let connection = Arc::clone(&self.connection_capabilities);
        let mut matrix = connection
            .lock()
            .map_err(|_| "Connection capability lock poisoned")?;
        let mut observed = matrix.clone();
        self.update_inner(notification, provider, &mut observed)?;
        *matrix = observed;
        Ok(())
    }

    fn update_inner(
        &mut self,
        notification: &Value,
        provider: AcpProviderId,
        capabilities: &mut connection_capabilities::ConnectionCapabilities,
    ) -> Result<(), ErrorInput> {
        self.provider = provider;
        let update = notification
            .pointer("/params/update")
            .ok_or("ACP history update omitted params.update")?;
        let source =
            super::native_facts::NativeFacts::observe(notification, provider, capabilities)?;
        let message_update = matches!(
            update.get("sessionUpdate").and_then(Value::as_str),
            Some(
                "user_message_chunk"
                    | "agent_message_chunk"
                    | "agent_thought_chunk"
                    | "tool_call"
                    | "tool_call_update"
            )
        );
        if message_update {
            let claim = update
                .pointer("/_meta/sdable.com~1input-claim")
                .map(|value| {
                    serde_json::from_value::<AgentInputClaim>(value.clone())
                        .map_err(ErrorInput::source)
                })
                .transpose()?;
            if self.input_claim != claim {
                self.finish_user();
                self.finish_assistant();
            }
            self.input_claim = claim;
            let incoming = source.as_ref().filter(|facts| facts.item_id.is_some());
            let identity = |facts: &super::native_facts::NativeFacts| {
                (
                    facts.session_id.clone(),
                    facts.turn.id.clone(),
                    facts.item_id.clone(),
                )
            };
            if self.native_source.as_ref().map(identity) != incoming.map(identity) {
                self.finish_user();
                self.finish_assistant();
            }
            self.native_source = incoming.cloned();
        }
        if update.get("sessionUpdate").and_then(Value::as_str) == Some("user_message_chunk") {
            self.finish_assistant();
            let id = update
                .get("messageId")
                .and_then(Value::as_str)
                .filter(|id| !id.is_empty())
                .map(str::to_owned);
            if !self.user_content.is_empty() && id != self.user_message_id {
                self.finish_user();
            }
            let input_match = update
                .pointer("/_meta/sdable.com~1input-match")
                .and_then(|value| serde_json::from_value::<ReplayInputMatch>(value.clone()).ok())
                .filter(|matched| matched.version == 1);
            if let Some(matched) = input_match {
                if self
                    .input_match
                    .as_ref()
                    .is_some_and(|current| current != &matched)
                {
                    self.finish_user();
                }
                self.input_match = Some(matched);
            }
            self.user_message_id = id;
            let content = update.get("content").cloned().unwrap_or(Value::Null);
            if !assistant_only(&content) {
                self.user_content.push(content);
            }
            if let Some(facts) = source {
                super::native_facts::apply_facts(
                    &mut self.assistant,
                    notification,
                    facts,
                    provider,
                )?;
            }
            return Ok(());
        }
        let effect = acp_updates::apply_acp_session_update_with_capabilities(
            &mut self.assistant,
            notification,
            provider,
            capabilities,
        )?;
        if matches!(
            update.get("sessionUpdate").and_then(Value::as_str),
            Some("agent_message_chunk" | "agent_thought_chunk")
        ) && let Some(message_id) = update
            .get("messageId")
            .and_then(Value::as_str)
            .filter(|id| !id.is_empty())
        {
            self.assistant_message_id = Some(message_id.to_owned());
        }
        if let Some(facts) = source {
            super::native_facts::apply_facts(&mut self.assistant, notification, facts, provider)?;
        }
        if effect.content.is_visible() {
            self.finish_user();
        }
        Ok(())
    }

    pub(super) fn native_tool_bindings(&self) -> Vec<agents::AgentNativeToolBinding> {
        self.assistant.native_tool_bindings.clone()
    }

    pub(super) fn finish(mut self) -> Result<Vec<ReplayedMessage>, ErrorInput> {
        self.finish_user();
        self.finish_assistant();
        Ok(self.messages)
    }
}

pub(super) fn merge_replayed_part(
    previous: &sdable_core::session::SessionMessagePart,
    mut incoming: sdable_core::session::SessionMessagePart,
) -> sdable_core::session::SessionMessagePart {
    if incoming.status == sdable_core::session::SessionMessagePartStatus::Incomplete
        && previous.status != sdable_core::session::SessionMessagePartStatus::Incomplete
    {
        incoming.status = previous.status;
    }
    if incoming.arguments.is_none() {
        incoming.arguments = previous.arguments.clone();
        incoming.arguments_truncated = previous.arguments_truncated;
    }
    if incoming.result.is_none() {
        incoming.result = previous.result.clone();
        incoming.result_truncated = previous.result_truncated;
    }
    if incoming.text.is_empty() && !previous.text.is_empty() {
        incoming.text = previous.text.clone();
    }
    if incoming.content.is_none() {
        incoming.content = previous.content.clone();
    }
    if incoming.tool_name.is_none() {
        incoming.tool_name = previous.tool_name.clone();
    }
    if incoming.tool_data.is_none() {
        incoming.tool_data = previous.tool_data.clone();
    }
    if incoming.activity_kind.is_none() {
        incoming.activity_kind = previous.activity_kind;
    }
    if incoming.provider_turn_id.is_none() {
        incoming.provider_turn_id = previous.provider_turn_id.clone();
    }
    if incoming.provider_item_id.is_none() {
        incoming.provider_item_id = previous.provider_item_id.clone();
    }
    incoming
}

#[cfg(test)]
mod tests;
