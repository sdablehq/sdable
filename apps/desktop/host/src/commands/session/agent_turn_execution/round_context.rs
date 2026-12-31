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
