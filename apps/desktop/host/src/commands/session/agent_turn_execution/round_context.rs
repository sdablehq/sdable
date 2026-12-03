use sdable_core::session_context::AgentInput;
use serde_json::{Value, json};

pub(super) fn apply(input: &mut AgentInput, round: Option<Value>) {
    let Some(mut round) = round else { return };
    if let Some(review) = round
        .get_mut("previousReview")
        .and_then(Value::as_object_mut)
        && let Some(original) = input.context.pointer("/rework/previousReview")
        && review
            .get("reviewSessionId")
            .and_then(Value::as_str)
            .is_some()
        && review.get("reviewSessionId") == original.get("reviewSessionId")
        && review.get("result").is_some()
        && review.get("result") == original.get("result")
    {
        review.remove("result");
        review.insert("resultPath".into(), json!("/rework/previousReview/result"));
    }
    input.context["workRound"] = round;
    input.instructions.push_str("\nUse workRound for prior work, review findings and saved Human decisions. previewContext.selection identifies the included services. Runtime observations come from previewContext.services. An unselected service's runtime availability is unknown from selection alone.");
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agent_runtime::{
        AcpPrompt, AgentInputBinding, AgentInputDisplay, PreparedAgentInput,
    };
    use sdable_core::session::{SessionEventKind, SessionMessageSource};

    #[test]
    fn provider_receives_one_formal_result_and_the_same_round_on_retry() {
        let result = json!({"codebase":{"approved":true},"verdicts":[]});
        let prior = json!({"reviewSessionId":"review-1","result":result});
        let round = json!({"roundId":"round-2","previousReview":prior});
        for (context, expected) in [
            (json!({}), Some(result.clone())),
            (json!({"rework":{"previousReview":prior}}), None),
        ] {
            let mut input = AgentInput {
                instructions: String::new(),
                user_message: "Continue".into(),
                context,
            };
            apply(&mut input, Some(round.clone()));
            let prepared = PreparedAgentInput::new(
                input,
                AgentInputBinding {
                    session_id: "worker".into(),
                    turn_id: "turn".into(),
                    user_event_id: "event".into(),
                },
                AgentInputDisplay {
                    kind: SessionEventKind::UserMessage,
                    source: SessionMessageSource::Composer,
                    display_text: None,
                    image_count: 0,
                    image_offsets: Vec::new(),
                    human_input: None,
                },
            )
            .unwrap();
            let blocks = prepared.text_blocks().unwrap();
            assert_eq!(prepared.text_blocks().unwrap(), blocks);
            assert_eq!(blocks[0]["text"], "Continue");
            let meta: Value = prepared.supplement_meta();
            let context = &meta["sdable.com/turn-supplement"]["context"];
            assert_eq!(context["workRound"]["roundId"], "round-2");
            let review = &context["workRound"]["previousReview"];
            assert_eq!(review.get("result"), expected.as_ref());
            if expected.is_none() {
                assert_eq!(
                    context.pointer(review["resultPath"].as_str().unwrap()),
                    Some(&result)
                );
            }
        }
    }
}
