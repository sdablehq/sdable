#![cfg(test)]
use super::*;

#[test]
fn prompt_producer_observation_records_the_delivered_answer() {
    let (_dir, controller, guard, source) = fixture();
    guard.mark_running().unwrap();
    let submitted = submit(&controller, &source, "prompt", false);
    let id = submitted["interactionId"].as_str().unwrap();
    controller
        .respond_interaction(
            source.as_str(),
            id,
            json!({"action":"decline","content":null}),
        )
        .unwrap();
    let input = sdable_core::session_context::AgentInput {
        instructions: String::new(),
        context: json!({"humanInteractions":controller.interaction_answers(&source).unwrap()}),
        user_message: String::new(),
    };
    let observation = crate::commands::agent_turn_execution::prompt_answer_observation(&input);
    controller
        .observe_interaction_delivery(
            &source,
            &TurnId::from("turn:input".to_owned()),
            &observation,
        )
        .unwrap();
    assert_eq!(
        controller
            .lock_session(&source)
            .unwrap()
            .interaction(id)
            .unwrap()
            .delivered_to_turn_id,
        Some(TurnId::from("turn:input".to_owned()))
    );
}

#[test]
fn ordinary_continuation_has_readable_result_without_internal_identity() {
    let (_dir, controller, guard, source) = fixture();
    guard.mark_running().unwrap();
    let submitted = submit(&controller, &source, "continuation", false);
    let id = submitted["interactionId"].as_str().unwrap();
    controller
        .respond_interaction(
            source.as_str(),
            id,
            json!({"action":"decline","content":null}),
        )
        .unwrap();
    let item = controller
        .lock_session(&source)
        .unwrap()
        .interaction(id)
        .unwrap();
    let body = crate::agent_runtime::SessionController::ordinary_continuation_content(&item)
        .unwrap()
        .unwrap();
    assert!(body.contains("https://example.com/review"));
    assert!(body.contains("declined"));
    assert!(!body.contains(id));
    assert!(serde_json::from_str::<Value>(&body).is_err());
    assert!(!body.contains("humanInteractions"));
}

#[test]
fn actual_prompt_preserves_continuation_identity_without_duplicating_answer() {
    let (_dir, controller, guard, source) = fixture();
    guard.mark_running().unwrap();
    let first = controller
        .submit_durable_interaction(
            source.as_str(),
            "turn:input",
            InteractionPayload::Url(UrlArgs {
                message: "Review this exact continuation".into(),
                url: "https://example.com/continuation".into(),
            }),
            false,
            Some("first"),
        )
        .unwrap();
    let second = submit(&controller, &source, "second", false);
    let first_id = first["interactionId"].as_str().unwrap();
    let second_id = second["interactionId"].as_str().unwrap();
    for (id, action) in [(first_id, "accept"), (second_id, "decline")] {
        controller
            .respond_interaction(source.as_str(), id, json!({"action":action,"content":null}))
            .unwrap();
    }
    let turn_id = TurnId::from("continue".to_owned());
    let item = {
        let mut store = controller.lock_session(&source).unwrap();
        let mut next = store.clone();
        let item = next
            .record_interaction_continuation(
                first_id,
                sdable_core::session::InteractionContinuation {
                    command_id: SessionController::interaction_continuation_command(first_id),
                    turn_id: Some(turn_id.clone()),
                    error: None,
                },
            )
            .unwrap();
        store.persist(next).unwrap();
        item
    };
    let body = crate::agent_runtime::SessionController::ordinary_continuation_content(&item)
        .unwrap()
        .unwrap();
    let answers = controller.interaction_answers(&source).unwrap();
    let mut input = sdable_core::session_context::AgentInput {
        instructions: String::new(),
        context: json!({"humanInteractions":answers}),
        user_message: body.clone(),
    };
    let original = input.context.clone();
    let observation =
        crate::commands::agent_turn_execution::prepare_interaction_input(&mut input, Some(&item))
            .unwrap();
    assert!(input.user_message.contains(first_id));
    let remaining = input.context["humanInteractions"].as_array().unwrap();
    assert_eq!(remaining.len(), 2);
    let exact = remaining
        .iter()
        .find(|answer| answer["interactionId"] == first_id)
        .unwrap();
    assert_eq!(exact["request"], item.payload);
    assert_eq!(exact["result"], serde_json::to_value(&item.result).unwrap());
    assert!(
        remaining
            .iter()
            .any(|answer| answer["interactionId"] == second_id)
    );
    assert_eq!(
        observation["data"]["humanInteractions"],
        input.context["humanInteractions"]
    );
    let binding = crate::agent_runtime::AgentInputBinding {
        session_id: source.as_str().into(),
        turn_id: turn_id.as_str().into(),
        user_event_id: "user:continue".into(),
    };
    let display = crate::agent_runtime::AgentInputDisplay {
        image_offsets: Vec::new(),
        kind: sdable_core::session::SessionEventKind::UserMessage,
        source: sdable_core::session::SessionMessageSource::Sdable,
        display_text: None,
        human_input: None,
        image_count: 0,
    };
    use crate::agent_runtime::AcpPrompt;
    let prepared =
        crate::agent_runtime::PreparedAgentInput::new(input.clone(), binding, display).unwrap();
    let prompt = prepared.text_blocks().unwrap();
    let meta: Value = prepared.supplement_meta();
    assert_eq!(meta["sdable.com/turn-supplement"]["context"], input.context);
    assert_eq!(prompt[0]["text"], input.user_message);
    assert!(
        !serde_json::to_string(&prompt)
            .unwrap()
            .contains("https://example.com/continuation"),
        "the saved answer stays out of the user-visible prompt"
    );
    assert_eq!(
        meta.to_string()
            .matches("https://example.com/continuation")
            .count(),
        1
    );

    use sdable_core::session::{QueueMessageState, QueuedMessage, QueuedMessageInput};
    let queued_input = QueuedMessageInput {
        image_offsets: Vec::new(),
        intent_snapshot: None,
        model: "model".into(),
        reasoning_effort: None,
        service_tier: None,
        content: body.clone(),
        images: vec![],
        output_locale: "en-US".into(),
        permission_mode: "requestApproval".into(),
    };
    let steered = controller
        .prepare_steering_input(
            &source,
            &QueuedMessage {
                structured: None,
                turn_id: turn_id.clone(),
                transcript_sequence: None,
                input: queued_input.clone(),
                original_input: queued_input,
                original_input_digest: String::new(),
                revision: 0,
                state: QueueMessageState::Steering,
            },
        )
        .unwrap();
    let steering_prompt = steered.text_blocks().unwrap();
    let steering_meta: Value = steered.supplement_meta();
    let claim = &meta["sdable.com/input-claim"];
    assert_eq!(steering_prompt[0]["text"], prompt[0]["text"]);
    assert_eq!(
        steering_meta["sdable.com/input-claim"]["turnId"],
        claim["turnId"]
    );
    assert_eq!(
        steering_meta["sdable.com/input-claim"]["display"]["source"],
        "sdable"
    );
    assert_eq!(
        steering_meta["sdable.com/turn-supplement"]["context"],
        meta["sdable.com/turn-supplement"]["context"]
    );
    assert_eq!(steered.interaction_observation(), Some(observation));
    let mut already_delivered = sdable_core::session_context::AgentInput {
        instructions: String::new(),
        context: json!({"humanInteractions":[]}),
        user_message: body.clone(),
    };
    crate::commands::agent_turn_execution::prepare_interaction_input(
        &mut already_delivered,
        Some(&item),
    )
    .unwrap();
    assert_eq!(
        already_delivered.context["humanInteractions"],
        json!([exact])
    );
    let mut legacy = sdable_core::session_context::AgentInput {
        instructions: String::new(),
        context: original.clone(),
        user_message: "old queued input".into(),
    };
    crate::commands::agent_turn_execution::prepare_interaction_input(&mut legacy, Some(&item))
        .unwrap();
    assert_eq!(legacy.context, original);
    let mut special = item.clone();
    special.kind = InteractionKind::DefinitionRevision;
    let mut special_input = sdable_core::session_context::AgentInput {
        instructions: String::new(),
        context: original.clone(),
        user_message: body,
    };
    crate::commands::agent_turn_execution::prepare_interaction_input(
        &mut special_input,
        Some(&special),
    )
    .unwrap();
    assert_eq!(special_input.context, original);
}

#[test]
fn agent_answer_selection_excludes_legacy_definition_decisions() {
    let (_dir, controller, guard, source) = fixture();
    guard.mark_running().unwrap();
    let turn = TurnId::from("turn:input".to_owned());
    let submitted = submit(&controller, &source, "ordinary", false);
    let ordinary_id = submitted["interactionId"].as_str().unwrap();
    controller
        .respond_interaction(
            source.as_str(),
            ordinary_id,
            json!({"action":"decline","content":null}),
        )
        .unwrap();

    controller
        .with_session_owned(&source, |store| {
            let mut next = store.clone();
            let payload = serde_json::to_value(InteractionPayload::DefinitionRevision(
                DefinitionRevisionArgs {
                    proposal_revision: 1,
                    proposal_fingerprint: "a".repeat(64),
                    submission_fingerprint: "b".repeat(64),
                    plan_id: None,
                    version_id: None,
                },
            ))?;
            for (id, result) in [
                (
                    "old-accepted",
                    InteractionResult::Answered {
                        response: json!({"action":"accept","content":null}),
                    },
                ),
                (
                    "old-declined",
                    InteractionResult::Answered {
                        response: json!({"action":"decline","content":null}),
                    },
                ),
                ("old-ignored", InteractionResult::Ignored),
            ] {
                let request = next.submit_interaction(
                    id,
                    &source,
                    Some(&turn),
                    InteractionKind::DefinitionRevision,
                    payload.clone(),
                    false,
                )?;
                next.process_interaction(id, request.revision, result)?;
            }
            next.record_interaction_delivery("old-accepted", &turn)?;
            store.persist(next)?;
            Ok(())
        })
        .unwrap();

    let snapshot = controller.read_session(&source).unwrap();
    let expected = json!([SessionController::interaction_answer_projection(
        &snapshot.interaction(ordinary_id).unwrap()
    )
    .unwrap()]);
    assert_eq!(
        controller
            .interaction_answers_from(&snapshot, &source)
            .unwrap(),
        expected
    );
    assert_eq!(
        controller.undelivered_interaction_answers(&source).unwrap(),
        expected
    );
    controller
        .observe_interaction_delivery(
            &source,
            &turn,
            &json!({"data":{"humanInteractions": expected}}),
        )
        .unwrap();
    assert_eq!(
        controller.undelivered_interaction_answers(&source).unwrap(),
        json!([])
    );
    assert_eq!(controller.interaction_answers(&source).unwrap(), expected);
    assert_eq!(
        controller
            .read_session(&source)
            .unwrap()
            .interaction("old-accepted")
            .unwrap()
            .delivered_to_turn_id,
        Some(turn)
    );
}
