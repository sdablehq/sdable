#![cfg(test)]
use super::*;
use sdable_core::session::{
    InteractionContinuation, InteractionKind, InteractionResult, QueueMessageState, SessionSpace,
    SteeringSettlement,
};
use serde_json::json;

fn input() -> QueuedMessageInput {
    QueuedMessageInput {
        image_offsets: Vec::new(),
        intent_snapshot: None,
        model: "model".into(),
        reasoning_effort: None,
        service_tier: None,
        content: "steer the active Turn".into(),
        images: vec![],
        output_locale: "zh-CN".into(),
        permission_mode: "requestApproval".into(),
    }
}

#[test]
fn steering_keeps_session_claim_and_exact_interaction_context_boundary() {
    for answer in [false, true] {
        let mut store = SessionStore::default();
        let project = ProjectId::from("session-admission".to_owned());
        let source = store
            .open_global_session(
                &project,
                SessionSpace::Changes,
                "agent".into(),
                "open".into(),
            )
            .unwrap()
            .id;
        let active = TurnId::from("active".to_owned());
        store
            .begin_turn(
                active.clone(),
                &source,
                "model".into(),
                None,
                None,
                Some("requestApproval".into()),
                "fingerprint".into(),
                "user:active".into(),
                1,
            )
            .unwrap();
        store.mark_turn_running(&active).unwrap();
        let message = TurnId::from("queued".to_owned());
        if answer {
            store
                .submit_interaction(
                    "question",
                    &source,
                    None,
                    InteractionKind::Questions,
                    json!({}),
                    true,
                )
                .unwrap();
            store
                .process_interaction(
                    "question",
                    0,
                    InteractionResult::Answered {
                        response: json!({"answer":"saved"}),
                    },
                )
                .unwrap();
            store
                .record_interaction_continuation(
                    "question",
                    InteractionContinuation {
                        command_id: message.as_str().into(),
                        turn_id: Some(message.clone()),
                        error: None,
                    },
                )
                .unwrap();
        }
        store
            .enqueue_message(&source, message.clone(), input())
            .unwrap();
        let claimed = claim_steering_input(&mut store, &source, &message, 0);
        let (claimed, target) = claimed.unwrap();
        assert_eq!(target, active);
        assert_eq!(claimed.turn_id, message);
        assert_eq!(
            store.message_queue(&source).unwrap().messages[0].state,
            QueueMessageState::Steering
        );
        assert!(claim_steering_input(&mut store, &source, &message, 0).is_err());
        let state = store
            .settle_steering_message(
                &source,
                &message,
                &active,
                SteeringSettlement::NoRunningTurn,
                None,
            )
            .unwrap();
        assert_eq!(
            state,
            if answer {
                QueueMessageState::Suspended
            } else {
                QueueMessageState::Pending
            }
        );
    }
}
