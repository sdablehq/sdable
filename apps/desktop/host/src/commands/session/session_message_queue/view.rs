use sdable_core::session::{MessageQueue, QueueMessageState, QueuePauseReason, TurnId};

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct QueueView {
    paused: bool,
    pause_reason: Option<QueuePauseReason>,
    error: Option<String>,
    messages: Vec<QueueMessageView>,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct QueueMessageView {
    #[serde(skip_serializing_if = "Option::is_none")]
    prompt_delivery: Option<sdable_core::session::PromptDelivery>,
    turn_id: TurnId,
    #[serde(skip_serializing_if = "Option::is_none")]
    transcript_sequence: Option<u64>,
    revision: u64,
    state: QueueMessageState,
    input: QueueInputView,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct QueueInputView {
    #[serde(skip_serializing_if = "Option::is_none")]
    structured: Option<sdable_core::session::StructuredInput>,
    model: String,
    reasoning_effort: Option<String>,
    service_tier: Option<String>,
    content: String,
    images: Vec<String>,
    image_offsets: Vec<usize>,
    output_locale: String,
    permission_mode: String,
}

impl From<MessageQueue> for QueueView {
    fn from(queue: MessageQueue) -> Self {
        Self {
            paused: queue.paused,
            pause_reason: queue.pause_reason,
            error: queue.error,
            messages: queue
                .messages
                .into_iter()
                .map(|message| {
                    let input = message.input;
                    QueueMessageView {
                        prompt_delivery: queue.prompt_delivery.get(&message.turn_id).copied(),
                        turn_id: message.turn_id,
                        transcript_sequence: message.transcript_sequence,
                        revision: message.revision,
                        state: message.state,
                        input: QueueInputView {
                            structured: message.structured,
                            model: input.model,
                            reasoning_effort: input.reasoning_effort,
                            service_tier: input.service_tier,
                            content: input.content,
                            images: input.images,
                            image_offsets: input.image_offsets,
                            output_locale: input.output_locale,
                            permission_mode: input.permission_mode,
                        },
                    }
                })
                .collect(),
        }
    }
}
