#![cfg(test)]
use super::*;
use crate::agent_runtime::agent_input::PreparedAgentInput;
use serde_json::json;

fn prompt(body: &str) -> &str {
    body
}

#[test]
fn ordered_image_positions_are_rejected_before_dispatch() {
    let error = build_prompt(
        &prompt("hello"),
        &["data:image/png;base64,AA==".into()],
        &[2],
    )
    .unwrap_err();
    assert!(
        error
            .as_error()
            .to_string()
            .contains("ordered image positions")
    );
}

#[test]
fn images_are_carried_as_sdk_image_payloads() {
    let (text, images) = build_prompt(
        &prompt("hello"),
        &["data:image/png;base64,AA==".into()],
        &[],
    )
    .unwrap();
    assert_eq!(text, "hello");
    assert_eq!(images, vec![json!({"mimeType":"image/png","data":"AA=="})]);
}

#[test]
fn non_data_image_is_rejected() {
    let error =
        build_prompt(&prompt("hello"), &["https://example.com/a.png".into()], &[]).unwrap_err();
    assert!(error.as_error().to_string().contains("data URL"));
}

#[test]
fn sdable_frame_precedes_the_visible_user_body() {
    let input = PreparedAgentInput::new(
        sdable_core::session_context::AgentInput {
            instructions: "do it".into(),
            context: json!({"a": 1}),
            user_message: "\nvisible body".into(),
        },
        super::super::agent_input::AgentInputBinding {
            session_id: "session".into(),
            turn_id: "turn".into(),
            user_event_id: "user:turn".into(),
        },
        super::super::agent_input::AgentInputDisplay {
            kind: sdable_core::session::SessionEventKind::UserMessage,
            source: sdable_core::session::SessionMessageSource::Composer,
            display_text: None,
            image_count: 0,
            image_offsets: Vec::new(),
            human_input: None,
        },
    )
    .unwrap();
    let (text, _) = build_prompt(&input, &[], &[]).unwrap();
    assert!(text.starts_with("<sdable>"));
    assert!(text.ends_with("\nvisible body"));
    let frame = text.split_once("</sdable>").unwrap();
    assert!(frame.0.contains("\"sessionId\":\"session\""));
    assert!(frame.0.contains("\"turnId\":\"turn\""));
    assert_eq!(frame.1, "\n\nvisible body");
}

#[test]
fn catalog_keeps_reasoning_and_speed_dimensions_only() {
    let models = json!({"models":[{
        "id":"composer-2",
        "displayName":"Composer 2",
        "parameters":[
            {"id":"effort","displayName":"Reasoning","values":[{"value":"low"},{"value":"high"}]},
            {"id":"ctx","displayName":"Context","values":[{"value":"large"}]},
            {"id":"tier","displayName":"Speed","values":[{"value":"standard"},{"value":"fast"}]}
        ],
        "variants":[
            {"params":[{"id":"effort","value":"high"},{"id":"ctx","value":"large"},{"id":"tier","value":"fast"}],"displayName":"High fast","isDefault":true}
        ]
    }]});
    let options = parse_cursor_models(&models).unwrap();
    assert_eq!(options.len(), 1);
    assert_eq!(options[0].id, "composer-2");
    assert_eq!(options[0].supported_reasoning_efforts, vec!["low", "high"]);
    assert_eq!(options[0].default_reasoning_effort.as_deref(), Some("high"));
    assert_eq!(options[0].supported_service_tiers, vec!["standard", "fast"]);
    assert_eq!(options[0].default_service_tier.as_deref(), Some("fast"));
    assert!(options[0].is_default);
}

#[test]
fn speed_encoded_in_model_identity_has_no_service_dimension() {
    let models = json!({"models":[{
        "id":"composer-2-fast",
        "displayName":"Composer 2 Fast",
        "parameters":[{"id":"effort","values":[{"value":"high"}]}]
    }]});
    let options = parse_cursor_models(&models).unwrap();
    assert_eq!(options[0].id, "composer-2-fast");
    assert!(options[0].supported_service_tiers.is_empty());
    assert_eq!(options[0].default_service_tier, None);
}

#[test]
fn empty_catalog_is_rejected() {
    assert!(parse_cursor_models(&json!({"models":[]})).is_err());
    assert!(parse_cursor_models(&json!({})).is_err());
}
