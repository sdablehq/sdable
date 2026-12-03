#![cfg(test)]
use super::*;
use crate::agent_runtime::{AcpPrompt, AgentInputBinding, PreparedAgentInput, SessionController};
use sdable_core::session::{InteractionContinuation, InteractionResult};
use sdable_core::session_context::AgentInput;

#[test]
fn continuation_answers_are_supplied_as_hidden_context_not_user_text() {
    let mut store = SessionStore::default();
    let id = session(&mut store, "continuation details");
    let continuing_id = "with-context:request".to_owned();
    let earlier_id = "with-context:earlier".to_owned();
    let mut answers = Vec::new();
    for (interaction_id, message, action) in [
        (&continuing_id, "Review the continuation", "accept"),
        (&earlier_id, "Review the earlier decision", "decline"),
    ] {
        let item = store
            .submit_interaction(
                interaction_id,
                &id,
                None,
                InteractionKind::Url,
                json!({"kind":"url", "arguments":{"message":message, "url":"https://example.com/review"}}),
                true,
            )
            .unwrap();
        let item = store
            .process_interaction(
                interaction_id,
                item.revision,
                InteractionResult::Answered {
                    response: json!({"action":action, "content":null}),
                },
            )
            .unwrap();
        answers.push(SessionController::interaction_answer_projection(&item).unwrap());
    }
    let item = store
        .record_interaction_continuation(
            &continuing_id,
            InteractionContinuation {
                command_id: SessionController::interaction_continuation_command(&continuing_id),
                turn_id: Some(TurnId::from("with-context".to_owned())),
                error: None,
            },
        )
        .unwrap();
    let body = SessionController::ordinary_continuation_content(&item)
        .unwrap()
        .unwrap();
    let display = AgentInputDisplay {
        image_offsets: Vec::new(),
        source: SessionMessageSource::Sdable,
        ..composer(0)
    };
    let mut input = AgentInput {
        instructions: "Test instructions".into(),
        context: json!({"humanInteractions":answers, "unrelated":"DO NOT PROJECT"}),
        user_message: body.clone(),
    };
    SessionController::prepare_interaction_continuation(&mut input, Some(&item)).unwrap();
    let expected = input.context["humanInteractions"].clone();
    let expected_body = input.user_message.clone();
    assert!(expected_body.contains(&continuing_id));
    let prepared = PreparedAgentInput::new(
        input,
        AgentInputBinding {
            session_id: id.as_str().to_owned(),
            turn_id: "with-context".to_owned(),
            user_event_id: "user:with-context".to_owned(),
        },
        display,
    )
    .unwrap();
    let blocks = prepared.text_blocks().unwrap();
    let text = blocks
        .iter()
        .filter_map(|block| block["text"].as_str())
        .collect::<String>();
    assert_eq!(text, expected_body);
    let supplement = prepared.supplement_meta();
    assert_eq!(
        supplement["sdable.com/turn-supplement"]["context"]["humanInteractions"],
        expected
    );
    assert_eq!(
        supplement["sdable.com/turn-supplement"]["context"]["unrelated"],
        "DO NOT PROJECT"
    );
}
