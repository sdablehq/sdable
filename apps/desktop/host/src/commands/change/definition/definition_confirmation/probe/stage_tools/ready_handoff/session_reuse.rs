use super::*;
use crate::commands::subagents::resume_pending_parent_deliveries;
use sdable_core::work_round::{WorkRoundOutcome, WorkflowControl};

pub(super) fn observe(
    app: &tauri::AppHandle,
    root: &Path,
    state: &RegistryState,
    handoff: &Handoff,
) {
    let family = state.sessions.read_family(&handoff.worker).unwrap();
    let worker = family.session(&handoff.worker).unwrap();
    let old_deliveries = family.undelivered_parent_results(&worker.id);
    assert_eq!(old_deliveries.len(), 2);
    let before = family.turns_for_session(&worker.id).len();
    drop(family);
    let project = &worker.project_id;
    let change = &handoff.change;
    let (old, new) = state
        .change
        .authority
        .write_owned(project, |repo| {
            let old = repo.current_work_round(project, change)?.unwrap();
            let now = crate::control_plane::now_ms()?;
            repo.close_work_round(
                project,
                change,
                &old.round_id,
                WorkRoundOutcome::Rejected,
                now,
            )?;
            repo.continue_work_round_worker(project, &worker, now)?;
            repo.save_workflow_control(project, &WorkflowControl::playing(change.clone(), now))?;
            let new = repo.current_work_round(project, change)?.unwrap();
            Ok((old, new))
        })
        .unwrap();
    assert_eq!(old.submission_id.as_deref(), Some(handoff.request.as_str()));
    assert_ne!(old.round_id, new.round_id);
    assert_eq!(old.worker_session_id, worker.id);
    assert_eq!(new.worker_session_id, worker.id);
    assert!(new.submission_id.is_none());

    let peer = root.join("stage-peer.mjs");
    let script = fs::read_to_string(&peer).unwrap();
    let hold = "return; // Hold the Review in flight until the isolated Host exits.";
    assert!(script.contains(hold));
    fs::write(&peer, script.replace(hold, "")).unwrap();
    tauri::async_runtime::block_on(
        crate::commands::agent_model_discovery::refresh_agent_models(
            app.clone(),
            app.state::<RegistryState>(),
            ADAPTER.into(),
        ),
    )
    .unwrap();

    let family = state.sessions.read_family(&worker.id).unwrap();
    for delivery in &old_deliveries {
        let source = family
            .delegated_parent_continuation(&worker.id, &delivery.continuation_turn_id)
            .unwrap();
        assert_eq!(source.id, handoff.worker_turn);
    }
    drop(family);
    let recheck = || {
        resume_pending_parent_deliveries(app, &worker.id, OutputLocale::EnUs).unwrap();
        drain(app);
    };
    recheck();
    let family = state.sessions.read_family(&worker.id).unwrap();
    assert_eq!(family.turns_for_session(&worker.id).len(), before);
    assert_eq!(
        family.undelivered_parent_results(&worker.id),
        old_deliveries
    );
    drop(family);

    let workspace = Path::new(worker.provider_workspace.as_ref().unwrap());
    let mut turn = start_turn(state, &worker, "ready-handoff:reused-worker-turn");
    turn.bind_workspace(workspace).unwrap();
    let source = turn.turn_id().clone();
    let results = seed_pending_results(state, workspace, &worker, &source, 1);
    let continuation = TurnId::from(format!("subagent-result:{}", results[0].0.as_str()));
    settle_worker(state, &worker, &source);
    turn.mark_terminal_persisted_for_test();
    drop(turn);
    recheck();
    recheck();

    let family = state.sessions.read_family(&worker.id).unwrap();
    let delivery = family.parent_delivery(&continuation).unwrap();
    let continued = family.turn(&continuation).unwrap();
    let total = family.turns_for_session(&worker.id).len();
    assert_eq!(
        total,
        before + 2,
        "one fixture source and one admitted continuation"
    );
    assert_eq!(continued.status, AgentTurnStatus::Completed);
    assert_eq!(delivery.claimed_by_turn_id.as_ref(), Some(&continuation));
    let old_deliveries_after_new_turn = old_deliveries
        .iter()
        .map(|old| {
            assert!(family.turn(&old.continuation_turn_id).is_none());
            family.parent_delivery(&old.continuation_turn_id).unwrap()
        })
        .collect::<Vec<_>>();
    print_record(
        "ready_handoff_session_reuse",
        json!({
            "worker":worker.id, "oldRound":old.round_id, "newRound":new.round_id,
            "oldSourceTurn":handoff.worker_turn, "oldResultsAfterOldRecheck":old_deliveries,
            "oldResultsAfterNewTurn":old_deliveries_after_new_turn, "oldContinuationTurns":0,
            "newSourceTurn":source, "newContinuation":continued.id,
            "newContinuationStatus":continued.status, "newClaim":delivery.claimed_by_turn_id,
            "workerTurnsBeforeReuse":before, "workerTurnsAfterRechecks":total,
            "newContinuationTurns":total-before-1, "totalControlledPrompts":prompt_count(root),
        }),
    );
}
