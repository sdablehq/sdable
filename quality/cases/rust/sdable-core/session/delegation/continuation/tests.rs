#![cfg(test)]
use super::*;

fn result_fact(store: &SessionStore, child_turn: &TurnId) -> DelegatedFact {
    store
        .delegated_fact(&format!("delegation-result:{}", child_turn.as_str()))
        .unwrap()
}

fn assert_result_source(
    fact: &DelegatedFact,
    parent: &SessionId,
    source: &TurnId,
    child: &SessionId,
    child_turn: &TurnId,
) {
    assert_eq!(&fact.source_session_id, child);
    assert_eq!(&fact.source_turn_id, child_turn);
    assert_eq!(&fact.target_session_id, parent);
    match &fact.kind {
        DelegatedFactKind::Result {
            parent_turn_id,
            child_turn_id,
            ..
        } => {
            assert_eq!(parent_turn_id, source);
            assert_eq!(child_turn_id, child_turn);
        }
        _ => panic!("expected delegated result fact"),
    }
}

fn family() -> (SessionStore, SessionId, TurnId, SessionId, TurnId) {
    let mut store = SessionStore::default();
    let parent = store
        .open_global_session(
            &ProjectId::from("project:continuation".to_owned()),
            SessionSpace::Changes,
            "agent".into(),
            "open".into(),
        )
        .unwrap()
        .id;
    let source = TurnId::from("parent-turn".to_owned());
    store
        .begin_turn(
            source.clone(),
            &parent,
            "parent-model".into(),
            Some("medium".into()),
            None,
            Some("requestApproval".into()),
            "input".into(),
            "assistant:parent".into(),
            1,
        )
        .unwrap();
    store
        .admit_human_anchor(
            &parent,
            &source,
            "user:parent-turn",
            SessionAnchorKind::UserMessage,
            SessionMessageSource::Composer,
            "Do this work",
        )
        .unwrap();
    store.mark_turn_running(&source).unwrap();
    let child = store
        .admit_delegated_session(
            &parent,
            &source,
            "create",
            "bounded task",
            "agent",
            "child-model",
            None,
            None,
        )
        .unwrap()
        .session
        .id;
    store
        .bind_delegated_workspace(
            &child,
            std::env::temp_dir()
                .join("test/workspace")
                .to_string_lossy()
                .into_owned(),
        )
        .unwrap();
    let child_turn = TurnId::from("child-turn".to_owned());
    store
        .begin_turn(
            child_turn.clone(),
            &child,
            "child-model".into(),
            None,
            None,
            None,
            "child-input".into(),
            "assistant:child".into(),
            2,
        )
        .unwrap();
    store
        .settle_assistant_anchor(&child_turn, None, false, None)
        .unwrap();
    store
        .finish_turn(&child_turn, AgentTurnStatus::Completed, None, None, 3)
        .unwrap();
    (store, parent, source, child, child_turn)
}

fn admitted_family() -> (SessionStore, SessionId, TurnId, SessionId) {
    let mut store = SessionStore::default();
    let parent = store
        .open_global_session(
            &ProjectId::from("project:managed-result".to_owned()),
            SessionSpace::Changes,
            "agent".into(),
            "managed-result".into(),
        )
        .unwrap()
        .id;
    let source = TurnId::from("parent:managed-result".to_owned());
    store
        .begin_turn(
            source.clone(),
            &parent,
            "parent-model".into(),
            None,
            None,
            None,
            "source-input".into(),
            "assistant:source".into(),
            1,
        )
        .unwrap();
    store.mark_turn_running(&source).unwrap();
    let child = store
        .admit_delegated_session(
            &parent,
            &source,
            "managed:create",
            "bounded task",
            "agent",
            "child-model",
            None,
            None,
        )
        .unwrap()
        .session
        .id;
    store
        .bind_delegated_workspace(
            &child,
            std::env::temp_dir()
                .join("test/workspace")
                .to_string_lossy()
                .into_owned(),
        )
        .unwrap();
    (store, parent, source, child)
}

fn managed_initial_turn(store: &mut SessionStore, child: &SessionId) -> TurnId {
    let turn_id = TurnId::from(format!("subagent:{}:initial", child.as_str()));
    store
        .begin_turn(
            turn_id.clone(),
            child,
            "child-model".into(),
            None,
            None,
            None,
            "child-input".into(),
            format!("assistant:{}", turn_id.as_str()),
            2,
        )
        .unwrap();
    turn_id
}

#[test]
fn managed_initial_terminal_result_is_on_disk_with_child_settlement() {
    for status in [AgentTurnStatus::Completed, AgentTurnStatus::Failed] {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("session.sqlite3");
        let (mut store, parent, source, child) = admitted_family();
        let turn_id = managed_initial_turn(&mut store, &child);
        store
            .settle_assistant_anchor(&turn_id, None, false, None)
            .unwrap();
        let before_settlement = store.clone();
        before_settlement.persist(&path).unwrap();
        store
            .finish_turn(
                &turn_id,
                status,
                None,
                (status == AgentTurnStatus::Failed).then(|| "failed".into()),
                3,
            )
            .unwrap();
        store.persist_delta(&path, &before_settlement).unwrap();
        let recovered = SessionStore::load(&path).unwrap();
        let result = result_fact(&recovered, &turn_id);
        assert_result_source(&result, &parent, &source, &child, &turn_id);
        assert!(matches!(
            result.kind,
            DelegatedFactKind::Result {
                status: Some(recorded),
                delivery_digest: None,
                ..
            } if recorded == status
        ));
        let delivery = recovered
            .parent_delivery(&TurnId::from(format!(
                "subagent-result:{}",
                turn_id.as_str()
            )))
            .unwrap();
        assert_eq!(delivery.content, None);
        assert_eq!(delivery.state, ParentDeliveryState::Pending);
        assert_eq!(recovered.turn(&turn_id).unwrap().status, status);
    }
}

#[test]
fn managed_unknown_and_host_loss_result_are_recorded_before_persistence() {
    for host_loss in [false, true] {
        let (mut store, parent, source, child) = admitted_family();
        let turn_id = managed_initial_turn(&mut store, &child);
        store.mark_turn_running(&turn_id).unwrap();
        store.mark_turn_dispatched(&turn_id).unwrap();
        if host_loss {
            store.reconcile_turn_after_host_loss(&turn_id, 3).unwrap();
        } else {
            store
                .finish_turn_unknown(&turn_id, "settlement unknown".into(), 3)
                .unwrap();
        }
        let result = result_fact(&store, &turn_id);
        assert_result_source(&result, &parent, &source, &child, &turn_id);
        assert!(matches!(
            result.kind,
            DelegatedFactKind::Result {
                status: Some(AgentTurnStatus::Interrupted),
                error: Some(_),
                delivery_digest: None,
                ..
            }
        ));
        assert_eq!(
            store.turn(&turn_id).unwrap().outcome,
            Some(AgentTurnOutcome::Unknown)
        );
    }
}

#[test]
fn managed_followup_result_uses_its_own_parent_turn_receipt() {
    let (mut store, parent, source, child) = admitted_family();
    store
        .mark_delegation_start_failed(&child, "initial launch failed".into())
        .unwrap();
    store
        .finish_turn(&source, AgentTurnStatus::Completed, None, None, 3)
        .unwrap();
    let followup_source = TurnId::from("parent:followup".to_owned());
    store
        .begin_turn(
            followup_source.clone(),
            &parent,
            "parent-model".into(),
            None,
            None,
            None,
            "followup-input".into(),
            "assistant:followup".into(),
            4,
        )
        .unwrap();
    store.mark_turn_running(&followup_source).unwrap();
    let accepted = store
        .admit_delegated_followup(
            &parent,
            &followup_source,
            &child,
            "followup-call",
            "Try again",
        )
        .unwrap();
    store
        .begin_turn(
            accepted.turn_id.clone(),
            &child,
            "child-model".into(),
            None,
            None,
            None,
            "followup-child-input".into(),
            format!("assistant:{}", accepted.turn_id.as_str()),
            5,
        )
        .unwrap();
    store
        .finish_turn(
            &accepted.turn_id,
            AgentTurnStatus::Failed,
            None,
            Some("failed".into()),
            6,
        )
        .unwrap();
    let result = result_fact(&store, &accepted.turn_id);
    assert_result_source(
        &result,
        &parent,
        &followup_source,
        &child,
        &accepted.turn_id,
    );
    assert_ne!(followup_source, source);
    assert_eq!(
        store
            .delegated_followup_receipt(
                &parent,
                &followup_source,
                &child,
                "followup-call",
                "Try again",
            )
            .unwrap()
            .unwrap()
            .turn_id,
        accepted.turn_id
    );
}

#[test]
fn managed_pre_turn_failures_record_exact_initial_and_followup_facts() {
    let (mut store, parent, source, child) = admitted_family();
    store
        .mark_delegation_start_failed(&child, "initial failed".into())
        .unwrap();
    let initial = TurnId::from(format!("subagent:{}:initial", child.as_str()));
    let initial_fact = result_fact(&store, &initial);
    assert_result_source(&initial_fact, &parent, &source, &child, &initial);
    let followup = store
        .admit_delegated_followup(&parent, &source, &child, "followup-before-turn", "Retry")
        .unwrap();
    store
        .release_delegated_followup(&child, &followup.turn_id, "followup failed".into())
        .unwrap();
    let result = result_fact(&store, &followup.turn_id);
    assert_result_source(&result, &parent, &source, &child, &followup.turn_id);
    assert!(matches!(
        result.kind,
        DelegatedFactKind::Result {
            status: None,
            error: Some(ref error),
            delivery_digest: None,
            ..
        } if error == "followup failed"
    ));
}

#[test]
fn restart_persists_interrupted_admissions_and_exact_followup_source() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("admissions.sqlite3");
    let (store, parent, original_source, child) = admitted_family();
    store.persist(&path).unwrap();
    let mut recovered = SessionStore::load(&path).unwrap();
    let initial = TurnId::from(format!("subagent:{}:initial", child.as_str()));
    let initial_fact = result_fact(&recovered, &initial);
    assert_result_source(&initial_fact, &parent, &original_source, &child, &initial);
    let source = TurnId::from("parent:after-restart".to_owned());
    recovered
        .begin_turn(
            source.clone(),
            &parent,
            "parent-model".into(),
            None,
            None,
            None,
            "new-input".into(),
            "assistant:new".into(),
            4,
        )
        .unwrap();
    recovered.mark_turn_running(&source).unwrap();
    let followup = recovered
        .admit_delegated_followup(
            &parent,
            &source,
            &child,
            "admitted-before-crash",
            "Retry after inspection",
        )
        .unwrap();
    recovered.persist(&path).unwrap();
    let recovered = SessionStore::load(&path).unwrap();
    let result = result_fact(&recovered, &followup.turn_id);
    assert_result_source(&result, &parent, &source, &child, &followup.turn_id);
    assert!(matches!(
        result.kind,
        DelegatedFactKind::Result {
            status: None,
            error: Some(ref error),
            delivery_digest: None,
            ..
        } if error.contains("interrupted before Turn dispatch")
    ));
}

fn result(
    store: &mut SessionStore,
    parent: &SessionId,
    source: &TurnId,
    child: &SessionId,
    child_turn: &TurnId,
) -> TurnId {
    let admission = store
        .record_delegated_result(parent, source, child, child_turn, "Exact child result")
        .unwrap();
    assert_result_source(&admission.fact, parent, source, child, child_turn);
    TurnId::from(format!("subagent-result:{}", child_turn.as_str()))
}

fn begin(
    store: &mut SessionStore,
    parent: &SessionId,
    id: &TurnId,
) -> Result<AgentTurn, SessionError> {
    store.begin_turn(
        id.clone(),
        parent,
        "parent-model".into(),
        Some("medium".into()),
        None,
        Some("requestApproval".into()),
        format!("input:{}", id.as_str()),
        format!("assistant:{}", id.as_str()),
        10,
    )
}

#[test]
fn passive_results_are_exact_and_repeat_delivery_does_not_create_a_second_turn() {
    let (mut store, parent, source, child, child_turn) = family();
    let continuation = result(&mut store, &parent, &source, &child, &child_turn);
    assert!(
        store
            .delegated_parent_continuation(&parent, &continuation)
            .is_err()
    );
    assert!(
        !store
            .record_delegated_result(&parent, &source, &child, &child_turn, "Exact child result")
            .unwrap()
            .created
    );
    let fact = result_fact(&store, &child_turn);
    assert_result_source(&fact, &parent, &source, &child, &child_turn);
    assert_eq!(store.delegated_facts_for_target(&parent).len(), 1);
    let pending = store.parent_delivery(&continuation).unwrap();
    assert_eq!(pending.result_fact_id, fact.id);
    assert_eq!(pending.content.as_deref(), Some("Exact child result"));
    assert_eq!(pending.state, ParentDeliveryState::Pending);
    assert_eq!(store.turns_for_session(&parent).len(), 1);
    store
        .finish_turn(&source, AgentTurnStatus::Completed, None, None, 4)
        .unwrap();
    let binding = store
        .delegated_parent_continuation(&parent, &continuation)
        .unwrap();
    assert_eq!(binding.model.as_deref(), Some("parent-model"));
    assert_eq!(binding.permission_mode.as_deref(), Some("requestApproval"));
    begin(&mut store, &parent, &continuation).unwrap();
    let claimed = store
        .claim_parent_delivery_ids(&parent, &continuation, &[fact.id])
        .unwrap();
    assert_eq!(claimed.len(), 1);
    assert_eq!(claimed[0].claimed_by_turn_id.as_ref(), Some(&continuation));
    assert!(begin(&mut store, &parent, &continuation).is_err());
    assert_eq!(store.turns_for_session(&parent).len(), 2);
    store
        .finish_turn(&continuation, AgentTurnStatus::Completed, None, None, 11)
        .unwrap();
    let settled = store.parent_delivery(&continuation).unwrap();
    assert_eq!(settled.content, None);
    assert_eq!(settled.state, ParentDeliveryState::Settled);
}

#[test]
fn child_start_failure_never_reuses_an_earlier_turns_summary() {
    let (mut store, parent, source, child, _) = family();
    store
        .mark_delegation_start_failed(&child, "runtime missing".into())
        .unwrap();
    let missing = TurnId::from("failed-before-admission".to_owned());
    let recorded = store
        .record_delegated_result(&parent, &source, &child, &missing, "")
        .unwrap()
        .fact;
    assert_result_source(&recorded, &parent, &source, &child, &missing);
    assert!(matches!(
        recorded.kind,
        DelegatedFactKind::Result {
            status: None,
            error: Some(ref error),
            delivery_digest: None,
            ..
        } if error == "runtime missing"
    ));
    let delivery = store
        .parent_delivery(&TurnId::from(
            "subagent-result:failed-before-admission".to_owned(),
        ))
        .unwrap();
    assert_eq!(delivery.content, None);
}

#[test]
fn admission_rechecks_stop_or_new_human_input_after_host_preflight() {
    let (mut store, parent, source, child, child_turn) = family();
    let id = result(&mut store, &parent, &source, &child, &child_turn);
    store
        .finish_turn(&source, AgentTurnStatus::Completed, None, None, 4)
        .unwrap();
    assert!(store.delegated_parent_continuation(&parent, &id).is_ok());
    let mut stopped = store.clone();
    stopped.pause_message_queue(&parent, None);
    assert!(begin(&mut stopped, &parent, &id).is_err());
    let steered = TurnId::from("steered".to_owned());
    begin(&mut store, &parent, &steered).unwrap();
    store
        .admit_human_anchor(
            &parent,
            &steered,
            "user:steered",
            SessionAnchorKind::UserMessage,
            SessionMessageSource::Composer,
            "Changed direction",
        )
        .unwrap();
    store
        .finish_turn(&steered, AgentTurnStatus::Completed, None, None, 11)
        .unwrap();
    assert!(begin(&mut store, &parent, &id).is_err());
    assert_eq!(store.turns_for_session(&parent).len(), 2);
}

#[test]
fn queued_or_uncertain_human_input_takes_priority() {
    let (mut store, parent, source, child, child_turn) = family();
    let id = result(&mut store, &parent, &source, &child, &child_turn);
    store
        .finish_turn(&source, AgentTurnStatus::Completed, None, None, 4)
        .unwrap();
    store
        .enqueue_message(
            &parent,
            TurnId::from("new-human".to_owned()),
            QueuedMessageInput {
                image_offsets: Vec::new(),
                intent_snapshot: None,
                model: "parent-model".into(),
                reasoning_effort: None,
                service_tier: None,
                content: "new task".into(),
                images: Vec::new(),
                output_locale: "en-US".into(),
                permission_mode: "requestApproval".into(),
            },
        )
        .unwrap();
    for state in [
        QueueMessageState::Pending,
        QueueMessageState::Dispatching,
        QueueMessageState::Steering,
        QueueMessageState::Uncertain,
    ] {
        store.message_queues.get_mut(&parent).unwrap().messages[0].state = state;
        assert!(begin(&mut store, &parent, &id).is_err());
    }
}

#[test]
fn failed_interrupted_or_unknown_parents_never_resume() {
    for status in [AgentTurnStatus::Failed, AgentTurnStatus::Interrupted] {
        let (mut store, parent, source, child, child_turn) = family();
        let id = result(&mut store, &parent, &source, &child, &child_turn);
        store
            .finish_turn(&source, status, None, Some("stopped".into()), 4)
            .unwrap();
        assert!(begin(&mut store, &parent, &id).is_err());
    }
    let (mut store, parent, source, child, child_turn) = family();
    let id = result(&mut store, &parent, &source, &child, &child_turn);
    store
        .finish_turn_unknown(&source, "host lost".into(), 4)
        .unwrap();
    assert!(begin(&mut store, &parent, &id).is_err());
}

#[test]
fn newer_human_turn_invalidates_the_old_dispatch_epoch() {
    let (mut store, parent, source, child, child_turn) = family();
    let id = result(&mut store, &parent, &source, &child, &child_turn);
    store
        .finish_turn(&source, AgentTurnStatus::Completed, None, None, 4)
        .unwrap();
    let newer = TurnId::from("new-human-turn".to_owned());
    begin(&mut store, &parent, &newer).unwrap();
    store
        .finish_turn(&newer, AgentTurnStatus::Completed, None, None, 11)
        .unwrap();
    assert!(begin(&mut store, &parent, &id).is_err());
}

#[test]
fn multiple_results_can_be_consumed_once_within_the_same_parent_epoch() {
    let (mut store, parent, source, child, first_child_turn) = family();
    let second = store
        .admit_delegated_session(
            &parent,
            &source,
            "second",
            "other work",
            "agent",
            "child-model",
            None,
            None,
        )
        .unwrap()
        .session
        .id;
    store
        .mark_delegation_start_failed(&second, "could not start".into())
        .unwrap();
    let first = result(&mut store, &parent, &source, &child, &first_child_turn);
    let second_id = result(
        &mut store,
        &parent,
        &source,
        &second,
        &TurnId::from("second-initial".to_owned()),
    );
    store
        .finish_turn(&source, AgentTurnStatus::Completed, None, None, 4)
        .unwrap();
    begin(&mut store, &parent, &first).unwrap();
    store
        .admit_human_anchor(
            &parent,
            &first,
            &format!("user:{}", first.as_str()),
            SessionAnchorKind::HumanCommand,
            SessionMessageSource::Delegated,
            "Subagent result received",
        )
        .unwrap();
    store
        .finish_turn(&first, AgentTurnStatus::Completed, None, None, 11)
        .unwrap();

    let mut redirected = store.clone();
    redirected
        .admit_human_anchor(
            &parent,
            &first,
            "user:steering",
            SessionAnchorKind::UserMessage,
            SessionMessageSource::Composer,
            "Changed direction",
        )
        .unwrap();
    assert!(matches!(
        begin(&mut redirected, &parent, &second_id),
        Err(SessionError::InvalidSessionTransition)
    ));

    begin(&mut store, &parent, &second_id).unwrap();
    assert!(begin(&mut store, &parent, &first).is_err());
}

#[test]
fn unowned_results_and_missing_receipts_cannot_authorize_a_continuation() {
    let (mut store, parent, source, child, child_turn) = family();
    store
        .finish_turn(&source, AgentTurnStatus::Completed, None, None, 4)
        .unwrap();
    let id = TurnId::from("subagent-result:forged".to_owned());
    assert!(begin(&mut store, &parent, &id).is_err());
    assert!(
        store
            .record_delegated_result(&child, &source, &parent, &child_turn, "forged")
            .is_err()
    );
    assert!(
        store
            .record_delegated_result(&parent, &child_turn, &child, &child_turn, "forged")
            .is_err()
    );
}

#[test]
fn pending_result_delivery_survives_restart_without_creating_a_second_fact() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("pending-result.sqlite3");
    let (mut store, parent, source, child, child_turn) = family();
    let continuation = result(&mut store, &parent, &source, &child, &child_turn);
    store
        .finish_turn(&source, AgentTurnStatus::Completed, None, None, 4)
        .unwrap();
    store.persist(&path).unwrap();

    let mut recovered = SessionStore::load(&path).unwrap();
    let fact = result_fact(&recovered, &child_turn);
    assert_result_source(&fact, &parent, &source, &child, &child_turn);
    assert_eq!(recovered.delegated_facts_for_target(&parent).len(), 1);
    let pending = recovered.parent_delivery(&continuation).unwrap();
    assert_eq!(pending.result_fact_id, fact.id);
    assert_eq!(pending.content.as_deref(), Some("Exact child result"));
    assert_eq!(pending.state, ParentDeliveryState::Pending);
    assert!(
        recovered
            .delegated_parent_continuation(&parent, &continuation)
            .is_ok()
    );
    begin(&mut recovered, &parent, &continuation).unwrap();
}

#[test]
fn unknown_parent_delivery_stays_bound_and_cannot_be_claimed_again() {
    let (mut store, parent, source, child, child_turn) = family();
    let continuation = result(&mut store, &parent, &source, &child, &child_turn);
    store
        .finish_turn(&source, AgentTurnStatus::Completed, None, None, 4)
        .unwrap();
    begin(&mut store, &parent, &continuation).unwrap();
    let fact = result_fact(&store, &child_turn);
    store
        .claim_parent_delivery_ids(&parent, &continuation, &[fact.id.clone()])
        .unwrap();
    store.mark_turn_running(&continuation).unwrap();
    store.mark_turn_dispatched(&continuation).unwrap();
    store
        .finish_turn_unknown(&continuation, "Host lost settlement".into(), 11)
        .unwrap();

    let delivery = store.parent_delivery(&continuation).unwrap();
    assert_eq!(delivery.result_fact_id, fact.id);
    assert_eq!(delivery.content.as_deref(), Some("Exact child result"));
    assert_eq!(delivery.claimed_by_turn_id.as_ref(), Some(&continuation));
    assert_eq!(delivery.state, ParentDeliveryState::Uncertain);
    assert!(
        store
            .claim_parent_delivery_ids(&parent, &continuation, &[fact.id])
            .is_err()
    );
    assert!(begin(&mut store, &parent, &continuation).is_err());
}
