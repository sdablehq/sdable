#![cfg(test)]
use super::*;
use connection_capabilities::{
    CapabilityFact, CapabilityStatus, ConnectionCapabilities, ConnectionCapability,
};
use sdable_core::error::ErrorInput;
use sdable_core::session::SessionActivityKind;

fn update(value: Value) -> Value {
    json!({"method":"session/update", "params":{"update":value}})
}
fn review(status: &str) -> Value {
    json!({"reviewId":"review-1", "targetItemId":"command-1", "review":{"status":status}, "action":{"type":"shell"}})
}

#[test]
fn internal_activity_kind_preserves_updates_and_approval_failure_recovery() {
    let mut snapshot = AgentTurnSnapshot::default();
    for status in ["inProgress", "denied", "approved"] {
        let payload = update(
            json!({"sessionUpdate":"tool_call", "toolCallId":"guardian_assessment:review-1", "title":"Guardian Review", "kind":"think", "rawInput":review(status), "status":if status == "inProgress" {"in_progress"} else if status == "denied" {"failed"} else {"completed"}}),
        );
        apply_acp_session_update(&mut snapshot, &payload, AcpProviderId::Codex).unwrap();
        assert_eq!(snapshot.parts.len(), 1);
        assert_eq!(
            snapshot.parts[0].activity_kind,
            Some(SessionActivityKind::ApprovalReview)
        );
        assert_eq!(
            snapshot.parts[0].status,
            if status == "inProgress" {
                SessionMessagePartStatus::Running
            } else if status == "denied" {
                SessionMessagePartStatus::Failed
            } else {
                SessionMessagePartStatus::Complete
            }
        );
        let progress = update(
            json!({"sessionUpdate":"tool_call_update", "toolCallId":"guardian_assessment:review-1", "rawOutput":review(status)}),
        );
        apply_acp_session_update(&mut snapshot, &progress, AcpProviderId::Codex).unwrap();
        assert_eq!(
            snapshot.parts[0].activity_kind,
            Some(SessionActivityKind::ApprovalReview)
        );
    }
    let mut only_completed = AgentTurnSnapshot::default();
    let mut standalone_review = review("timedOut");
    standalone_review["targetItemId"] = Value::Null;
    apply_acp_session_update(&mut only_completed, &update(json!({"sessionUpdate":"tool_call_update", "toolCallId":"guardian_assessment:review-1", "rawOutput":standalone_review, "status":"failed"})), AcpProviderId::Codex).unwrap();
    assert_eq!(
        only_completed.parts[0].activity_kind,
        Some(SessionActivityKind::ApprovalReview)
    );
    assert_eq!(
        only_completed.parts[0].status,
        SessionMessagePartStatus::Failed
    );
}

#[test]
fn internal_activity_kind_uses_standard_kind_not_titles_or_foreign_metadata() {
    for provider in [AcpProviderId::Codex, AcpProviderId::Claude] {
        let mut snapshot = AgentTurnSnapshot::default();
        apply_acp_session_update(&mut snapshot, &update(json!({"sessionUpdate":"tool_call", "toolCallId":"ordinary", "title":"Guardian Review"})), provider).unwrap();
        assert_eq!(snapshot.parts[0].activity_kind, None);
        apply_acp_session_update(&mut snapshot, &update(json!({"sessionUpdate":"tool_call_update", "toolCallId":"ordinary", "kind":"think"})), provider).unwrap();
        assert_eq!(snapshot.parts[0].activity_kind, None);
        assert_eq!(
            snapshot.parts[0]
                .tool_data
                .as_ref()
                .and_then(|data| data.kind),
            Some(sdable_core::session::SessionToolKind::Think)
        );
        apply_acp_session_update(&mut snapshot, &update(json!({"sessionUpdate":"tool_call_update", "toolCallId":"ordinary", "status":"completed"})), provider).unwrap();
        assert_eq!(snapshot.parts[0].activity_kind, None);
        apply_acp_session_update(&mut snapshot, &update(json!({"sessionUpdate":"tool_call_update", "toolCallId":"ordinary", "kind":"future"})), provider).unwrap();
        assert_eq!(snapshot.parts[0].activity_kind, None);
        assert_eq!(
            snapshot.parts[0]
                .tool_data
                .as_ref()
                .and_then(|data| data.kind),
            Some(sdable_core::session::SessionToolKind::Unknown)
        );
    }
    let payload = update(
        json!({"sessionUpdate":"tool_call", "toolCallId":"guardian_assessment:review-1", "rawInput":review("approved")}),
    );
    let mut foreign = AgentTurnSnapshot::default();
    apply_acp_session_update(&mut foreign, &payload, AcpProviderId::Claude).unwrap();
    assert_eq!(foreign.parts[0].activity_kind, None);
}

#[test]
fn context_compaction_retains_identity_through_updates_and_recovery() {
    for provider in [AcpProviderId::Codex, AcpProviderId::Claude] {
        let mut snapshot = AgentTurnSnapshot::default();
        for status in ["in_progress", "completed"] {
            let mut payload = json!({"sessionUpdate":"tool_call_update", "toolCallId":"compact-1", "status":status});
            if snapshot.parts.is_empty() {
                payload["sessionUpdate"] = json!("tool_call");
                payload["title"] = json!("Localized Provider title");
                payload["kind"] = json!("think");
                payload["_meta"] = json!({"contextCompaction":{"version":1}});
            }
            apply_acp_session_update(&mut snapshot, &update(payload), provider).unwrap();
            assert_eq!(snapshot.parts.len(), 1);
            let part = &snapshot.parts[0];
            assert_eq!(part.id, "compact-1");
            assert_eq!(
                part.activity_kind,
                Some(SessionActivityKind::ContextCompaction)
            );
            assert_eq!(part.tool_name.as_deref(), Some("Localized Provider title"));
            assert_eq!(
                part.tool_data.as_ref().unwrap().kind,
                Some(sdable_core::session::SessionToolKind::Think)
            );
            assert_eq!(
                part.status,
                if status == "completed" {
                    SessionMessagePartStatus::Complete
                } else {
                    SessionMessagePartStatus::Running
                }
            );
        }
        let mut failed = AgentTurnSnapshot::default();
        apply_acp_session_update(&mut failed, &update(json!({"sessionUpdate":"tool_call", "toolCallId":"failed", "status":"in_progress", "_meta":{"contextCompaction":{"version":1}}})), provider).unwrap();
        apply_acp_session_update(&mut failed, &update(json!({"sessionUpdate":"tool_call_update", "toolCallId":"failed", "status":"failed", "rawOutput":{"error":"network interrupted"}})), provider).unwrap();
        assert_eq!(failed.parts.len(), 1);
        assert_eq!(
            failed.parts[0].activity_kind,
            Some(SessionActivityKind::ContextCompaction)
        );
        assert_eq!(failed.parts[0].status, SessionMessagePartStatus::Failed);
        assert!(
            failed.parts[0]
                .result
                .as_deref()
                .unwrap()
                .contains("network interrupted")
        );
        let mut completed = AgentTurnSnapshot::default();
        apply_acp_session_update(&mut completed, &update(json!({"sessionUpdate":"tool_call_update", "toolCallId":"replay", "status":"completed", "_meta":{"contextCompaction":{"version":1}}})), provider).unwrap();
        assert_eq!(
            completed.parts[0].activity_kind,
            Some(SessionActivityKind::ContextCompaction)
        );
        assert_eq!(
            completed.parts[0].status,
            SessionMessagePartStatus::Complete
        );
    }
}

#[test]
fn context_compaction_never_uses_titles_foreign_or_unknown_metadata() {
    for provider in [
        AcpProviderId::Codex,
        AcpProviderId::Claude,
        AcpProviderId::Cursor,
        AcpProviderId::OpenCode,
        AcpProviderId::Custom,
    ] {
        for meta in [
            Value::Null,
            json!({}),
            json!({"contextCompaction":true}),
            json!({"contextCompaction":{"version":2}}),
            json!({"contextCompaction":{"version":"1"}}),
            json!({"contextCompaction":{"version":1}}),
        ] {
            let mut snapshot = AgentTurnSnapshot::default();
            let payload = update(
                json!({"sessionUpdate":"tool_call", "toolCallId":"ordinary", "title":"Compact conversation", "kind":"think", "status":"failed", "rawOutput":{"error":"preserve me"}, "_meta":meta}),
            );
            apply_acp_session_update(&mut snapshot, &payload, provider).unwrap();
            let expected = matches!(provider, AcpProviderId::Codex | AcpProviderId::Claude)
                && meta == json!({"contextCompaction":{"version":1}});
            assert_eq!(snapshot.parts[0].activity_kind.is_some(), expected);
            assert_eq!(snapshot.parts[0].status, SessionMessagePartStatus::Failed);
            assert!(
                snapshot.parts[0]
                    .result
                    .as_ref()
                    .unwrap()
                    .contains("preserve me")
            );
        }
    }
}

#[test]
fn successful_turn_requires_a_compaction_terminal_event() {
    for provider in [AcpProviderId::Codex, AcpProviderId::Claude] {
        let mut snapshot = AgentTurnSnapshot::default();
        for (id, activity) in [("unfinished", true), ("ordinary", false)] {
            let mut payload = json!({"sessionUpdate":"tool_call", "toolCallId":id, "status":"in_progress", "kind":"think"});
            if activity {
                payload["_meta"] = json!({"contextCompaction":{"version":1}});
            }
            apply_acp_session_update(&mut snapshot, &update(payload), provider).unwrap();
        }
        settle_completed_prompt(&mut snapshot, false);
        assert_eq!(
            snapshot.parts[0].status,
            SessionMessagePartStatus::Incomplete
        );
        assert_eq!(
            snapshot.parts[1].status,
            SessionMessagePartStatus::Incomplete
        );
        assert_eq!(
            snapshot.parts[0].activity_kind,
            Some(SessionActivityKind::ContextCompaction)
        );
    }
}

fn activity_matrix(provider: AcpProviderId) -> Arc<Mutex<ConnectionCapabilities>> {
    Arc::new(Mutex::new(ConnectionCapabilities::negotiate(
        &json!({"agentCapabilities":{}}),
        provider_definition(provider),
    )))
}

fn project_activity(
    matrix: &Arc<Mutex<ConnectionCapabilities>>,
    provider: AcpProviderId,
    notifications: &[Value],
    replay: bool,
) -> (
    Result<(), ErrorInput>,
    Vec<sdable_core::session::SessionMessagePart>,
) {
    if replay {
        let mut messages = acp_history_replay::ReplayMessages::new(Arc::clone(matrix));
        let result = notifications
            .iter()
            .try_for_each(|notification| messages.update(notification, provider));
        let parts = messages
            .finish()
            .unwrap()
            .into_iter()
            .flat_map(|message| message.event.parts)
            .collect();
        (result, parts)
    } else {
        let mut snapshot = AgentTurnSnapshot::default();
        let result = notifications.iter().try_for_each(|notification| {
            acp_updates::apply_acp_session_update_with_capabilities(
                &mut snapshot,
                notification,
                provider,
                &mut matrix.lock().unwrap(),
            )
            .map(|_| ())
        });
        (result, snapshot.parts)
    }
}

#[test]
fn context_compaction_observation_updates_only_its_connection_and_public_part() {
    for provider in [AcpProviderId::Codex, AcpProviderId::Claude] {
        for replay in [false, true] {
            let matrix = activity_matrix(provider);
            let other_connection = activity_matrix(provider);
            let before = matrix.lock().unwrap().facts.clone();
            assert_eq!(
                before[&ConnectionCapability::ContextCompaction].status,
                CapabilityStatus::Unknown
            );
            let (result, parts) = project_activity(
                &matrix,
                provider,
                &[
                    update(json!({"sessionUpdate":"tool_call", "toolCallId":"compact",
                        "status":"in_progress", "_meta":{"contextCompaction":{"version":1}}})),
                    update(
                        json!({"sessionUpdate":"tool_call_update", "toolCallId":"compact",
                        "status":"completed"}),
                    ),
                ],
                replay,
            );
            result.unwrap();
            let facts = &matrix.lock().unwrap().facts;
            assert_eq!(
                facts[&ConnectionCapability::ContextCompaction].status,
                CapabilityStatus::Supported
            );
            assert!(
                facts[&ConnectionCapability::ContextCompaction]
                    .source
                    .contains("Provider adapter validated context compaction observation")
            );
            for (key, fact) in &before {
                if *key != ConnectionCapability::ContextCompaction {
                    assert_eq!(&facts[key], fact);
                }
            }
            assert_eq!(other_connection.lock().unwrap().facts, before);
            assert_eq!(parts.len(), 1);
            assert_eq!(parts[0].id, "compact");
            assert_eq!(
                parts[0].activity_kind,
                Some(SessionActivityKind::ContextCompaction)
            );
            assert_eq!(parts[0].status, SessionMessagePartStatus::Complete);
        }
    }
}

#[test]
fn context_compaction_missing_invalid_or_foreign_markers_do_not_grant_support() {
    for provider in [
        AcpProviderId::Codex,
        AcpProviderId::Claude,
        AcpProviderId::Cursor,
        AcpProviderId::OpenCode,
        AcpProviderId::Custom,
    ] {
        for replay in [false, true] {
            for meta in [
                Value::Null,
                json!({"contextCompaction":true}),
                json!({"contextCompaction":{"version":2}}),
                json!({"contextCompaction":{"version":"1"}}),
                json!({"contextCompaction":{"version":1}}),
            ] {
                if matches!(provider, AcpProviderId::Codex | AcpProviderId::Claude)
                    && meta == json!({"contextCompaction":{"version":1}})
                {
                    continue;
                }
                let matrix = activity_matrix(provider);
                let before = matrix.lock().unwrap().facts.clone();
                let (result, parts) = project_activity(
                    &matrix,
                    provider,
                    &[update(
                        json!({"sessionUpdate":"tool_call", "toolCallId":"ordinary",
                        "title":"Compact conversation", "status":"completed", "_meta":meta}),
                    )],
                    replay,
                );
                result.unwrap();
                assert_eq!(matrix.lock().unwrap().facts, before);
                assert_eq!(parts.len(), 1);
                assert_eq!(parts[0].activity_kind, None);
            }
        }
    }
}

#[test]
fn context_compaction_rejected_or_closed_capability_never_projects_activity() {
    for provider in [AcpProviderId::Codex, AcpProviderId::Claude] {
        for replay in [false, true] {
            for fact in [
                CapabilityFact::unsupported("unsupported contract", "test declaration"),
                CapabilityFact::failed("failed observation", "test declaration"),
                CapabilityFact::unknown("not yet observed", "test declaration"),
                CapabilityFact::supported("test declaration"),
            ] {
                let matrix = activity_matrix(provider);
                {
                    let mut matrix = matrix.lock().unwrap();
                    let closed = matches!(
                        fact.status,
                        CapabilityStatus::Unknown | CapabilityStatus::Supported
                    );
                    matrix
                        .facts
                        .insert(ConnectionCapability::ContextCompaction, fact);
                    if closed {
                        matrix.transport_failed("connection closed");
                    }
                }
                let before = matrix.lock().unwrap().facts.clone();
                let (result, parts) = project_activity(
                    &matrix,
                    provider,
                    &[update(
                        json!({"sessionUpdate":"tool_call", "toolCallId":"compact",
                        "status":"completed", "_meta":{"contextCompaction":{"version":1}}}),
                    )],
                    replay,
                );
                result.unwrap();
                assert_eq!(matrix.lock().unwrap().facts, before);
                assert_eq!(parts.len(), 1);
                assert_eq!(parts[0].activity_kind, None);
                assert_eq!(parts[0].status, SessionMessagePartStatus::Complete);
            }
        }
    }
}

#[test]
fn context_compaction_invalid_tool_updates_do_not_publish_observation_or_activity() {
    for provider in [AcpProviderId::Codex, AcpProviderId::Claude] {
        for replay in [false, true] {
            for invalid in [
                json!({"sessionUpdate":"tool_call"}),
                json!({"sessionUpdate":"tool_call", "toolCallId":"invalid", "kind":42}),
            ] {
                let matrix = activity_matrix(provider);
                let before = matrix.lock().unwrap().facts.clone();
                let mut invalid = invalid;
                invalid["_meta"] = json!({"contextCompaction":{"version":1}});
                let (result, parts) =
                    project_activity(&matrix, provider, &[update(invalid)], replay);
                assert!(result.is_err());
                assert_eq!(matrix.lock().unwrap().facts, before);
                assert!(parts.iter().all(|part| part.activity_kind.is_none()));
            }
        }
    }
}
