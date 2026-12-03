#![cfg(test)]
use super::*;
use serde_json::json;

fn session_update(session: &str, update: Value) -> Value {
    json!({
        "jsonrpc": "2.0",
        "method": "session/update",
        "params": {"sessionId": session, "update": update}
    })
}

fn air_warning(retrying: Option<bool>, title: &str) -> Value {
    air_warning_with("service", retrying, title, None)
}

fn air_warning_with(
    category: &str,
    retrying: Option<bool>,
    title: &str,
    details: Option<&str>,
) -> Value {
    session_update(
        "session",
        json!({
            "sessionUpdate": "session_info_update",
            "_meta": {"jetbrains": {"air": {"sessionFailure": {
                "id": "turn-id:error",
                "revision": 1,
                "category": category,
                "severity": "warning",
                "title": title,
                "details": details,
                "actions": [],
                "retrying": retrying,
            }}}}
        }),
    )
}


fn applied(
    observation: &mut dyn ProviderRetryObservation,
    snapshot: &mut AgentTurnSnapshot,
    notification: &Value,
) -> bool {
    observation.apply(snapshot, notification) != ProviderObservationChange::Unchanged
}

fn notice_text(snapshot: &AgentTurnSnapshot) -> Option<&str> {
    snapshot
        .parts
        .iter()
        .find(|part| part.id.starts_with("acp:notice:"))
        .map(|part| part.text.as_str())
}

#[test]
fn codex_retry_requires_the_native_will_retry_marker_and_clears_on_progress() {
    let mut observation = codex(Some("1.12.0-sdable.6"), "session").unwrap();
    let mut snapshot = AgentTurnSnapshot::default();
    assert!(applied(&mut *observation, &mut snapshot, &air_warning(Some(true), "Reconnecting")));
    assert_eq!(
        snapshot.internal_retry,
        Some(InternalRetry {
            reason: "Reconnecting".into(),
            attempt: None,
            max_attempts: None,
            next_retry_at: None,
        })
    );
    assert!(
        notice_text(&snapshot).is_none(),
        "a retry wait is not assistant prose"
    );
    assert!(!applied(&mut *observation, &mut snapshot, &air_warning(Some(true), "Reconnecting")));
    assert!(applied(&mut *observation, 
        &mut snapshot,
        &air_warning_with("unknown", None, "Heads up: long thread", Some("Details"))
    ));
    assert_eq!(
        notice_text(&snapshot),
        Some("Heads up: long thread — Details"),
        "declaring typed failures must keep ordinary warnings visible"
    );
    assert!(
        snapshot.internal_retry.is_some(),
        "a warning does not end the retry wait"
    );
    assert!(!applied(&mut *observation, 
        &mut snapshot,
        &air_warning_with("unknown", None, "Heads up: long thread", Some("Details"))
    ));
    assert_eq!(
        snapshot
            .parts
            .iter()
            .filter(|part| part.id.starts_with("acp:notice:"))
            .count(),
        1
    );
    assert!(applied(&mut *observation, 
        &mut snapshot,
        &session_update(
            "session",
            json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": "继续"}})
        )
    ));
    assert!(snapshot.internal_retry.is_none());
}

#[test]
fn codex_other_sessions_and_unverified_versions_do_not_produce_retry_state() {
    assert!(codex(Some("1.12.0"), "session").is_some());
    let mut observation = codex(Some("1.12.0-sdable.6"), "session").unwrap();
    let mut snapshot = AgentTurnSnapshot::default();
    let mut other = air_warning(Some(true), "Reconnecting");
    other["params"]["sessionId"] = json!("other");
    assert!(!applied(&mut *observation, &mut snapshot, &other));
    assert!(snapshot.internal_retry.is_none());
    assert!(codex(Some("1.11.9"), "session").is_none());
    assert!(codex(None, "session").is_none());
}

#[test]
fn codex_without_the_retry_marker_keeps_typed_warnings_visible() {
    for version in ["1.12.0", "1.12.0-sdable.5"] {
        let mut observation = codex(Some(version), "session").unwrap();
        let mut snapshot = AgentTurnSnapshot::default();
        assert!(applied(
            &mut *observation,
            &mut snapshot,
            &air_warning(Some(true), "Reconnecting")
        ));
        assert!(snapshot.internal_retry.is_none());
        assert_eq!(notice_text(&snapshot), Some("Reconnecting"));
        assert!(
            applied(
                &mut *observation,
                &mut snapshot,
                &air_warning_with("unknown", None, "Config warning", Some("details"))
            ),
            "ordinary typed warnings stay visible for {version}"
        );
        assert_eq!(notice_text(&snapshot), Some("Config warning — details"));
    }
}

#[test]
fn claude_uses_the_explicit_api_retry_message_including_structured_progress() {
    let mut observation = claude(Some("0.79.0"), "session").unwrap();
    let mut snapshot = AgentTurnSnapshot::default();
    let retry_message = json!({
        "jsonrpc": "2.0",
        "method": "_claude/sdkMessage",
        "params": {"sessionId": "session", "message": {
            "type": "system",
            "subtype": "api_retry",
            "attempt": 2,
            "max_retries": 4,
            "retry_delay_ms": 500,
            "error_status": 429,
            "error": "rate_limit_error"
        }}
    });
    assert!(applied(&mut *observation, &mut snapshot, &retry_message));
    assert_eq!(
        snapshot.internal_retry,
        Some(InternalRetry {
            reason: "rate_limit_error".into(),
            attempt: Some(2),
            max_attempts: Some(4),
            next_retry_at: None,
        })
    );
    assert!(!applied(&mut *observation, 
        &mut snapshot,
        &air_warning_with("rate_limited", None, "Retrying Claude, attempt 2 of 4.", None)
    ));
    assert!(notice_text(&snapshot).is_none());
    assert!(applied(&mut *observation, 
        &mut snapshot,
        &session_update(
            "session",
            json!({"sessionUpdate": "tool_call", "toolCallId": "tool", "title": "Read"})
        )
    ));
    assert!(snapshot.internal_retry.is_none());
    assert!(applied(&mut *observation, &mut snapshot, &retry_message));
    assert!(snapshot.internal_retry.is_some());
    assert!(applied(&mut *observation, 
        &mut snapshot,
        &session_update(
            "session",
            json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": "恢复"}})
        )
    ));
    assert!(snapshot.internal_retry.is_none());
}

#[test]
fn claude_session_advisory_remains_visible_and_is_not_a_retry() {
    let mut observation = claude(Some("0.79.0"), "session").unwrap();
    let mut snapshot = AgentTurnSnapshot::default();
    assert!(applied(&mut *observation, 
        &mut snapshot,
        &air_warning_with(
            "advisory",
            None,
            "**Model fallback:** original model declined; retried with fallback",
            Some("Explanation"),
        )
    ));
    assert_eq!(
        notice_text(&snapshot),
        Some("**Model fallback:** original model declined; retried with fallback — Explanation")
    );
    assert!(snapshot.internal_retry.is_none());
}

#[test]
fn claude_auth_recheck_and_unverified_versions_are_not_retries() {
    let mut observation = claude(Some("0.79.0"), "session").unwrap();
    let mut snapshot = AgentTurnSnapshot::default();
    let auth_recheck = json!({
        "jsonrpc": "2.0",
        "method": "_claude/sdkMessage",
        "params": {"sessionId": "session", "message": {
            "type": "system", "subtype": "api_retry", "attempt": 1,
            "max_retries": 1, "error_status": 401, "error": "authentication_error"
        }}
    });
    assert!(!applied(&mut *observation, &mut snapshot, &auth_recheck));
    assert!(snapshot.internal_retry.is_none());
    assert!(claude(Some("0.78.9"), "session").is_none());
    assert!(claude(None, "session").is_none());
}

#[test]
fn opencode_releases_have_no_verified_retry_observation() {
    for version in [None, Some("1.19.5"), Some("2.1.0")] {
        let provider = super::super::provider_definition(super::super::AcpProviderId::OpenCode);
        let capabilities = super::super::ConnectionCapabilities::negotiate(
            &json!({"agentInfo":{"version":version}}),
            provider,
        );
        assert!(
            provider
                .local
                .begin_retry_observation(&capabilities, "session")
                .is_none(),
            "an unverified OpenCode contract must keep the ordinary path ({version:?})"
        );
    }
}

#[test]
fn cursor_and_custom_never_infer_retry_state() {
    for provider in [
        super::super::AcpProviderId::Cursor,
        super::super::AcpProviderId::Custom,
    ] {
        for version in [None, Some("1.0.0"), Some("99.0.0")] {
            let provider = super::super::provider_definition(provider);
            let capabilities = super::super::ConnectionCapabilities::negotiate(
                &json!({"agentInfo":{"version":version}}),
                provider,
            );
            assert!(
                provider
                    .local
                    .begin_retry_observation(&capabilities, "session")
                    .is_none()
            );
        }
    }
}

#[test]
fn terminal_failure_settles_even_when_the_explicit_error_has_no_title() {
    let response = json!({
        "stopReason": "end_turn",
        "_meta": {"jetbrains": {"air": {"sessionFailure": {
            "id": "turn-id:error",
            "category": "service",
            "severity": "error",
            "title": "Connection to Codex was lost",
            "details": "after two attempts",
            "actions": ["retry"]
        }}}}
    });
    let error = terminal_failure(&response).expect("explicit terminal failure");
    assert_eq!(
        error.as_error().to_string(),
        "Connection to Codex was lost — after two attempts"
    );
    assert!(
        error
            .as_error()
            .source()
            .is_some_and(|context| context.to_string() == "category=service; id=turn-id:error")
    );

    let mut warning = response.clone();
    warning["_meta"]["jetbrains"]["air"]["sessionFailure"]["severity"] = json!("warning");
    assert!(terminal_failure(&warning).is_none());

    let mut untitled = response.clone();
    untitled["_meta"]["jetbrains"]["air"]["sessionFailure"]["title"] = json!(" ");
    let details_only = terminal_failure(&untitled).expect("details keep the source diagnosis");
    assert_eq!(details_only.as_error().to_string(), "after two attempts");

    let mut anonymous = response;
    anonymous["_meta"]["jetbrains"]["air"]["sessionFailure"]["title"] = json!(" ");
    anonymous["_meta"]["jetbrains"]["air"]["sessionFailure"]["details"] = Value::Null;
    let fallback = terminal_failure(&anonymous).expect("explicit error never becomes success");
    assert_eq!(
        fallback.as_error().to_string(),
        "Agent reported a terminal failure"
    );
    assert!(terminal_failure(&json!({"stopReason": "end_turn"})).is_none());
}
