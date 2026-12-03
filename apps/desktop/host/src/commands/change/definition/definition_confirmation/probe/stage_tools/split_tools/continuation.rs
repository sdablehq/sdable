use super::super::*;
use sdable_core::session::{AgentTurnStatus, SessionAnchorKind, SessionId, SessionMessageSource};
use std::time::{Duration, Instant};

fn settle_tasks(app: &tauri::AppHandle) {
    let owner = crate::control_plane::task_supervisor::supervisor(app).unwrap();
    assert!(
        tauri::async_runtime::block_on(
            owner.wait_settled(Instant::now() + Duration::from_secs(15), false)
        )
        .unwrap(),
        "the managed continuation task must settle"
    );
}

fn wait_for_turn(state: &RegistryState, session: &SessionId, turn: &TurnId) -> bool {
    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline {
        if state
            .sessions
            .lock_session(session)
            .unwrap()
            .turn(turn)
            .is_some()
        {
            return true;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    false
}

fn select_probe_agent(state: &RegistryState) {
    let mut fingerprint = state.agent_metadata.lock().unwrap().entries[ADAPTER]
        .runtime_fingerprint
        .clone();
    fingerprint.agent = ADAPTER.into();
    let mut current = state.agent_intents.lock().unwrap();
    let mut next = current.clone();
    next.default_selections = vec![agents::intents::IntentSelection {
        agent: ADAPTER.into(),
        model: "isolated-model".into(),
        reasoning_effort: None,
        service_tier: None,
        managed_execution_permission: Some(agents::AgentPermissionMode::RequestApproval),
        runtime_fingerprint: fingerprint,
    }];
    current.commit(next).unwrap();
}

pub(super) fn run(
    app: &tauri::AppHandle,
    state: &RegistryState,
    running: &ChangeRecord,
    workspace: &Path,
) {
    tauri::async_runtime::block_on(
        crate::commands::workspace_preparation::prepare_attempt_workspace(
            state,
            &running.project_id,
            running.attempt_id.as_ref().unwrap(),
        ),
    )
    .unwrap();
    let parent = open_session(state, running, "split:continuation-parent");
    let source_turn = TurnId::from("split:continuation-source".to_owned());
    let (child_turn_id, second_child) = {
        let mut current = state.sessions.lock_session(&parent.id).unwrap();
        let mut next = current.clone();
        next.bind_intent(&parent.id, sdable_core::session::AgentTrigger::Run)
            .unwrap();
        next.begin_turn(
            source_turn.clone(),
            &parent.id,
            "isolated-model".into(),
            None,
            None,
            Some("requestApproval".into()),
            "continuation parent input".into(),
            "assistant:continuation-parent".into(),
            1,
        )
        .unwrap();
        next.bind_turn_intent(
            &source_turn,
            sdable_core::session::IntentPromptSnapshot {
                intent: sdable_core::session::AgentIntent::Execute,
                configuration_revision: 0,
                prompt: "Continuation probe input.".into(),
                subagent_model_preference: None,
            },
        )
        .unwrap();
        next.mark_turn_running(&source_turn).unwrap();
        next.admit_human_anchor(
            &parent.id,
            &source_turn,
            &format!("user:{}", source_turn.as_str()),
            sdable_core::session::SessionAnchorKind::UserMessage,
            sdable_core::session::SessionMessageSource::Composer,
            "Observe the managed parent continuation.",
        )
        .unwrap();
        next.record_provider_session(
            &parent.id,
            "stage-discovery".into(),
            workspace.to_string_lossy().into_owned(),
        )
        .unwrap();
        let child = next
            .admit_delegated_session(
                &parent.id,
                &source_turn,
                "split:continuation-child",
                "continuation child",
                ADAPTER,
                "isolated-model",
                None,
                None,
            )
            .unwrap()
            .session;
        let child = next
            .bind_delegated_workspace(&child.id, workspace.to_string_lossy().into_owned())
            .unwrap();
        let child_turn_id = TurnId::from(format!(
            "split:continuation-child-failure:{}",
            child.id.as_str()
        ));
        next.mark_delegation_start_failed(
            &child.id,
            "The child failed to start during the probe.".into(),
        )
        .unwrap();
        next.record_delegated_result(
            &parent.id,
            &source_turn,
            &child.id,
            &child_turn_id,
            "The child settled. Continue the parent task once.",
        )
        .unwrap();
        let second = next
            .admit_delegated_session(
                &parent.id,
                &source_turn,
                "split:second-continuation-child",
                "second continuation child",
                ADAPTER,
                "isolated-model",
                None,
                None,
            )
            .unwrap()
            .session;
        next.bind_delegated_workspace(&second.id, workspace.to_string_lossy().into_owned())
            .unwrap();
        current.persist(next).unwrap();
        (child_turn_id, second.id)
    };
    let continuation_id = TurnId::from(format!("subagent-result:{}", child_turn_id.as_str()));
    {
        let mut current = state.sessions.lock_session(&parent.id).unwrap();
        let mut next = current.clone();
        next.finish_turn(&source_turn, AgentTurnStatus::Completed, None, None, 30)
            .unwrap();
        current.persist(next).unwrap();
    }

    select_probe_agent(state);
    crate::commands::subagents::resume_pending_parent_deliveries(
        app,
        &parent.id,
        OutputLocale::EnUs,
    )
    .unwrap();
    assert!(
        wait_for_turn(state, &parent.id, &continuation_id),
        "the settled child result must admit one managed parent continuation"
    );
    {
        let store = state.sessions.read_family(&parent.id).unwrap();
        let delivery = store.parent_delivery(&continuation_id).unwrap();
        assert_eq!(
            delivery.claimed_by_turn_id.as_ref(),
            Some(&continuation_id),
            "the continuation Turn must claim the settled result"
        );
    }
    crate::commands::subagents::resume_pending_parent_deliveries(
        app,
        &parent.id,
        OutputLocale::EnUs,
    )
    .unwrap();
    settle_tasks(app);
    let store = state.sessions.read_family(&parent.id).unwrap();
    let count = store
        .turns_for_session(&parent.id)
        .into_iter()
        .filter(|turn| turn.id == continuation_id)
        .count();
    assert_eq!(count, 1, "one result admits at most one continuation Turn");
    let first_turn = store.turn(&continuation_id).unwrap();
    assert_eq!(
        first_turn.status,
        AgentTurnStatus::Completed,
        "the managed continuation Turn must actually run to completion: {:?}",
        first_turn.error
    );
    let first_anchor = store
        .anchors_for_session(&parent.id)
        .into_iter()
        .find(|anchor| {
            anchor.active
                && anchor.turn_id.as_ref() == Some(&continuation_id)
                && anchor.kind == SessionAnchorKind::HumanCommand
                && anchor.source == Some(SessionMessageSource::Delegated)
        })
        .expect("the Host must persist a delegated input anchor");
    drop(store);

    let second_child_turn = TurnId::from("split:second-continuation-child-failure".to_owned());
    let second_continuation =
        TurnId::from(format!("subagent-result:{}", second_child_turn.as_str()));
    state
        .sessions
        .with_family_owned(&parent.id, |owner| {
            let mut next = owner.clone();
            next.mark_delegation_start_failed(
                &second_child,
                "The second child failed to start.".into(),
            )?;
            next.record_delegated_result(
                &parent.id,
                &source_turn,
                &second_child,
                &second_child_turn,
                "The second child settled.",
            )?;
            owner.persist(next)
        })
        .unwrap();
    crate::commands::subagents::resume_pending_parent_deliveries(
        app,
        &parent.id,
        OutputLocale::EnUs,
    )
    .unwrap();
    settle_tasks(app);
    let second_turn = {
        let store = state.sessions.read_family(&parent.id).unwrap();
        let turn = store.turn(&second_continuation);
        assert_eq!(
            turn.as_ref().map(|turn| turn.status),
            Some(AgentTurnStatus::Completed),
            "the second result from the original source must complete: {:?}",
            turn.as_ref().and_then(|turn| turn.error.as_deref())
        );
        turn.unwrap()
    };

    let blocked_source = TurnId::from("split:blocked-source".to_owned());
    let (blocked_child, blocked_child_turn) = {
        let mut current = state.sessions.lock_session(&parent.id).unwrap();
        let mut next = current.clone();
        next.begin_turn(
            blocked_source.clone(),
            &parent.id,
            "isolated-model".into(),
            None,
            None,
            Some("requestApproval".into()),
            "blocked parent input".into(),
            "assistant:blocked-parent".into(),
            50,
        )
        .unwrap();
        next.mark_turn_running(&blocked_source).unwrap();
        next.admit_human_anchor(
            &parent.id,
            &blocked_source,
            &format!("user:{}", blocked_source.as_str()),
            sdable_core::session::SessionAnchorKind::UserMessage,
            sdable_core::session::SessionMessageSource::Composer,
            "Observe a blocked continuation.",
        )
        .unwrap();
        let blocked = next
            .admit_delegated_session(
                &parent.id,
                &blocked_source,
                "split:blocked-child",
                "blocked continuation child",
                ADAPTER,
                "isolated-model",
                None,
                None,
            )
            .unwrap()
            .session;
        let blocked = next
            .bind_delegated_workspace(&blocked.id, workspace.to_string_lossy().into_owned())
            .unwrap();
        let blocked_turn = TurnId::from(format!(
            "split:blocked-child-failure:{}",
            blocked.id.as_str()
        ));
        next.mark_delegation_start_failed(&blocked.id, "The blocked child failed to start.".into())
            .unwrap();
        next.record_delegated_result(
            &parent.id,
            &blocked_source,
            &blocked.id,
            &blocked_turn,
            "This result must wait while the parent queue is paused.",
        )
        .unwrap();
        next.finish_turn(&blocked_source, AgentTurnStatus::Completed, None, None, 52)
            .unwrap();
        next.pause_message_queue(&parent.id, None);
        current.persist(next).unwrap();
        (blocked, blocked_turn)
    };
    let blocked_continuation =
        TurnId::from(format!("subagent-result:{}", blocked_child_turn.as_str()));
    crate::commands::subagents::resume_pending_parent_deliveries(
        app,
        &parent.id,
        OutputLocale::EnUs,
    )
    .unwrap();
    std::thread::sleep(Duration::from_millis(300));
    let store = state.sessions.read_family(&parent.id).unwrap();
    assert!(
        store.turn(&blocked_continuation).is_none(),
        "a paused parent must not start a continuation Turn"
    );
    let delivery = store.parent_delivery(&blocked_continuation).unwrap();
    assert_eq!(
        delivery.state,
        sdable_core::session::ParentDeliveryState::Pending
    );
    assert!(delivery.content.is_some());
    drop(store);

    print_record(
        "split_parent_continuation",
        json!({
            "change":running.id,
            "parentSession":parent.id,
            "continuationTurn":continuation_id,
            "continuationStatus":first_turn.status,
            "continuationAnchor":first_anchor,
            "secondContinuationTurn":second_turn.id,
            "secondContinuationStatus":second_turn.status,
            "sourceTurn":source_turn,
            "admittedOnce":true,
            "resultClaimedOnce":true,
            "pausedParentBlocked":true,
            "blockedChild":blocked_child.id,
            "blockedContinuation":blocked_continuation,
        }),
    );
}
