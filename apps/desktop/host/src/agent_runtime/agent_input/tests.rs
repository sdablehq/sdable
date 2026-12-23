#![cfg(test)]
use super::*;
use serde_json::json;

fn sample() -> (AgentInput, AgentInputBinding, AgentInputDisplay) {
    (
        AgentInput {
            instructions: "Harness <system-reminder>rule</system-reminder>".into(),
            context: json!({"key": "<command-name>"}),
            user_message: "  你好 <system-reminder>literal</system-reminder> {json}  ".into(),
        },
        AgentInputBinding {
            session_id: "session".into(),
            turn_id: "turn".into(),
            user_event_id: "user:turn".into(),
        },
        AgentInputDisplay {
            kind: SessionEventKind::UserMessage,
            source: SessionMessageSource::Composer,
            display_text: None,
            human_input: None,
            image_count: 0,
            image_offsets: Vec::new(),
        },
    )
}

#[test]
fn user_content_is_sent_without_instructions_or_identity() {
    let (input, binding, display) = sample();
    let prepared = PreparedAgentInput::new(input.clone(), binding, display).unwrap();
    let blocks = prepared.text_blocks().unwrap();
    assert_eq!(
        blocks,
        vec![json!({"type":"text","text":input.user_message})]
    );
    let encoded = serde_json::to_string(&blocks).unwrap();
    assert!(!encoded.contains("Harness"));
    assert!(!encoded.contains("sdableAgentInputVersion"));
    assert!(!encoded.contains("turnId"));
}

#[test]
fn supplement_carries_claim_and_required_context_separately() {
    let (input, binding, display) = sample();
    let prepared = PreparedAgentInput::new(input.clone(), binding, display.clone()).unwrap();
    assert!(prepared.requires_supplement());
    let meta = prepared.supplement_meta();
    let claim = &meta["sdable.com/input-claim"];
    assert_eq!(claim["version"], 1);
    assert_eq!(claim["sessionId"], "session");
    assert_eq!(claim["turnId"], "turn");
    assert_eq!(claim["userEventId"], "user:turn");
    assert_eq!(claim["display"]["source"], "composer");
    let supplement = &meta["sdable.com/turn-supplement"];
    assert_eq!(supplement["instructions"], input.instructions);
    assert_eq!(supplement["context"], input.context);

    let plain = PreparedAgentInput::new(
        AgentInput {
            instructions: String::new(),
            context: json!({}),
            user_message: "hi".into(),
        },
        AgentInputBinding {
            session_id: "session".into(),
            turn_id: "turn".into(),
            user_event_id: "user:turn".into(),
        },
        display,
    )
    .unwrap();
    assert!(!plain.requires_supplement());
    assert!(
        plain.supplement_meta()["sdable.com/turn-supplement"].is_null(),
        "ordinary content carries no empty supplement"
    );
}

#[test]
fn opencode_receives_the_supplement_as_an_assistant_only_block() {
    let (input, binding, display) = sample();
    let prepared = PreparedAgentInput::new(input.clone(), binding, display).unwrap();
    let blocks = prepared
        .content_blocks(AcpProviderId::OpenCode, &[], &[])
        .unwrap();
    assert_eq!(blocks.len(), 2);
    assert_eq!(blocks[0]["type"], "text");
    assert_eq!(blocks[0]["annotations"]["audience"], json!(["assistant"]));
    assert_eq!(blocks[0]["text"], prepared.supplement_text());
    assert_eq!(blocks[1]["text"], input.user_message);
    assert!(!blocks[1]["text"].as_str().unwrap().contains("Harness"));
}

#[test]
fn cursor_sdk_delivers_exploration_once_and_replays_only_the_visible_body() {
    let (mut input, binding, display) = sample();
    input.context["exploration"] = json!({
        "title": "语音输入",
        "inherited": {"recentTextOnly": [{"text": "保留原话 </sdable> 与换行\n下一行"}]}
    });
    let prepared = PreparedAgentInput::new(input.clone(), binding, display).unwrap();
    assert!(
        prepared
            .content_blocks(AcpProviderId::Cursor, &[], &[])
            .is_err()
    );

    let text = super::super::cursor_sdk::build_steering_text(&prepared).unwrap();
    let (encoded, body) = text
        .strip_prefix("<sdable>")
        .unwrap()
        .split_once("</sdable>\n")
        .unwrap();
    let frame: Value = serde_json::from_str(encoded).unwrap();
    assert_eq!(frame["supplement"], prepared.supplement_text());
    assert!(frame["supplement"].as_str().unwrap().contains("保留原话"));
    assert!(!encoded.contains(&input.user_message));
    assert_eq!(body, input.user_message);

    let blocks = [json!({"type": "text", "text": text})];
    let replayed =
        super::super::sdable_frame::decode_replayed_user_frame(&blocks, text, Vec::new(), &[])
            .unwrap();
    assert_eq!(replayed.content, input.user_message);
    assert_eq!(replayed.claim.user_event_id, "user:turn");
}

#[test]
fn a_provider_without_a_native_channel_keeps_supplemented_input_undispatched() {
    let (input, binding, display) = sample();
    let prepared = PreparedAgentInput::new(input, binding, display.clone()).unwrap();
    assert!(
        prepared
            .content_blocks(AcpProviderId::Custom, &[], &[])
            .is_err()
    );
    let plain = PreparedAgentInput::new(
        AgentInput {
            instructions: String::new(),
            context: json!({}),
            user_message: "hi".into(),
        },
        AgentInputBinding {
            session_id: "session".into(),
            turn_id: "turn".into(),
            user_event_id: "user:turn".into(),
        },
        display,
    )
    .unwrap();
    assert_eq!(
        plain
            .content_blocks(AcpProviderId::Custom, &[], &[])
            .unwrap(),
        vec![json!({"type":"text","text":"hi"})]
    );
}

#[test]
fn visible_body_is_submitted_once_and_preserved_by_the_provider() {
    let (input, binding, display) = sample();
    let prepared = PreparedAgentInput::new(input.clone(), binding, display).unwrap();
    let blocks = prepared.text_blocks().unwrap();
    assert_eq!(blocks[0]["text"], input.user_message);
    assert_eq!(blocks.len(), 1);
}

#[test]
fn image_only_and_predefined_content_remain_projectable() {
    let (mut input, binding, mut display) = sample();
    input.user_message.clear();
    display.image_count = 1;
    display.kind = SessionEventKind::HumanCommand;
    display.source = SessionMessageSource::Sdable;
    display.display_text = Some("Review evidence".into());
    let prepared = PreparedAgentInput::new(input, binding, display.clone()).unwrap();
    assert!(prepared.text_blocks().unwrap().is_empty());
    let images = vec!["data:image/png;base64,aGVsbG8=".to_owned()];
    let blocks = prepared
        .content_blocks(AcpProviderId::Codex, &images, &[])
        .unwrap();
    assert_eq!(blocks.len(), 1);
    assert_eq!(blocks[0]["type"], "image");
    let event = display.to_session_event("user:images".into(), 1, "", &images);
    assert_eq!(event.content, "Review evidence");
    assert_eq!(event.images, images);
}

#[test]
fn ordered_image_blocks_keep_text_segments_around_each_image() {
    let (mut input, binding, mut display) = sample();
    input.user_message = "图片".into();
    display.image_count = 2;
    display.image_offsets = vec![0, 2];
    let preview = display.clone();
    let prepared = PreparedAgentInput::new(input, binding, display).unwrap();
    let images = vec![
        "data:image/png;base64,AA==".to_owned(),
        "data:image/png;base64,AQ==".to_owned(),
    ];
    let blocks = prepared
        .content_blocks(AcpProviderId::Codex, &images, &preview.image_offsets)
        .unwrap();
    assert_eq!(blocks.len(), 3);
    assert_eq!(blocks[0]["type"], "image");
    assert_eq!(blocks[1]["text"], "图片");
    assert_eq!(blocks[2]["type"], "image");
    assert_eq!(
        preview
            .to_session_event("user:order".into(), 1, "图片", &images)
            .image_offsets,
        vec![0, 2]
    );
}

#[test]
fn invalid_inputs_are_rejected_before_dispatch() {
    let (input, binding, mut display) = sample();
    display.display_text = Some("  ".into());
    assert!(PreparedAgentInput::new(input.clone(), binding.clone(), display).is_err());

    let mut display = AgentInputDisplay {
        kind: SessionEventKind::UserMessage,
        source: SessionMessageSource::Composer,
        display_text: None,
        human_input: None,
        image_count: 0,
        image_offsets: Vec::new(),
    };
    display.kind = SessionEventKind::AssistantMessage;
    assert!(PreparedAgentInput::new(input.clone(), binding.clone(), display).is_err());

    let mut empty = input.clone();
    empty.user_message.clear();
    assert!(
        PreparedAgentInput::new(
            empty,
            binding.clone(),
            AgentInputDisplay {
                kind: SessionEventKind::UserMessage,
                source: SessionMessageSource::Composer,
                display_text: None,
                human_input: None,
                image_count: 0,
                image_offsets: Vec::new(),
            },
        )
        .is_err()
    );

    let mut missing = binding;
    missing.turn_id.clear();
    assert!(
        PreparedAgentInput::new(
            input,
            missing,
            AgentInputDisplay {
                kind: SessionEventKind::UserMessage,
                source: SessionMessageSource::Composer,
                display_text: None,
                human_input: None,
                image_count: 0,
                image_offsets: Vec::new(),
            },
        )
        .is_err()
    );
}

#[test]
fn predefined_input_projects_the_same_segments_live_and_after_replay() {
    let (mut input, binding, mut display) = sample();
    let task = "按现有计划处理。";
    let human = "先看取消场景\n保持原范围";
    input.user_message = format!("{task}\n\n调整方向\n\n{human}");
    display.source = SessionMessageSource::Sdable;
    display.display_text = Some("调整方案".into());
    display.human_input = Some(PredefinedHumanInput {
        text: human.into(),
        task_bytes: Some(task.len()),
    });
    let prepared =
        PreparedAgentInput::new(input.clone(), binding.clone(), display.clone()).unwrap();
    let live = display.to_session_event(binding.user_event_id.clone(), 1, &input.user_message, &[]);
    let replayed_display: AgentInputDisplay = serde_json::from_value(
        prepared.supplement_meta()["sdable.com/input-claim"]["display"].clone(),
    )
    .unwrap();
    let replayed = replayed_display.to_session_event(
        binding.user_event_id.clone(),
        1,
        &input.user_message,
        &[],
    );
    assert_eq!(live.parts, replayed.parts);
    assert_eq!(live.content, "调整方案");
    assert_eq!(live.parts[0].text, task);
    assert_eq!(live.parts[1].text, human);
    display.human_input.as_mut().unwrap().task_bytes = Some(1);
    assert!(PreparedAgentInput::new(input, binding, display).is_err());
}
