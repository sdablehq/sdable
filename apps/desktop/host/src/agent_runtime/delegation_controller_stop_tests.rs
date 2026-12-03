#![cfg(test)]
use super::*;

#[test]
fn stopping_the_family_cuts_off_older_child_input_before_explicit_followup() {
    let mut family = family(1);
    let child = family.children[0].clone();
    let parent_turn = family.parent_guard.as_ref().unwrap().turn_id().clone();
    let (mut child_guard, _cancelled) = child_turn(&family, 0, "initial");
    let child_turn_id = child_guard.turn_id().clone();
    let old = family
        .controller
        .with_family_owned(&family.parent, |store| {
            let mut next = store.clone();
            let old = next
                .record_delegated_message(&family.parent, &parent_turn, &child, "old", "old body")
                .map_err(sdable_core::error::ErrorInput::source)?
                .fact;
            store.persist(next)?;
            Ok(old)
        })
        .unwrap();
    {
        let store = family.controller.read_family(&family.parent).unwrap();
        assert!(
            store
                .pending_delegated_messages_for_turn(&child, &child_turn_id)
                .iter()
                .any(|message| message.fact_id == old.id)
        );
    }

    family
        .controller
        .cancel_turn(family.parent.as_str())
        .unwrap();
    finish(&family.controller, &family.project, &mut child_guard);
    drop(child_guard);
    let mut parent_guard = family.parent_guard.take().unwrap();
    finish(&family.controller, &family.project, &mut parent_guard);
    drop(parent_guard);

    let new_parent_turn = TurnId::from("turn:parent:after-stop".to_owned());
    let new = family
        .controller
        .with_family_owned(&family.parent, |store| {
            let mut next = store.clone();
            next.begin_turn(
                new_parent_turn.clone(),
                &family.parent,
                "model".into(),
                None,
                None,
                Some("requestApproval".into()),
                "parent input".into(),
                "event:parent:after-stop".into(),
                10,
            )?;
            next.mark_turn_running(&new_parent_turn)?;
            let new = next
                .record_delegated_message(
                    &family.parent,
                    &new_parent_turn,
                    &child,
                    "new",
                    "new body",
                )
                .map_err(sdable_core::error::ErrorInput::source)?
                .fact;
            store.persist(next)?;
            Ok(new)
        })
        .unwrap();

    let admitted = family
        .controller
        .with_family_owned(&family.parent, |store| {
            let mut next = store.clone();
            let admitted = next
                .admit_delegated_followup(
                    &family.parent,
                    &new_parent_turn,
                    &child,
                    "followup:after-stop",
                    "new work",
                )
                .map_err(sdable_core::error::ErrorInput::source)?;
            store.persist(next)?;
            Ok(admitted)
        })
        .unwrap();
    assert!(admitted.created);
    let next_child_turn = admitted.turn_id.clone();
    let pending = family
        .controller
        .with_family_owned(&child, |store| {
            let mut next = store.clone();
            next.begin_turn(
                next_child_turn.clone(),
                &child,
                "model".into(),
                None,
                None,
                Some("requestApproval".into()),
                "child input".into(),
                "event:child:after-stop".into(),
                11,
            )?;
            next.mark_turn_running(&next_child_turn)?;
            let pending = next
                .pending_delegated_messages_for_turn(&child, &next_child_turn)
                .into_iter()
                .map(|message| message.fact_id)
                .collect::<Vec<_>>();
            store.persist(next)?;
            Ok(pending)
        })
        .unwrap();
    assert_eq!(pending, vec![new.id]);
    assert!(!pending.contains(&old.id));
}

#[test]
fn cancellation_before_provider_dispatch_releases_the_claimed_result() {
    let mut family = family(1);
    let child = family.children[0].clone();
    let mut first_parent = family.parent_guard.take().unwrap();
    finish(&family.controller, &family.project, &mut first_parent);
    drop(first_parent);

    let parent_turn = TurnId::from("turn:parent:starting".to_owned());
    let (cancel, _cancelled) = mpsc::channel();
    let mut guard = family
        .controller
        .register_turn(
            "stream:parent:starting".into(),
            family.project.clone(),
            family.parent.clone(),
            "model".into(),
            None,
            None,
            None,
            parent_turn.clone(),
            "fingerprint:starting".into(),
            "assistant:starting".into(),
            cancel,
        )
        .unwrap();
    let child_turn = TurnId::from("turn:child:0:initial".to_owned());
    let result = family
        .controller
        .with_family_owned(&family.parent, |store| {
            let mut next = store.clone();
            if next
                .session(&child)
                .is_some_and(|session| session.last_error.is_none())
            {
                next.mark_delegation_start_failed(&child, "launch failed".into())?;
            }
            let result = next
                .record_delegated_result(
                    &family.parent,
                    &parent_turn,
                    &child,
                    &child_turn,
                    "child result",
                )
                .map_err(sdable_core::error::ErrorInput::source)?
                .fact;
            next.claim_parent_delivery_ids(
                &family.parent,
                &parent_turn,
                std::slice::from_ref(&result.id),
            )
            .map_err(sdable_core::error::ErrorInput::source)?;
            store.persist(next)?;
            Ok(result)
        })
        .unwrap();

    family
        .controller
        .cancel_turn(family.parent.as_str())
        .unwrap();
    assert!(guard.mark_running().is_err());
    let mut interruption = sdable_core::error::ErrorScope::named("agentTurnFailed")
        .message("Agent turn stopped before Provider dispatch");
    guard.observe_interruption(&mut interruption).unwrap();
    guard.mark_terminal_persisted_for_test();
    drop(guard);

    let store = family.controller.read_family(&family.parent).unwrap();
    let stopped = store.turn(&parent_turn).unwrap();
    assert_eq!(stopped.status, AgentTurnStatus::Failed);
    assert_eq!(
        stopped.outcome,
        Some(sdable_core::session::AgentTurnOutcome::Failed)
    );
    let continuation = TurnId::from(format!("subagent-result:{}", child_turn.as_str()));
    let delivery = store.parent_delivery(&continuation).unwrap();
    assert_eq!(
        delivery.state,
        sdable_core::session::ParentDeliveryState::Pending
    );
    assert_eq!(delivery.claimed_by_turn_id, None);
    assert_eq!(delivery.content.as_deref(), Some("child result"));
    drop(store);

    let retry = TurnId::from("turn:parent:retry".to_owned());
    let claimed = family
        .controller
        .with_family_owned(&family.parent, |store| {
            let mut next = store.clone();
            next.begin_turn(
                retry.clone(),
                &family.parent,
                "model".into(),
                None,
                None,
                Some("requestApproval".into()),
                "retry input".into(),
                "event:parent:retry".into(),
                20,
            )?;
            next.mark_turn_running(&retry)?;
            let claimed = next
                .claim_parent_delivery_ids(&family.parent, &retry, std::slice::from_ref(&result.id))
                .map_err(sdable_core::error::ErrorInput::source)?;
            store.persist(next)?;
            Ok(claimed)
        })
        .unwrap();
    assert_eq!(claimed[0].claimed_by_turn_id.as_ref(), Some(&retry));
}
