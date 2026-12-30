#![cfg(test)]
use super::*;
use sdable_core::{
    ProjectId,
    session::{AgentTurnStatus, QueuedMessageInput, SessionSpace, TurnId},
};

fn new_session() -> (SessionStore, SessionId) {
    let mut store = SessionStore::default();
    let session = store
        .open_global_session(
            &ProjectId::from("project:route-test".to_string()),
            SessionSpace::Changes,
            "codex".into(),
            "open-route-test".into(),
        )
        .unwrap();
    (store, session.id)
}

fn stored_with_route_parts(
    store: SessionStore,
    session_id: &SessionId,
    provider_id: Option<&str>,
    workspace: Option<&str>,
) -> SessionStore {
    let mut value = serde_json::to_value(store).unwrap();
    let session = &mut value["sessions"][session_id.as_str()];
    session["providerSessionId"] = serde_json::to_value(provider_id).unwrap();
    session["providerWorkspace"] = serde_json::to_value(workspace).unwrap();
    serde_json::from_value(value).unwrap()
}

fn accepted_turn(store: &mut SessionStore, session_id: &SessionId) -> TurnId {
    let turn_id = TurnId::from(format!("turn:route-test:{}", session_id.as_str()));
    store
        .begin_turn(
            turn_id.clone(),
            session_id,
            "model".into(),
            None,
            None,
            Some("requestApproval".into()),
            "fingerprint".into(),
            format!("assistant:{}", turn_id.as_str()),
            1,
        )
        .unwrap();
    store
        .admit_human_anchor(
            session_id,
            &turn_id,
            &format!("human:{}", turn_id.as_str()),
            SessionAnchorKind::HumanCommand,
            SessionMessageSource::Sdable,
            "hello",
        )
        .unwrap();
    turn_id
}

#[test]
fn genuinely_new_and_accepted_first_turn_may_start_provider_session() {
    let (mut store, session_id) = new_session();
    assert!(matches!(
        provider_route(&store, &session_id).unwrap(),
        AgentProviderRoute::Fresh
    ));
    accepted_turn(&mut store, &session_id);
    assert!(matches!(
        provider_route(&store, &session_id).unwrap(),
        AgentProviderRoute::Fresh
    ));
}

#[test]
fn failure_before_admission_leaves_first_session_retryable() {
    let (store, session_id) = new_session();
    assert!(
        provider_route(&store, &session_id)
            .unwrap()
            .dispatch_session_id(std::path::Path::new("/workspace"))
            .unwrap()
            .is_none()
    );
    assert!(matches!(
        provider_route(&store, &session_id).unwrap(),
        AgentProviderRoute::Fresh
    ));
}

#[test]
fn queued_first_input_stays_fresh_through_durable_turn_admission() {
    let (mut store, session_id) = new_session();
    let turn_id = TurnId::from("turn:queued-first".to_string());
    store
        .enqueue_message(
            &session_id,
            turn_id.clone(),
            QueuedMessageInput {
                image_offsets: Vec::new(),
                intent_snapshot: None,
                model: "model".into(),
                reasoning_effort: None,
                service_tier: None,
                content: "first message".into(),
                images: Vec::new(),
                output_locale: "zh-CN".into(),
                permission_mode: "requestApproval".into(),
            },
        )
        .unwrap();
    assert!(matches!(
        provider_route(&store, &session_id).unwrap(),
        AgentProviderRoute::Fresh
    ));
    let mut stopped = store.clone();
    stopped.pause_message_queue(&session_id, None);
    assert!(matches!(
        provider_route(&stopped, &session_id).unwrap(),
        AgentProviderRoute::Fresh
    ));
    assert!(
        history_status(&stopped, &session_id, None)
            .unwrap()
            .is_none()
    );
    assert!(stopped.claim_queued_message(&session_id).unwrap().is_none());
    store.claim_queued_message(&session_id).unwrap().unwrap();
    assert!(matches!(
        provider_route(&store, &session_id).unwrap(),
        AgentProviderRoute::Fresh
    ));
    store
        .begin_turn(
            turn_id.clone(),
            &session_id,
            "model".into(),
            None,
            None,
            Some("requestApproval".into()),
            "fingerprint".into(),
            "assistant:queued-first".into(),
            1,
        )
        .unwrap();
    assert_eq!(
        store.message_queue(&session_id).unwrap().messages[0].state,
        QueueMessageState::Dispatched
    );
    assert!(matches!(
        provider_route(&store, &session_id).unwrap(),
        AgentProviderRoute::Fresh
    ));
    store.mark_turn_running(&turn_id).unwrap();
    assert!(matches!(
        provider_route(&store, &session_id).unwrap(),
        AgentProviderRoute::Unavailable(_)
    ));
    assert!(
        provider_route(&store, &session_id)
            .unwrap()
            .require_available()
            .is_err()
    );
    assert!(matches!(
        history_status(&store, &session_id, Some(&turn_id)).unwrap(),
        Some(crate::AgentHistoryStatus::Establishing)
    ));
    assert!(matches!(
        history_status(&store, &session_id, None).unwrap(),
        Some(crate::AgentHistoryStatus::Unavailable { .. })
    ));
}

#[test]
fn partial_binding_and_unknown_dispatch_never_look_like_initial_establishment() {
    let (mut store, session_id) = new_session();
    let turn_id = accepted_turn(&mut store, &session_id);
    store.mark_turn_running(&turn_id).unwrap();
    let partial = stored_with_route_parts(store.clone(), &session_id, Some("provider"), None);
    assert!(matches!(
        history_status(&partial, &session_id, Some(&turn_id)).unwrap(),
        Some(crate::AgentHistoryStatus::Unavailable { .. })
    ));

    store.mark_turn_dispatched(&turn_id).unwrap();
    store
        .finish_turn_unknown(&turn_id, "lost response".into(), 2)
        .unwrap();
    assert!(matches!(
        history_status(&store, &session_id, Some(&turn_id)).unwrap(),
        Some(crate::AgentHistoryStatus::Unavailable { .. })
    ));
}

#[test]
fn pending_parent_message_does_not_make_unstarted_child_history() {
    let (mut store, parent) = new_session();
    let source_turn = accepted_turn(&mut store, &parent);
    store.mark_turn_running(&source_turn).unwrap();
    let child = store
        .admit_delegated_session(
            &parent,
            &source_turn,
            "create-child",
            "Inspect the repository",
            "codex",
            "model",
            None,
            None,
        )
        .unwrap()
        .session;
    store
        .bind_delegated_workspace(&child.id, "/workspace".into())
        .unwrap();
    let message = store
        .record_delegated_message(
            &parent,
            &source_turn,
            &child.id,
            "send-one",
            "Check this fact",
        )
        .unwrap()
        .fact;
    assert!(store.turns_for_session(&child.id).is_empty());
    assert!(matches!(
        provider_route(&store, &child.id).unwrap(),
        AgentProviderRoute::Fresh
    ));

    let child_turn = accepted_turn(&mut store, &child.id);
    store
        .claim_delegated_message_ids(&child.id, &child_turn, &[message.id])
        .unwrap();
    assert!(matches!(
        provider_route(&store, &child.id).unwrap(),
        AgentProviderRoute::Unavailable(_)
    ));
}

#[test]
fn unknown_outcome_without_provider_turn_id_is_not_a_first_turn() {
    let (mut store, session_id) = new_session();
    let turn_id = accepted_turn(&mut store, &session_id);
    store.mark_turn_running(&turn_id).unwrap();
    store
        .finish_turn_unknown(&turn_id, "lost response".into(), 2)
        .unwrap();
    assert!(matches!(
        provider_route(&store, &session_id).unwrap(),
        AgentProviderRoute::Unavailable(_)
    ));
}

#[test]
fn missing_or_partial_route_never_reaches_session_new_after_a_turn() {
    let (mut store, session_id) = new_session();
    let turn_id = accepted_turn(&mut store, &session_id);
    store.mark_turn_running(&turn_id).unwrap();
    store
        .finish_turn(
            &turn_id,
            AgentTurnStatus::Failed,
            None,
            Some("transport failed".into()),
            2,
        )
        .unwrap();
    for (provider_id, workspace) in [
        (None, None),
        (Some("provider:route"), None),
        (None, Some("/workspace")),
    ] {
        let candidate = stored_with_route_parts(store.clone(), &session_id, provider_id, workspace);
        let route = provider_route(&candidate, &session_id).unwrap();
        assert!(matches!(route, AgentProviderRoute::Unavailable(_)));
        assert!(
            provider_route(&candidate, &session_id)
                .unwrap()
                .dispatch_session_id(std::path::Path::new("/workspace"))
                .is_err()
        );
    }
}

#[test]
fn partial_route_is_unavailable_even_without_a_turn() {
    let (store, session_id) = new_session();
    for (provider_id, workspace) in [(Some("provider:route"), None), (None, Some("/workspace"))] {
        let candidate = stored_with_route_parts(store.clone(), &session_id, provider_id, workspace);
        assert!(matches!(
            provider_route(&candidate, &session_id).unwrap(),
            AgentProviderRoute::Unavailable(_)
        ));
    }
}

#[test]
fn intact_route_reuses_only_its_bound_workspace() {
    let (store, session_id) = new_session();
    let candidate = stored_with_route_parts(
        store,
        &session_id,
        Some("provider:route"),
        Some("/workspace"),
    );
    let route = provider_route(&candidate, &session_id).unwrap();
    assert_eq!(
        route
            .dispatch_session_id(std::path::Path::new("/workspace"))
            .unwrap()
            .as_deref(),
        Some("provider:route")
    );
    assert!(
        provider_route(&candidate, &session_id)
            .unwrap()
            .dispatch_session_id(std::path::Path::new("/other"))
            .is_err()
    );
}

#[test]
fn stop_boundary_does_not_make_a_never_dispatched_child_unavailable() {
    let mut store = SessionStore::default();
    let project = ProjectId::from("project:route-stop".to_owned());
    let parent = store
        .open_global_session(
            &project,
            SessionSpace::Changes,
            "codex".into(),
            "open-route-stop-parent".into(),
        )
        .unwrap()
        .id;
    let parent_turn = TurnId::from("turn:route-stop-parent".to_owned());
    store
        .begin_turn(
            parent_turn.clone(),
            &parent,
            "model".into(),
            None,
            None,
            Some("requestApproval".into()),
            "parent input".into(),
            "assistant:route-stop-parent".into(),
            1,
        )
        .unwrap();
    store.mark_turn_running(&parent_turn).unwrap();
    let child = store
        .admit_delegated_session(
            &parent,
            &parent_turn,
            "create:route-stop",
            "work",
            "codex",
            "model",
            None,
            None,
        )
        .unwrap()
        .session
        .id;
    store
        .bind_delegated_workspace(&child, "/tmp/workspace".into())
        .unwrap();
    store
        .record_delegated_message(&parent, &parent_turn, &child, "note", "route note")
        .unwrap();
    store.record_delegated_stop_boundary(&child).unwrap();
    store
        .mark_delegation_start_failed(&child, "stopped before dispatch".into())
        .unwrap();

    assert!(matches!(
        provider_route(&store, &child).unwrap(),
        AgentProviderRoute::Fresh
    ));
    assert!(history_status(&store, &child, None).unwrap().is_none());

    let admitted = store
        .admit_delegated_followup(&parent, &parent_turn, &child, "followup", "new work")
        .unwrap();
    assert!(admitted.created);
    assert!(matches!(
        provider_route(&store, &child).unwrap(),
        AgentProviderRoute::Fresh
    ));
    store
        .begin_turn(
            admitted.turn_id.clone(),
            &child,
            "model".into(),
            None,
            None,
            Some("requestApproval".into()),
            "follow-up input".into(),
            "assistant:route-stop-child".into(),
            2,
        )
        .unwrap();
    assert!(matches!(
        provider_route(&store, &child).unwrap(),
        AgentProviderRoute::Fresh
    ));
}
