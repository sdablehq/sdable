use super::providers::{AcpProviderId, SupplementDelivery, provider_definition};
use sdable_core::error::ErrorInput;
use sdable_core::{
    session::{SessionEventKind, SessionMessageSource},
    session_context::AgentInput,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

pub(crate) const CLAIM_KEY: &str = "sdable.com/input-claim";
pub(crate) const SUPPLEMENT_KEY: &str = "sdable.com/turn-supplement";
const CLAIM_VERSION: u8 = 1;
const SUPPLEMENT_VERSION: u8 = 1;

pub(crate) struct PreparedAgentInput {
    input: AgentInput,
    binding: AgentInputBinding,
    display: AgentInputDisplay,
    pub(crate) notifications: Option<super::notifications::Source>,
}

impl PreparedAgentInput {
    pub(crate) fn new(
        input: AgentInput,
        binding: AgentInputBinding,
        display: AgentInputDisplay,
    ) -> Result<Self, ErrorInput> {
        validate_input(&input, &binding, &display)?;
        Ok(Self {
            input,
            binding,
            display,
            notifications: None,
        })
    }

    pub(crate) fn interaction_observation(&self) -> Option<Value> {
        self.input
            .context
            .get("humanInteractions")
            .map(|_| prompt_answer_observation(&self.input))
    }

    pub(crate) fn requires_supplement(&self) -> bool {
        !self.input.instructions.trim().is_empty() || !is_empty_context(&self.input.context)
    }

    pub(crate) fn supplement_text(&self) -> String {
        if is_empty_context(&self.input.context) {
            return self.input.instructions.clone();
        }
        format!(
            "{}\n\n{}",
            self.input.instructions,
            serde_json::to_string(&self.input.context).unwrap_or_default()
        )
    }

    fn claim(&self) -> AgentInputClaim {
        AgentInputClaim {
            version: CLAIM_VERSION,
            session_id: self.binding.session_id.clone(),
            turn_id: self.binding.turn_id.clone(),
            user_event_id: self.binding.user_event_id.clone(),
            display: self.display.clone(),
        }
    }

    pub(crate) fn supplement_meta(&self) -> Value {
        let claim = self.claim();
        let mut meta = json!({ (CLAIM_KEY): claim });
        if self.requires_supplement() {
            meta[SUPPLEMENT_KEY] = json!({
                "version": SUPPLEMENT_VERSION,
                "instructions": self.input.instructions,
                "context": self.input.context,
            });
        }
        meta
    }

    fn body_blocks(
        &self,
        images: &[String],
        image_offsets: &[usize],
    ) -> Result<Vec<Value>, ErrorInput> {
        let user = self.input.user_message.as_str();
        if images.is_empty() {
            return Ok(text_blocks(user));
        }
        if image_offsets.is_empty() {
            let mut blocks = text_blocks(user);
            for image in images {
                blocks.push(super::acp_transport::acp_image_content(image)?);
            }
            return Ok(blocks);
        }
        if image_offsets.len() != images.len() {
            return Err("Agent input has an incomplete image position list".into());
        }
        let segments = sdable_core::session::text_segments(user, image_offsets)
            .ok_or("Agent input image positions are outside the request text")?;
        let mut blocks = Vec::with_capacity(segments.len() + images.len());
        for (index, segment) in segments.into_iter().enumerate() {
            if !segment.is_empty() {
                blocks.push(json!({ "type": "text", "text": segment }));
            }
            if let Some(image) = images.get(index) {
                blocks.push(super::acp_transport::acp_image_content(image)?);
            }
        }
        Ok(blocks)
    }

    fn prompt_blocks(
        &self,
        provider: AcpProviderId,
        images: &[String],
        image_offsets: &[usize],
    ) -> Result<Vec<Value>, ErrorInput> {
        let blocks = self.body_blocks(images, image_offsets)?;
        if !self.requires_supplement() {
            return Ok(blocks);
        }
        let supplement = self.supplement_text();
        match provider_definition(provider).local.supplement_delivery() {
            SupplementDelivery::Meta => Ok(blocks),
            SupplementDelivery::AssistantBlock => {
                let mut decorated = Vec::with_capacity(blocks.len() + 1);
                decorated.push(json!({
                    "type": "text",
                    "text": supplement,
                    "annotations": { "audience": ["assistant"] },
                }));
                decorated.extend(blocks);
                Ok(decorated)
            }
            SupplementDelivery::Unsupported => Err(
                "The current Agent connection has no verified native context channel; the input was kept for a supported connection"
                    .into(),
            ),
        }
    }
}

pub(crate) fn prompt_answer_observation(input: &AgentInput) -> Value {
    json!({"data":{"humanInteractions": input.context.get("humanInteractions")}})
}

fn is_empty_context(context: &Value) -> bool {
    match context {
        Value::Null => true,
        Value::Object(map) => map.is_empty(),
        Value::Array(items) => items.is_empty(),
        _ => false,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AgentInputClaim {
    pub version: u8,
    pub session_id: String,
    pub turn_id: String,
    pub user_event_id: String,
    pub display: AgentInputDisplay,
}

impl AgentInputClaim {
    pub(crate) fn binding(&self) -> AgentInputBinding {
        AgentInputBinding {
            session_id: self.session_id.clone(),
            turn_id: self.turn_id.clone(),
            user_event_id: self.user_event_id.clone(),
        }
    }
}

impl Serialize for AgentInputClaim {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        #[derive(Serialize)]
        #[serde(rename_all = "camelCase")]
        struct Wire<'a> {
            version: u8,
            session_id: &'a str,
            turn_id: &'a str,
            user_event_id: &'a str,
            display: &'a AgentInputDisplay,
        }
        Wire {
            version: self.version,
            session_id: &self.session_id,
            turn_id: &self.turn_id,
            user_event_id: &self.user_event_id,
            display: &self.display,
        }
        .serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for AgentInputClaim {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase", deny_unknown_fields)]
        struct Wire {
            version: u8,
            session_id: String,
            turn_id: String,
            user_event_id: String,
            display: AgentInputDisplay,
        }
        let wire = Wire::deserialize(deserializer)?;
        if wire.version != CLAIM_VERSION {
            return Err(serde::de::Error::custom(
                "Unsupported Agent input claim version",
            ));
        }
        Ok(Self {
            version: wire.version,
            session_id: wire.session_id,
            turn_id: wire.turn_id,
            user_event_id: wire.user_event_id,
            display: wire.display,
        })
    }
}

pub(crate) trait AcpPrompt {
    fn admission(&self) -> Option<&super::supervisor::Admission> {
        None
    }
    fn notifications(&self) -> Option<&super::notifications::Source> {
        None
    }

    fn output_schema(&self) -> Option<&Value> {
        None
    }

    fn text_blocks(&self) -> Result<Vec<Value>, ErrorInput>;

    fn content_blocks(
        &self,
        _provider: AcpProviderId,
        images: &[String],
        image_offsets: &[usize],
    ) -> Result<Vec<Value>, ErrorInput> {
        let mut blocks = self.text_blocks()?;
        for image in images {
            blocks.push(super::acp_transport::acp_image_content(image)?);
        }
        if !image_offsets.is_empty() {
            return Err("Ordered image positions require a text prompt".into());
        }
        Ok(blocks)
    }

    fn requires_supplement(&self) -> bool {
        false
    }

    fn supplement_meta(&self) -> Option<Value> {
        None
    }
}

impl AcpPrompt for &str {
    fn text_blocks(&self) -> Result<Vec<Value>, ErrorInput> {
        Ok(vec![json!({ "type": "text", "text": self })])
    }
}

impl AcpPrompt for String {
    fn text_blocks(&self) -> Result<Vec<Value>, ErrorInput> {
        self.as_str().text_blocks()
    }
}

impl AcpPrompt for PreparedAgentInput {
    fn notifications(&self) -> Option<&super::notifications::Source> {
        self.notifications.as_ref()
    }
    fn text_blocks(&self) -> Result<Vec<Value>, ErrorInput> {
        Ok(text_blocks(&self.input.user_message))
    }

    fn content_blocks(
        &self,
        provider: AcpProviderId,
        images: &[String],
        image_offsets: &[usize],
    ) -> Result<Vec<Value>, ErrorInput> {
        self.prompt_blocks(provider, images, image_offsets)
    }

    fn requires_supplement(&self) -> bool {
        PreparedAgentInput::requires_supplement(self)
    }

    fn supplement_meta(&self) -> Option<Value> {
        Some(PreparedAgentInput::supplement_meta(self))
    }
}

impl<T: AcpPrompt + ?Sized> AcpPrompt for &T {
    fn admission(&self) -> Option<&super::supervisor::Admission> {
        (**self).admission()
    }
    fn notifications(&self) -> Option<&super::notifications::Source> {
        (**self).notifications()
    }
    fn output_schema(&self) -> Option<&Value> {
        (**self).output_schema()
    }
    fn text_blocks(&self) -> Result<Vec<Value>, ErrorInput> {
        (**self).text_blocks()
    }

    fn content_blocks(
        &self,
        provider: AcpProviderId,
        images: &[String],
        image_offsets: &[usize],
    ) -> Result<Vec<Value>, ErrorInput> {
        (**self).content_blocks(provider, images, image_offsets)
    }

    fn requires_supplement(&self) -> bool {
        (**self).requires_supplement()
    }

    fn supplement_meta(&self) -> Option<Value> {
        (**self).supplement_meta()
    }
}

fn text_blocks(user: &str) -> Vec<Value> {
    if user.is_empty() {
        Vec::new()
    } else {
        vec![json!({ "type": "text", "text": user })]
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AgentInputBinding {
    pub session_id: String,
    pub turn_id: String,
    pub user_event_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct AgentInputDisplay {
    pub kind: SessionEventKind,
    pub source: SessionMessageSource,
    pub display_text: Option<String>,
    pub image_count: usize,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub image_offsets: Vec<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub human_input: Option<PredefinedHumanInput>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PredefinedHumanInput {
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub task_bytes: Option<usize>,
}

impl PredefinedHumanInput {
    fn task<'a>(&self, body: &'a str) -> Option<&'a str> {
        match self.task_bytes {
            Some(bytes) => body.strip_suffix(&self.text)?.get(..bytes),
            None => Some(body),
        }
    }
}

impl AgentInputDisplay {
    pub(crate) fn for_queued_interaction(
        input: &sdable_core::session::QueuedMessageInput,
        source: SessionMessageSource,
        interaction: Option<&sdable_core::session::SessionInteraction>,
    ) -> Result<Self, ErrorInput> {
        let ordinary = interaction
            .map(|item| super::SessionController::is_ordinary_continuation(item, &input.content))
            .transpose()?
            .unwrap_or(false);
        let display_text = if source == SessionMessageSource::Sdable && !ordinary {
            let locale = serde_json::from_value(json!(input.output_locale))?;
            Some(
                crate::i18n::continue_interaction_command(locale)
                    .title
                    .to_owned(),
            )
        } else {
            None
        };
        Ok(Self {
            kind: SessionEventKind::UserMessage,
            source,
            display_text,
            image_count: input.images.len(),
            image_offsets: input.image_offsets.clone(),
            human_input: None,
        })
    }

    pub(crate) fn validate_human_input(&self, body: &str) -> Result<(), ErrorInput> {
        if self.human_input.as_ref().is_some_and(|human| {
            self.source != SessionMessageSource::Sdable
                || self.display_text.is_none()
                || human.text.trim().is_empty()
                || human.task(body).is_none()
        }) {
            return Err("Agent input has an invalid predefined Human input".into());
        }
        Ok(())
    }

    pub(crate) fn to_session_event(
        &self,
        event_id: String,
        sequence: u64,
        body: &str,
        images: &[String],
    ) -> sdable_core::session::SessionEvent {
        let image_offsets = (self.image_offsets.len() == images.len())
            .then(|| self.image_offsets.clone())
            .unwrap_or_default();
        sdable_core::session::SessionEvent {
            provider_duration_ms: None,
            provider_turns: Vec::new(),
            images: images.to_vec(),
            image_offsets,
            source: Some(self.source),
            event_id: event_id.clone(),
            sequence,
            kind: self.kind,
            content: self.display_text.clone().unwrap_or_else(|| body.to_owned()),
            parts: if self.display_text.is_some() {
                let task = self.human_input.as_ref().and_then(|input| input.task(body));
                let mut parts =
                    sdable_core::session::predefined_message_parts(&event_id, task.unwrap_or(body));
                if let (Some(_), Some(input)) = (task, &self.human_input) {
                    let mut human = parts[0].clone();
                    human.id = format!("{event_id}:human");
                    human.text.clone_from(&input.text);
                    parts.push(human);
                    if input.task_bytes.is_some() {
                        parts[0].arguments = Some(body.to_owned());
                    }
                }
                parts
            } else {
                Vec::new()
            },
            provider_turn_id: None,
            interrupted: false,
            replaces_event_id: None,
        }
    }
}

fn validate_input(
    input: &AgentInput,
    binding: &AgentInputBinding,
    display: &AgentInputDisplay,
) -> Result<(), ErrorInput> {
    if binding.session_id.is_empty()
        || binding.turn_id.is_empty()
        || binding.user_event_id.is_empty()
    {
        return Err("Agent input is missing an accepted identity".into());
    }
    if !matches!(
        display.kind,
        SessionEventKind::UserMessage
            | SessionEventKind::HumanCommand
            | SessionEventKind::SystemNotice
    ) {
        return Err("Agent input has an invalid input kind".into());
    }
    if input.user_message.is_empty() && display.image_count == 0 {
        return Err("Agent input has no request text or images".into());
    }
    if display
        .display_text
        .as_deref()
        .is_some_and(|text| text.trim().is_empty())
    {
        return Err("Agent input has an empty predefined display title".into());
    }
    display.validate_human_input(&input.user_message)
}

#[cfg(test)]
mod tests;
