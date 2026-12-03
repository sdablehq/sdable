#![cfg(test)]
use super::*;
use sdable_core::session::{SessionId, TurnId};
use serde_json::json;

#[test]
fn historical_permission_preserves_source_but_never_claims_native_scope() {
    let original =
        "Human accepted this operation only; execution policy still applies.\nWrite report";
    for value in [
        InteractionResponseValue::LegacyPermission {
            request: json!({"kind":"permission","arguments":{"title":"Write report"}}),
            response: json!({"action":"accept","content":null}),
            history_text: original.into(),
        },
        InteractionResponseValue::LegacyRendered {
            history_text: original.into(),
            question_answers: None,
        },
    ] {
        let fact = InteractionResponseFact {
            request_id: "legacy:input".into(),
            session_id: SessionId::from("session:history".to_string()),
            turn_id: Some(TurnId::from("turn:history".to_string())),
            event_id: "user-input:legacy:input".into(),
            sequence: 9,
            kind: "permission".into(),
            value,
            assistant_event_id: Some("assistant:history".into()),
            after_part_id: Some("part:permission".into()),
        };
        let before = fact.clone();
        let event =
            interaction_event(&sdable_core::session::SessionStore::default(), &fact).unwrap();
        assert_eq!(fact, before);
        assert_eq!(event.event_id, fact.event_id);
        assert_eq!(event.sequence, fact.sequence);
        let body = event
            .parts
            .iter()
            .map(|part| part.text.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        assert!(body.contains("Native option and grant scope are unknown"));
        assert!(body.contains("cannot grant permission or confirm execution"));
        assert!(body.contains(original));
        assert!(
            event.parts[0].arguments.is_none(),
            "raw legacy anchors do not prove placement"
        );
    }
}
