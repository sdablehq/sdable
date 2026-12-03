#![cfg(test)]
use super::*;

#[test]
fn stream_alias_changes_correlation_without_changing_durable_owner() {
    for stream in ["turn:first", "session:owner"] {
        let update = AgentMessageUpdatePayload {
            provider_duration_ms: None,
            provider_turns: vec![sdable_core::session::SessionProviderTurn {
                provider_turn_id: "native:turn".into(),
                started_at_ms: Some(1_000),
                completed_at_ms: Some(4_000),
                duration_ms: Some(2_500),
            }],
            context_preparation: None,
            internal_retry: None,
            stream_session_id: "session:owner".into(),
            session_id: "session:owner".into(),
            event_id: "assistant:turn:first".into(),
            history_snapshot_generation: 1,
            revision: 1,
            sequence: 1,
            part_count: 0,
            parts: Vec::new(),
            content_ranges: Vec::new(),
        };
        let wire = serde_json::to_value(route_message_update(update, stream)).unwrap();
        assert_eq!(wire["streamSessionId"], stream);
        assert_eq!(wire["sessionId"], "session:owner");
        assert_eq!(wire["eventId"], "assistant:turn:first");
        assert_eq!(wire["providerTurns"][0]["providerTurnId"], "native:turn");
        assert_eq!(wire["providerTurns"][0]["durationMs"], 2_500);
    }
}
