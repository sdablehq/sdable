use super::work_round_start::{
    control, prepare_peer, running_with_preparation, select, settle, turns,
};
use super::*;
use sdable_core::{session::AgentTurnOutcome, work_round::WorkflowControl};

pub(super) fn run(app: &tauri::AppHandle, root: &Path, node: &Path) {
    let failures = prepare_peer(app, root, node);
    let state = app.state::<RegistryState>();
    select(&state, true, true);
    for (label, status, outcome) in [
        (
            "interrupted",
            AgentTurnStatus::Interrupted,
            AgentTurnOutcome::Interrupted,
        ),
        ("failed", AgentTurnStatus::Failed, AgentTurnOutcome::Failed),
        (
            "unknown",
            AgentTurnStatus::Interrupted,
            AgentTurnOutcome::Unknown,
        ),
    ] {
        let directory = root.join(label);
        fs::create_dir(&directory).unwrap();
        let fixture = Fixture::new(&state, &directory);
        let change = running_with_preparation(&state, &fixture, label, None, false);
        state
            .change
            .authority
            .write_owned(&change.project_id, |repo| {
                repo.save_workflow_control(
                    &change.project_id,
                    &WorkflowControl::paused(change.id.clone(), "hostRestart", 1),
                )
            })
            .unwrap();
        let session = tauri::async_runtime::block_on(
            crate::commands::intent_agent_session::ensure_intent_agent_session(
                state.clone(),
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
                format!("{label}:open"),
            ),
        )
        .unwrap()
        .session;
        let round =
            crate::commands::work_round::ensure_round_for_session(&state, &change, &session)
                .unwrap();
        let original_turn = TurnId::from(format!("{label}:original"));
        let workspace = state
            .git
            .execute_sync(|git| {
                crate::commands::verified_change_workspace(
                    git,
                    &fixture.project.source_path,
                    &change,
                )
            })
            .unwrap()
            .path;
        {
            let mut current = state.sessions.lock_session(&session.id).unwrap();
            let mut next = current.clone();
            next.record_provider_session(
                &session.id,
                "held-session".into(),
                workspace.to_string_lossy().into_owned(),
            )
            .unwrap();
            next.begin_turn(
                original_turn.clone(),
                &session.id,
                "isolated-model".into(),
                None,
                None,
                None,
                format!("{label}:input"),
                format!("{label}:assistant"),
                1,
            )
            .unwrap();
            if outcome == AgentTurnOutcome::Unknown {
                next.finish_turn_unknown(&original_turn, "fixture original outcome".into(), 2)
                    .unwrap();
            } else {
                next.finish_turn(
                    &original_turn,
                    status,
                    None,
                    Some("fixture original outcome".into()),
                    2,
                )
                .unwrap();
            }
            current.persist(next).unwrap();
        }
        failures.lock().unwrap().clear();
        let before = crate::commands::command_support::load_change_runtime(
            &state,
            &change.project_id,
            &change.id,
        )
        .unwrap();
        let before_rounds = state
            .change
            .authority
            .read_owned(&change.project_id, |repo| {
                repo.round_store(&change.project_id, &change.id)
            })
            .unwrap();
        print_record(
            "play前原轮次和Turn",
            json!({"rounds":before_rounds,"session":session,"turns":turns(&state,&change),"runtimeSessions":before.sessions.iter().map(|s|json!({"id":s.session.id,"active":s.active_turn})).collect::<Vec<_>>()}),
        );
        let result = tauri::async_runtime::block_on(
            crate::commands::work_round::playback::set_work_round_control(
                app.clone(),
                change.project_id.as_str().into(),
                change.id.as_str().into(),
                true,
                format!("{label}:explicit-play"),
            ),
        );
        let refusal = result.expect_err("play must return the original preparation refusal");
        print_record("原worker准备拒绝直接返回play", &refusal);
        settle(app);
        let reported = failures.lock().unwrap().clone();
        let crate::response::CommandError::Failure(primary) = refusal else {
            panic!("play must return its actual preparation failure");
        };
        assert_eq!(primary.code.get(), 30003);
        assert!(primary.error_id().is_some());
        assert!(
            reported
                .iter()
                .all(|error| error.error_id() == primary.error_id())
        );
        assert!(
            primary
                .technical_detail
                .contains("Workspace preparation is incomplete")
        );
        let runtime = crate::commands::command_support::load_change_runtime(
            &state,
            &change.project_id,
            &change.id,
        )
        .unwrap();
        let executions: Vec<_> = runtime
            .action_executions
            .iter()
            .filter(|action| action.kind == sdable_core::action::ActionKey::ImplementChange)
            .collect();
        print_record(
            "原worker准备失败的命令与执行回执",
            json!({"commandFailure":primary.diagnostic_data(),"executions":executions}),
        );
        let execution = executions
            .first()
            .expect("preparation has an execution receipt");
        assert_eq!(execution.error_code, Some(primary.code));
        assert_eq!(
            execution.result_summary.as_ref().unwrap()["data"]["errorId"],
            primary.error_id().unwrap()
        );
        let saved = control(&state, &change).unwrap();
        assert!(!saved.playing);
        let rounds = state
            .change
            .authority
            .read_owned(&change.project_id, |repo| {
                repo.round_store(&change.project_id, &change.id)
            })
            .unwrap();
        print_record("准备失败后轮次", &rounds);
        assert_eq!(rounds.rounds.len(), 1);
        let after = rounds.rounds.get(&round.round_id).unwrap();
        assert_eq!(after.worker_session_id, session.id);
        assert_eq!(
            after.worker_resume_count, 0,
            "a refused Turn consumes no continuation budget"
        );
        let actual_turns = turns(&state, &change);
        assert_eq!(actual_turns.len(), 1);
        assert_eq!(actual_turns[0].id, original_turn);
        print_record(
            "原Session续作准备失败",
            json!({
                "originalOutcome":label, "sessionId":session.id,"round":after,
                "control":saved,"executionCount":executions.len(),"commandFailure":primary.diagnostic_data(),"supervisedFailures":reported.len(),
                "turnCount":actual_turns.len(),"fixtureOriginalTurn":true,"realAgent":false,"nativeWindow":false,
            }),
        );
        for _ in 0..3 {
            emit_change_projection_invalidation(&state, &change.project_id);
        }
        settle(app);
        assert_eq!(turns(&state, &change).len(), 1);
        if label == "unknown" {
            failure_settlement(app, &state, &fixture, &change);
        }
    }
}

fn failure_settlement(
    app: &tauri::AppHandle,
    state: &RegistryState,
    fixture: &Fixture,
    change: &ChangeRecord,
) {
    use sdable_core::error::{ErrorInput, ErrorScope};
    let primary = ErrorScope::named("agentTurnFailed").source(std::io::Error::new(
        std::io::ErrorKind::PermissionDenied,
        "injected preparation refusal",
    ));
    state
        .change
        .authority
        .write_owned(&change.project_id, |repo| {
            repo.save_workflow_control(
                &change.project_id,
                &WorkflowControl::paused(change.id.clone(), "humanPaused", 4),
            )
        })
        .unwrap();
    let retained =
        tauri::async_runtime::block_on(crate::commands::work_round::record_start_failure(
            app.clone(),
            change.clone(),
            primary.clone().into(),
        ));
    let retained = ErrorScope::named("agentToolFailed").capture(retained);
    assert_eq!(retained.error_id(), primary.error_id());
    assert_eq!(
        control(state, change).unwrap().reason.as_deref(),
        Some("humanPaused")
    );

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
    let db = rusqlite::Connection::open(&fixture.database).unwrap();
    db.execute_batch("CREATE TRIGGER refuse_failure_settlement BEFORE UPDATE ON work_round_workflows BEGIN SELECT RAISE(ABORT,'injected workflow write failure'); END;").unwrap();
    let failed = tauri::async_runtime::block_on(crate::commands::work_round::record_start_failure(
        app.clone(),
        change.clone(),
        primary.clone().into(),
    ));
    let source = failed.find_source::<std::io::Error>().unwrap();
    assert_eq!(source.kind(), std::io::ErrorKind::PermissionDenied);
    let failed = ErrorScope::named("agentToolFailed").capture(failed);
    assert_eq!(failed.error_id(), primary.error_id());
    assert_eq!(failed.code, primary.code);
    let diagnostic = failed.diagnostic_data();
    let handling = diagnostic["handlingErrors"].as_array().unwrap();
    assert_eq!(handling.len(), 1);
    assert!(
        handling[0]["data"]["technicalDetail"]
            .as_str()
            .unwrap()
            .contains("injected workflow write failure")
    );
    assert!(
        control(state, change).unwrap().playing,
        "failed write must not fake a stop"
    );
    print_record(
        "失败结算保留主错误与已有暂停",
        json!({
            "primaryId":primary.error_id(),"primaryCode":primary.code,
            "retainedHumanPause":true,"diagnostic":diagnostic,"causeRetained":true,
            "stopWriteFailed":true,"playingAfterFailedWrite":true,"realAgent":false,
        }),
    );
    db.execute_batch("DROP TRIGGER refuse_failure_settlement;")
        .unwrap();
    let retried =
        tauri::async_runtime::block_on(crate::commands::work_round::record_start_failure(
            app.clone(),
            change.clone(),
            ErrorInput::from(primary.clone()),
        ));
    assert_eq!(
        ErrorScope::named("agentToolFailed")
            .capture(retried)
            .error_id(),
        primary.error_id()
    );
    assert_eq!(
        control(state, change).unwrap().reason.as_deref(),
        Some("workerUnavailable")
    );
    assert_eq!(turns(state, change).len(), 1);
    settle(app);
}
