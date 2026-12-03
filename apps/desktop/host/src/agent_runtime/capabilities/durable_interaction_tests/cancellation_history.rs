#![cfg(test)]
use super::*;

#[test]
fn cancelled_form_and_url_match_their_persisted_response() {
    for (index, value) in [
        json!({"kind":"form","arguments":{"message":"Supply a value","requestedSchema":{"type":"object","properties":{"value":{"type":"string","title":"Value"}},"required":["value"]}}}),
        json!({"kind":"url","arguments":{"message":"Review","url":"https://example.com/review"}}),
    ].into_iter().enumerate() {
        let (_dir, controller, guard, source) = fixture();
        guard.mark_running().unwrap();
        let payload: InteractionPayload = serde_json::from_value(value).unwrap();
        let submitted = agents::with_tool_invocation(Some(agents::ToolInvocation { invocation_id:format!("cancel-{index}"), session_id:source.as_str().into() }), || controller.submit_durable_interaction(source.as_str(), "turn:input", payload, false, None)).unwrap();
        let id = submitted["interactionId"].as_str().unwrap();
        let event = controller.respond_interaction(source.as_str(), id, json!({"action":"cancel","content":null})).unwrap();
        let store = controller.lock_session(&source).unwrap();
        let item = store.interaction(id).unwrap();
        assert_eq!(item.result, Some(InteractionResult::Ignored));
        assert_eq!(project(&item, &store).unwrap().history_text.as_deref(), Some(event.parts[0].text.as_str()));
    }
}
