#![cfg(test)]
use super::*;
use sdable_core::session::QueuedMessageInput;

fn claim(id: &SessionId, turn: &str) -> AgentInputClaim {
    AgentInputClaim {
        version: 1,
        session_id: id.as_str().to_owned(),
        turn_id: turn.to_owned(),
        user_event_id: format!("user:{turn}"),
        display: composer(0),
    }
}

#[test]
fn native_input_association_restores_core_turn_and_provider_duration() {
    let mut store = SessionStore::default();
    let id = session(&mut store, "same-turn");
    let turn = TurnId::from("owner".to_owned());
    store
        .begin_turn(
            turn.clone(),
            &id,
            "model".into(),
            None,
            None,
            None,
            "fingerprint".into(),
            "assistant:owner".into(),
            1000,
        )
        .unwrap();
    store
        .admit_human_anchor(
            &id,
            &turn,
            "user:owner",
            SessionAnchorKind::UserMessage,
            SessionMessageSource::Composer,
            "Initial",
        )
        .unwrap();
    store.mark_turn_running(&turn).unwrap();
    let steered = TurnId::from("followup".to_owned());
    store
        .enqueue_message(
            &id,
            steered.clone(),
            QueuedMessageInput {
                image_offsets: Vec::new(),
                intent_snapshot: None,
                model: "model".into(),
                reasoning_effort: None,
                service_tier: None,
                content: "Followup".into(),
                images: vec![],
                output_locale: "en-US".into(),
                permission_mode: "requestApproval".into(),
            },
        )
        .unwrap();
    store
        .claim_steering_message(&id, &steered, 0, &turn)
        .unwrap();
    store
        .settle_steering_message(
            &id,
            &steered,
            &turn,
            sdable_core::session::SteeringSettlement::Injected,
            None,
        )
        .unwrap();
    store
        .record_provider_duration(&turn, "provider", Some(1234))
        .unwrap();
    store
        .finish_turn(&turn, AgentTurnStatus::Completed, None, None, 3000)
        .unwrap();
    store
        .settle_assistant_anchor(&turn, None, false, None)
        .unwrap();
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("project.sqlite3");
    let project = ProjectId::from("project".to_owned());
    SessionStore::create_project_database(&path, &project, &store).unwrap();
    let store = SessionStore::read_project_snapshot(&path, &project).unwrap();
    let owner = claim(&id, "owner");
    for provider in [AcpProviderId::Claude, AcpProviderId::Codex] {
        let mut replay = ReplayMessages::default();
        for (kind, message, text, attached) in [
            ("user_message_chunk", "initial", "Initial", Some(&owner)),
            (
                "agent_message_chunk",
                "before",
                "完整句子😀。",
                Some(&owner),
            ),
            ("user_message_chunk", "attachment", "Followup", None),
            ("agent_message_chunk", "after", "Followed", Some(&owner)),
        ] {
            let mut update = json!({"sessionUpdate":kind,"messageId":message,"content":{"type":"text","text":text}});
            if let Some(claim) = attached {
                update["_meta"] =
                    json!({"sdable.com/input-claim": claim, "sdable.com/item-status":"completed"});
            }
            replay
                .update(
                    &json!({"method":"session/update","params":{"sessionId":"provider","update":update}}),
                    provider,
                )
                .unwrap();
        }
        let result = project_replayed_inputs(&id, replay.finish().unwrap(), &store).unwrap();
        assert_eq!(
            result
                .messages
                .iter()
                .map(|event| (event.event_id.as_str(), event.content.as_str()))
                .collect::<Vec<_>>(),
            [
                ("user:owner", "Initial"),
                ("assistant:owner", "完整句子😀。Followed"),
                ("provider-history:2", "Followup"),
            ]
        );
        let assistant = &result.messages[1];
        assert_eq!(assistant.provider_duration_ms, Some(1234));
        assert!(result.verified_event_ids.contains("assistant:owner"));
        assert_eq!(
            result.messages[2].source, None,
            "an unassociated steering chunk stays ordinary history"
        );
    }
    assert_eq!(store.turns_for_session(&id).len(), 1);
    assert!(store.turn(&steered).is_none());
}
