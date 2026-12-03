use super::work_round_start::{
    control, prepare_peer_mode, running_with_preparation, select, settle, turns,
};
use super::*;
use sdable_core::{
    error::ErrorScope,
    work_round::{RoundHandoff, WorkReport, WorkRoundOutcome, WorkflowControl},
};

pub(super) fn run(app: &tauri::AppHandle, root: &Path, node: &Path) {
    prepare_peer_mode(app, root, node, true);
    for route in [
        "pendingReview",
        "readyContinue",
        "completed",
        "resumeExhausted",
        "reviewRejected",
        "mechanicalGap",
    ] {
        for mode in ["ordinary", "humanPaused", "writeFailure"] {
            run_case(app, root, route, mode);
        }
    }
    run_case(app, root, "completed", "noProgress");
}

fn run_case(app: &tauri::AppHandle, root: &Path, route: &'static str, mode: &str) {
    let state = app.state::<RegistryState>();
    select(&state, true, true);
    let tag = format!("{route}-{mode}");
    let directory = root.join(&tag);
    fs::create_dir(&directory).unwrap();
    let fixture = Fixture::new(&state, &directory);
    let change = running_with_preparation(&state, &fixture, &tag, None, true);
    let worker = tauri::async_runtime::block_on(
        crate::commands::intent_agent_session::ensure_intent_agent_session(
            app.state::<RegistryState>(),
            change.project_id.as_str().into(),
            sdable_core::session::SessionSpace::Changes,
            Some(sdable_core::session::SessionSubject::Change {
                change_id: change.id.clone(),
            }),
            None,
            sdable_core::session::AgentTrigger::Run,
            None,
            None,
            None,
            None,
            format!("{tag}:open"),
        ),
    )
    .unwrap()
    .session;
    let round =
        crate::commands::work_round::ensure_round_for_session(&state, &change, &worker).unwrap();
    let original: TurnId = if route == "resumeExhausted" {
        crate::commands::startup_execution::target::turn_id(
            &crate::commands::work_round::admission::worker_resume_command(&round),
        )
    } else {
        format!("{tag}:old-turn").into()
    };
    {
        let mut current = state.sessions.lock_session(&worker.id).unwrap();
        let mut next = current.clone();
        next.begin_turn(
            original.clone(),
            &worker.id,
            "isolated-model".into(),
            None,
            None,
            None,
            format!("{tag}:input"),
            format!("{tag}:assistant"),
            1,
        )
        .unwrap();
        next.finish_turn(
            &original,
            if route == "resumeExhausted" {
                AgentTurnStatus::Interrupted
            } else {
                AgentTurnStatus::Completed
            },
            None,
            None,
            2,
        )
        .unwrap();
        current.persist(next).unwrap();
    }
    let db = rusqlite::Connection::open(&fixture.database).unwrap();
    if route == "resumeExhausted" {
        let mut exhausted = round.clone();
        exhausted.worker_resume_count = 1;
        db.execute(
            "UPDATE work_rounds SET record_json=?1 WHERE id=?2",
            rusqlite::params![serde_json::to_string(&exhausted).unwrap(), round.round_id],
        )
        .unwrap();
    }
    if route == "readyContinue" {
        let execution = crate::commands::implement_change_execution::ensure_implementation_receipt(
            app, &worker, "probe",
        )
        .unwrap();
        state
            .change
            .authority
            .write_owned(&change.project_id, |repo| {
                repo.submit_ready_request(
                    &change.project_id,
                    &execution.id,
                    "fixture-continue",
                    &worker.id,
                    &original,
                    "test(worker): 换轮失败回读\n",
                    &WorkReport {
                        author_summary: "预置已结算 continue，测试换轮错误传播。".into(),
                        verification: "本条仅是准备事实。".into(),
                        unresolved_gaps: "没有真实 Agent。".into(),
                    },
                    3,
                )?;
                repo.settle_ready_request(
                    &change.project_id,
                    &execution.id,
                    "fixture-continue",
                    Ok(json!({"status":"continue"})),
                    4,
                )
            })
            .unwrap();
    }
    if route == "pendingReview" {
        state
            .change
            .authority
            .write_owned(&change.project_id, |repo| {
                repo.reject_round_with_handoff(
                    &change.project_id,
                    &change.id,
                    &round.round_id,
                    WorkRoundOutcome::Rejected,
                    RoundHandoff {
                        handoff_id: sdable_core::work_round::handoff_identity(&round.round_id),
                        round_id: round.round_id.clone(),
                        change_id: change.id.clone(),
                        attempt_id: round.attempt_id.clone(),
                        reason: "reviewRejected".into(),
                        failed_items: vec![],
                        review: None,
                        previous_work_report: None,
                        material_basis: None,
                        delivered: false,
                        created_at_ms: 3,
                        delivered_at_ms: None,
                    },
                    None,
                    3,
                )
            })
            .unwrap();
    }
    state
        .change
        .authority
        .write_owned(&change.project_id, |repo| {
            repo.save_workflow_control(
                &change.project_id,
                &WorkflowControl::playing(change.id.clone(), 5),
            )
        })
        .unwrap();
    select(&state, false, true);
    let held = state.agent_intents.lock().unwrap();
    let task_app = app.clone();
    let task_change = change.clone();
    let task_worker = worker.clone();
    let task_original = original.clone();
    let task = std::thread::spawn(move || {
        tauri::async_runtime::block_on(async {
            match route {
                "reviewRejected" => {
                    crate::commands::work_round::after_review_rejected(
                        &task_app,
                        task_change,
                        None,
                        None,
                    )
                    .await
                }
                "mechanicalGap" => {
                    crate::commands::work_round::after_review_mechanical_gap(
                        &task_app,
                        task_change,
                        None,
                        None,
                        json!({"kind":"mechanicalGap","message":"fixture predicate gap"}),
                    )
                    .await
                }
                _ => {
                    crate::commands::work_round::reconcile_release(
                        &task_app,
                        &task_worker.id,
                        &task_original,
                    )
                    .await
                }
            }
        })
    });
    if route != "pendingReview" {
        let deadline = std::time::Instant::now() + Duration::from_secs(15);
        loop {
            let closed = state
                .change
                .authority
                .read_owned(&change.project_id, |repo| {
                    Ok(
                        !repo.round_store(&change.project_id, &change.id)?.rounds[&round.round_id]
                            .is_open(),
                    )
                })
                .unwrap();
            if closed {
                break;
            }
            assert!(
                !task.is_finished(),
                "{tag}: exited before the expected handoff"
            );
            assert!(
                std::time::Instant::now() < deadline,
                "{tag}: handoff timed out"
            );
            std::thread::sleep(Duration::from_millis(5));
        }
    }
    std::thread::sleep(Duration::from_millis(300));
    assert!(
        !task.is_finished(),
        "{tag}: preparation must still be blocked"
    );
    if mode == "humanPaused" || mode == "noProgress" {
        if mode == "humanPaused" {
            crate::commands::work_round::admission::pause(
                &state.execution_registry,
                &state.change.authority,
                &change.project_id,
                &change.id,
            )
            .unwrap();
        } else {
            state
                .change
                .authority
                .write_owned(&change.project_id, |repo| {
                    repo.save_workflow_control(
                        &change.project_id,
                        &WorkflowControl::paused(change.id.clone(), mode, 6),
                    )
                })
                .unwrap();
        }
    }
    if mode == "writeFailure" {
        db.execute_batch("CREATE TRIGGER refuse_failure_settlement BEFORE UPDATE ON work_round_workflows BEGIN SELECT RAISE(ABORT,'injected workflow write failure'); END;").unwrap();
    }
    drop(held);
    let error = task
        .join()
        .unwrap()
        .expect_err(&format!("{tag}: must propagate preparation failure"));
    let primary = ErrorScope::named("agentToolFailed").capture(error);
    assert_eq!(primary.code.get(), 30501, "{tag}: {primary:?}");
    assert_eq!(
        primary.technical_detail,
        "No Agent candidate could be prepared: Agent unavailable-agent was not usable",
        "{tag}: {primary:?}"
    );
    let diagnostic = primary.diagnostic_data();
    let handling = diagnostic["handlingErrors"].as_array().unwrap();
    let saved = control(&state, &change).unwrap();
    if mode == "writeFailure" {
        assert!(saved.playing, "{tag}: failed write cannot fake a pause");
        assert_eq!(handling.len(), 1, "{tag}: {diagnostic}");
        assert!(
            handling[0]["data"]["technicalDetail"]
                .as_str()
                .unwrap()
                .contains("injected workflow write failure")
        );
        db.execute_batch("DROP TRIGGER refuse_failure_settlement;")
            .unwrap();
        let retried =
            tauri::async_runtime::block_on(crate::commands::work_round::record_start_failure(
                app.clone(),
                change.clone(),
                primary.clone().into(),
            ));
        assert_eq!(
            ErrorScope::named("agentToolFailed")
                .capture(retried)
                .error_id(),
            primary.error_id()
        );
        assert_eq!(
            control(&state, &change).unwrap().reason.as_deref(),
            Some("workerUnavailable")
        );
    } else {
        assert!(handling.is_empty(), "{tag}: {diagnostic}");
        assert!(!saved.playing);
        assert_eq!(
            saved.reason.as_deref(),
            Some(if mode == "ordinary" {
                "workerUnavailable"
            } else {
                mode
            })
        );
    }
    assert_eq!(
        turns(&state, &change).len(),
        1,
        "{tag}: no new Turn admitted"
    );
    let rounds = state
        .change
        .authority
        .read_owned(&change.project_id, |repo| {
            repo.round_store(&change.project_id, &change.id)
        })
        .unwrap();
    assert_eq!(rounds.rounds.len(), 1);
    assert!(!rounds.rounds[&round.round_id].is_open());
    assert!(!rounds.handoffs.is_empty());
    print_record(
        "自动换轮失败单一结算",
        json!({"route":route,"mode":mode,"control":saved,"diagnostic":diagnostic,
        "round":rounds.rounds[&round.round_id],"turnCount":1,"fixturePreviousTurn":true,
        "formalReviewExecuted":false,"realAgent":false,"nativeWindow":false,"processRestart":false}),
    );
    settle(app);
}
