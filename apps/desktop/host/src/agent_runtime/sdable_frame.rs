use sdable_core::error::ErrorInput;
use sdable_core::session::utf16_len;
use serde::{Deserialize, Serialize};
use serde_json::Value;

const OPEN: &str = "<sdable>";
const CLOSE: &str = "</sdable>";
const VERSION: u8 = 1;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct FramePayload<'a> {
    version: u8,
    session_id: &'a str,
    turn_id: &'a str,
    user_event_id: &'a str,
    body_leading_newlines: usize,
    supplement: &'a str,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct DecodedPayload {
    version: u8,
    session_id: String,
    turn_id: String,
    user_event_id: String,
    body_leading_newlines: usize,
    #[allow(dead_code)]
    supplement: String,
}

pub(super) struct FrameClaim {
    pub(super) session_id: String,
    pub(super) turn_id: String,
    pub(super) user_event_id: String,
}

pub(super) struct ReplayedUserFrame {
    pub(super) claim: FrameClaim,
    pub(super) content: String,
    pub(super) images: Vec<String>,
    pub(super) image_offsets: Vec<usize>,
}

pub(super) fn frame(
    session_id: &str,
    turn_id: &str,
    user_event_id: &str,
    body: &str,
    text: &str,
) -> Result<String, ErrorInput> {
    let payload = serde_json::to_string(&FramePayload {
        version: VERSION,
        session_id,
        turn_id,
        user_event_id,
        body_leading_newlines: body.chars().take_while(|character| *character == '\n').count(),
        supplement: text,
    })
    .map_err(|error| ErrorInput::message(format!("Sdable frame encoding failed: {error}")))?;
    let payload = payload.replace('<', "\\u003c").replace('>', "\\u003e");
    Ok(format!("{OPEN}{payload}{CLOSE}"))
}

pub(super) fn decode_replayed_user_frame(
    blocks: &[Value],
    content: String,
    images: Vec<String>,
    image_offsets: &[usize],
) -> Option<ReplayedUserFrame> {
    let block = blocks.iter().find_map(|block| {
        block
            .get("text")
            .and_then(Value::as_str)
            .filter(|_| block.get("type").and_then(Value::as_str) == Some("text"))
    })?;
    let after_open = block.strip_prefix(OPEN)?;
    let close = after_open.find(CLOSE)?;
    let payload: DecodedPayload = serde_json::from_str(&after_open[..close]).ok()?;
    if payload.version != VERSION {
        return None;
    }
    let frame_length = OPEN.len() + close + CLOSE.len();
    if !content.starts_with(&block[..frame_length]) {
        return None;
    }
    let rest = &content[frame_length..];
    let leading_newlines = rest.chars().take_while(|character| *character == '\n').count();
    let separator = match leading_newlines.checked_sub(payload.body_leading_newlines) {
        Some(0) => 0,
        Some(1) => 1,
        _ => return None,
    };
    let body_start = frame_length + separator;
    let removed = utf16_len(&content[..body_start]);
    Some(ReplayedUserFrame {
        claim: FrameClaim {
            session_id: payload.session_id,
            turn_id: payload.turn_id,
            user_event_id: payload.user_event_id,
        },
        content: content[body_start..].to_owned(),
        images,
        image_offsets: image_offsets
            .iter()
            .map(|offset| offset.saturating_sub(removed))
            .collect(),
    })
}
