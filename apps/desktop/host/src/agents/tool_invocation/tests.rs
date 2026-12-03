#![cfg(test)]
use super::*;

fn invocation(id: &str) -> Option<ToolInvocation> {
    Some(ToolInvocation {
        invocation_id: id.into(),
        session_id: "owner".into(),
    })
}

#[test]
fn invocation_scope_survives_nested_calls_and_cleans_up_panics() {
    with_tool_invocation(invocation("outer"), || {
        let failure = std::panic::catch_unwind(|| {
            with_tool_invocation(invocation("inner"), || {
                assert_eq!(current_tool_invocation(), invocation("inner"));
                panic!("handler failure");
            });
        });
        assert!(failure.is_err());
        assert_eq!(current_tool_invocation(), invocation("outer"));
        assert!(
            std::thread::spawn(current_tool_invocation)
                .join()
                .unwrap()
                .is_none()
        );
    });
    assert!(current_tool_invocation().is_none());
}

#[test]
fn bridge_identity_cannot_replace_the_authenticated_session() {
    let context = ToolInvocation::from_bridge(
        "actual-owner",
        &serde_json::json!({"invocationId":"stable-call", "sessionId":"forged"}),
    )
    .unwrap()
    .unwrap();
    assert_eq!(context.session_id, "actual-owner");
    assert_eq!(context.invocation_id, "stable-call");
    assert!(ToolInvocation::from_bridge("owner", &serde_json::json!({"invocationId":""})).is_err());
    assert!(ToolInvocation::from_bridge("owner", &serde_json::json!({"invocationId":42})).is_err());
}
