#![cfg(test)]
use super::*;
use crate::agent_runtime::session_controller::user_input::tests::fixture;

#[test]
fn native_answer_is_once_only_and_never_creates_durable_answer_or_message() {
    let (_directory, controller, _guard, session) = fixture();
    let deliveries = Arc::new(AtomicU64::new(0));
    let observed = deliveries.clone();
    let cancel = controller.request_native_elicitation(session.as_str(), "turn:input", agents::AgentElicitationRequest {
        tool_call_id: Some("real-tool".into()),
        payload: json!({"kind":"form","arguments":{"message":"选择数量","requestedSchema":{"type":"object","properties":{"count":{"type":"integer","title":"数量","minimum":1}},"required":["count"]}}}),
    }, Box::new(move |response| { assert_eq!(response["content"]["count"], 2); observed.fetch_add(1, Ordering::SeqCst); Ok(()) })).unwrap();
    let request = controller
        .pending_interaction(session.as_str())
        .unwrap()
        .unwrap();
    assert!(
        controller
            .respond_native_elicitation(
                session.as_str(),
                &request.request_id,
                json!({"action":"accept","content":{"count":0}})
            )
            .is_err()
    );
    assert_eq!(deliveries.load(Ordering::SeqCst), 0);
    assert!(
        controller
            .pending_interaction(session.as_str())
            .unwrap()
            .is_some()
    );
    controller
        .respond_native_elicitation(
            session.as_str(),
            &request.request_id,
            json!({"action":"accept","content":{"count":2}}),
        )
        .unwrap();
    assert_eq!(deliveries.load(Ordering::SeqCst), 1);
    assert!(
        controller
            .respond_native_elicitation(
                session.as_str(),
                &request.request_id,
                json!({"action":"cancel"})
            )
            .is_err()
    );
    assert!(
        controller
            .lock_session(&session)
            .unwrap()
            .interaction_responses_for_session(&session)
            .is_empty()
    );
    cancel();
}
