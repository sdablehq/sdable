use sdable_core::error::ErrorInput;
use sdable_core::session::utf16_len;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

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

pub(super) fn supplement_block(
    session_id: &str,
    turn_id: &str,
    user_event_id: &str,
    body: &str,
    text: &str,
) -> Result<Value, ErrorInput> {
    Ok(json!({
        "type": "text",
        "text": frame(session_id, turn_id, user_event_id, body, text)?
    }))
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

#[cfg(test)]
mod tests {
    use super::*;

    fn claim() -> (&'static str, &'static str, &'static str) {
        ("session", "turn", "user:event")
    }

    fn blocks(frame: &str, body: &str) -> Vec<Value> {
        vec![
            json!({"type":"text","text":frame}),
            json!({"type":"text","text":body}),
        ]
    }

    #[test]
    fn a_merged_separator_is_removed_before_the_user_body() {
        let (session, turn, event) = claim();
        let frame = frame(session, turn, event, "用户正文", "指令").unwrap();
        let text = format!("{frame}\n用户正文");
        let decoded = decode_replayed_user_frame(
            &blocks(&frame, "用户正文"),
            text,
            Vec::new(),
            &[],
        )
        .unwrap();
        assert_eq!(decoded.content, "用户正文");
        assert_eq!(decoded.claim.turn_id, turn);
    }

    #[test]
    fn a_separate_body_chunk_keeps_its_leading_newline() {
        let (session, turn, event) = claim();
        let body = "\n用户正文";
        let frame = frame(session, turn, event, body, "指令").unwrap();
        let decoded = decode_replayed_user_frame(
            &blocks(&frame, body),
            format!("{frame}{body}"),
            Vec::new(),
            &[],
        )
        .unwrap();
        assert_eq!(decoded.content, body);
    }

    #[test]
    fn a_merged_separator_precedes_the_users_leading_newline() {
        let (session, turn, event) = claim();
        let body = "\n\n用户正文\n";
        let frame = frame(session, turn, event, body, "指令").unwrap();
        let decoded = decode_replayed_user_frame(
            &blocks(&format!("{frame}\n{body}"), ""),
            format!("{frame}\n{body}"),
            Vec::new(),
            &[],
        )
        .unwrap();
        assert_eq!(decoded.content, body);
    }

    #[test]
    fn the_user_literal_frame_text_survives() {
        let body = "<sdable>self</sdable>\n第二行\n";
        let (session, turn, event) = claim();
        let frame = frame(session, turn, event, body, "hidden").unwrap();
        let decoded = decode_replayed_user_frame(
            &blocks(&format!("{frame}\n{body}"), ""),
            format!("{frame}\n{body}"),
            Vec::new(),
            &[],
        )
        .unwrap();
        assert_eq!(decoded.content, body);
    }

    #[test]
    fn image_offsets_follow_the_removed_frame() {
        let (session, turn, event) = claim();
        let body = "前文图片后文";
        let frame = frame(session, turn, event, body, "hidden").unwrap();
        let prefix = format!("{frame}\n");
        let image = "data:image/png;base64,aGVsbG8=".to_owned();
        let decoded = decode_replayed_user_frame(
            &blocks(&frame, body),
            format!("{prefix}{body}"),
            vec![image.clone()],
            &[utf16_len(&prefix) + 2],
        )
        .unwrap();
        assert_eq!(decoded.content, body);
        assert_eq!(decoded.images, [image]);
        assert_eq!(decoded.image_offsets, [2]);
    }

    #[test]
    fn an_image_only_input_leaves_an_empty_body_and_keeps_attachments() {
        let (session, turn, event) = claim();
        let frame = frame(session, turn, event, "", "hidden").unwrap();
        let image = "data:image/png;base64,aGVsbG8=".to_owned();
        let decoded = decode_replayed_user_frame(
            &blocks(&frame, ""),
            frame,
            vec![image.clone()],
            &[0],
        )
        .unwrap();
        assert_eq!(decoded.content, "");
        assert_eq!(decoded.images, [image]);
        assert_eq!(decoded.image_offsets, [0]);
    }

    #[test]
    fn ordinary_or_damaged_text_is_not_reinterpreted() {
        for text in [
            "ordinary <sdable> tag".to_owned(),
            "<sdable>not a json string</sdable> body".to_owned(),
            "<sdable>\"unterminated\"".to_owned(),
        ] {
            assert!(
                decode_replayed_user_frame(
                    &[json!({"type":"text","text":text})],
                    text.clone(),
                    Vec::new(),
                    &[],
                )
                .is_none()
            );
        }
    }
}
