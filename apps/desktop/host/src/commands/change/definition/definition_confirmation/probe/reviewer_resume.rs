use super::work_round_start::{prepare_peer_mode, running_with_preparation, select, settle, turns};
use super::*;
use sdable_core::{error::ErrorScope, work_round::WorkflowControl};

pub(super) fn run(app: &tauri::AppHandle, root: &Path, node: &Path) {
    let failures = prepare_peer_mode(app, root, node, true);
    let script = root.join("work-round-peer.mjs");
    let marker = root.join("refuse-reviewer-continuation");
    let source = fs::read_to_string(&script).unwrap();
    let marker_literal = serde_json::to_string(&marker).unwrap();
    fs::write(&script, format!("import {{existsSync}} from 'node:fs';\n{}", source.replace(
        "if(r.method==='session/prompt') {",
        &format!("if(r.method==='session/prompt') {{ if(existsSync({marker_literal}) && JSON.stringify(r.params).includes('Your previous Turn ended')) {{ process.stdout.write(JSON.stringify({{jsonrpc:'2.0',id:r.id,error:{{code:-32000,message:'reviewer continuation deliberately refused'}}}})+'\\n'); return; }}")
    ))).unwrap();
    scenario(app, root, &failures, false);
    fs::write(marker, "refuse only the bounded continuation").unwrap();
    scenario(app, root, &failures, true);
}

fn scenario(
    app: &tauri::AppHandle,
    root: &Path,
    failures: &Arc<Mutex<Vec<sdable_core::error::ScopedError>>>,
    refuse: bool,
) {
    let state = app.state::<RegistryState>();
    select(&state, true, true);
    let directory = root.join(if refuse {
        "reviewer-failure"
    } else {
        "reviewer"
    });
    fs::create_dir(&directory).unwrap();
    let fixture = Fixture::new(&state, &directory);
    let change = running_with_preparation(&state, &fixture, "reviewer", None, true);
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
    let worker = tauri::async_runtime::block_on(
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
            "reviewer:worker".into(),
        ),
    )
    .unwrap()
    .session;
    let round =
        crate::commands::work_round::ensure_round_for_session(&state, &change, &worker).unwrap();
    let (cancel, _) = mpsc::channel();
    let mut guard = state
        .sessions
        .register_turn(
            "reviewer:worker".into(),
            change.project_id.clone(),
            worker.id.clone(),
            "isolated-model".into(),
            None,
            None,
            Some("requestApproval".into()),
            format!("{}:worker-turn", change.id.as_str()).into(),
            "worker-input".into(),
            "worker-output".into(),
            cancel,
        )
        .unwrap();
    guard.mark_running().unwrap();
    state
        .change
        .authority
        .write_owned(&change.project_id, |repo| {
            repo.save_workflow_control(
                &change.project_id,
                &WorkflowControl::playing(change.id.clone(), 2),
            )
        })
        .unwrap();
    let invocation = agents::ToolInvocation::from_bridge(
        worker.id.as_str(),
        &json!({"invocationId":"reviewer-ready"}),
    )
    .unwrap();
    let submitted = agents::with_tool_invocation(invocation, || {
        crate::commands::ready_request::handle(
            app,
            &worker,
            guard.turn_id(),
            None,
            OutputLocale::ZhCn,
            "submit",
            json!({"requestKey":"reviewer:missing",
            "commitMessage":"test(review): 验证原 reviewer 一次续作\n",
            "workReport":{"authorSummary":"验证正常结束未交结论的原 reviewer 恢复。",
                "verification":"实际 Ready handler、生产 ACP dispatch、SQLite 回读。",
                "unresolvedGaps":"受控 ACP，不是真实模型或原生窗口。"}}),
        )
    })
    .unwrap();
    assert_eq!(submitted["status"], "working");
    {
        let mut owner = state.sessions.lock_session(&worker.id).unwrap();
        let mut next = owner.clone();
        next.finish_turn(
            guard.turn_id(),
            AgentTurnStatus::Completed,
            None,
            None,
            guard.started_at_ms() + 1,
        )
        .unwrap();
        owner.persist(next).unwrap();
        guard.mark_terminal_persisted_for_test();
    }
    drop(guard);
    settle(app);
    let (actions, evidence, rounds) = state
        .change
        .authority
        .read_owned(&change.project_id, |repo| {
            Ok((
                repo.actions_for_change(&change.project_id, &change.id)?,
                repo.evidence_for_change(&change.project_id, &change.id)?,
                repo.rounds_for_change(&change.project_id, &change.id)?,
            ))
        })
        .unwrap();
    let after = &rounds.rounds[&round.round_id];
    let reviewer = after.review_session_id.as_ref().unwrap();
    let actual = turns(&state, &change);
    let reviewer_turns: Vec<_> = actual
        .iter()
        .filter(|turn| &turn.session_id == reviewer)
        .collect();
    print_record(
        "reviewer恢复现场",
        json!({"submit":submitted,"round":after,
        "reviewFailure":evidence.review_for_session(reviewer).map(|r|&r.failure_diagnostic),
        "request":actions.submission_by_id(submitted["requestId"].as_str().unwrap()),
        "turns":actual.iter().map(|t|json!({"id":t.id,"status":t.status,"outcome":t.outcome,"error":t.error})).collect::<Vec<_>>(),
        "reported":failures.lock().unwrap().iter().map(|e|e.diagnostic_data()).collect::<Vec<_>>() }),
    );
    assert_eq!(reviewer_turns.len(), 2);
    assert_eq!(after.reviewer_resume_count, 1);
    assert!(
        reviewer_turns
            .iter()
            .filter(|turn| turn.id
                != crate::commands::work_round::admission::reviewer_resume_turn(
                    &change.id, reviewer
                ))
            .all(|turn| turn.outcome == Some(sdable_core::session::AgentTurnOutcome::Completed))
    );
    let resume = crate::commands::work_round::admission::reviewer_resume_turn(&change.id, reviewer);
    assert!(reviewer_turns.iter().any(|turn| turn.id == resume));
    let request = actions
        .submission_by_id(submitted["requestId"].as_str().unwrap())
        .unwrap();
    assert_eq!(
        request.status,
        sdable_core::action::ready_request::ReadyRequestStatus::Failed
    );
    assert_eq!(
        evidence
            .review_for_session(reviewer)
            .unwrap()
            .ready_request_id
            .as_deref(),
        Some(request.request_id.as_str())
    );
    assert_eq!(rounds.rounds.len(), 1);
    assert_eq!(
        super::work_round_start::control(&state, &change)
            .unwrap()
            .reason
            .as_deref(),
        Some("reviewerUnavailable")
    );
    if refuse {
        let result = request.result.as_ref().unwrap();
        assert!(
            request
                .error
                .as_deref()
                .unwrap()
                .contains("reviewer continuation deliberately refused")
        );
        let diagnostics = app.state::<crate::startup::StartupDiagnostics>().snapshot();
        assert!(
            diagnostics.iter().any(
                |e| Some(e.id.as_str()) == result["data"]["errorId"].as_str() && e.code == 30003
            )
        );
        let diagnostic = evidence
            .review_for_session(reviewer)
            .unwrap()
            .failure_diagnostic
            .as_ref()
            .unwrap();
        assert_eq!(diagnostic["data"]["errorId"], result["data"]["errorId"]);
        assert!(
            reviewer_turns.iter().any(|t| t.id == resume
                && t.outcome == Some(sdable_core::session::AgentTurnOutcome::Failed))
        );
    } else {
        assert!(
            reviewer_turns
                .iter()
                .all(|t| t.outcome == Some(sdable_core::session::AgentTurnOutcome::Completed))
        );
    }
    print_record(
        if refuse {
            "reviewer续作真实传输错误身份保留"
        } else {
            "Ready无结果生产回调原reviewer只续作一次"
        },
        json!({
            "submit":submitted,"request":request,"round":after,"reviewerTurns":reviewer_turns.iter().map(|t|json!({"id":t.id,"sessionId":t.session_id,"outcome":t.outcome,"error":t.error})).collect::<Vec<_>>(),
            "reported":failures.lock().unwrap().iter().map(|e|e.diagnostic_data()).collect::<Vec<_>>(),
            "hostDiagnostics":app.state::<crate::startup::StartupDiagnostics>().snapshot(),
            "realAgent":false,"scriptedACP":true,"nativeWindow":false,"processRestart":false
        }),
    );
    if !refuse {
        failure_settlement(app, &state, &fixture, &change);
    }
}

fn failure_settlement(
    app: &tauri::AppHandle,
    state: &RegistryState,
    fixture: &Fixture,
    change: &ChangeRecord,
) {
    let primary = ErrorScope::named("agentTurnFailed").source(std::io::Error::new(
        std::io::ErrorKind::PermissionDenied,
        "reviewer continuation input refused",
    ));
    state
        .change
        .authority
        .write_owned(&change.project_id, |repo| {
            repo.save_workflow_control(
                &change.project_id,
                &WorkflowControl::playing(change.id.clone(), 8),
            )
        })
        .unwrap();
    let db = rusqlite::Connection::open(&fixture.database).unwrap();
    db.execute_batch("CREATE TRIGGER refuse_reviewer_stop BEFORE UPDATE ON work_round_workflows BEGIN SELECT RAISE(ABORT,'reviewer stop write failure'); END;").unwrap();
    let failed =
        tauri::async_runtime::block_on(crate::commands::work_round::record_dispatch_failure(
            app.clone(),
            change.clone(),
            primary.clone().into(),
            "reviewerUnavailable",
        ));
    assert_eq!(
        failed.find_source::<std::io::Error>().unwrap().kind(),
        std::io::ErrorKind::PermissionDenied
    );
    let failed = ErrorScope::named("agentToolFailed").capture(failed);
    assert_eq!(failed.error_id(), primary.error_id());
    assert_eq!(failed.code, primary.code);
    assert_eq!(
        failed.diagnostic_data()["handlingErrors"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    print_record("reviewer停止写入失败保留主错误", failed.diagnostic_data());
    assert!(
        super::work_round_start::control(state, change)
            .unwrap()
            .playing
    );
    db.execute_batch("DROP TRIGGER refuse_reviewer_stop;")
        .unwrap();
    let retried =
        tauri::async_runtime::block_on(crate::commands::work_round::record_dispatch_failure(
            app.clone(),
            change.clone(),
            primary.clone().into(),
            "reviewerUnavailable",
        ));
    let retried = ErrorScope::named("agentToolFailed").capture(retried);
    assert_eq!(retried.error_id(), primary.error_id());
    assert_eq!(
        super::work_round_start::control(state, change)
            .unwrap()
            .reason
            .as_deref(),
        Some("reviewerUnavailable")
    );
    print_record("reviewer停止结算明确重试", retried.diagnostic_data());
}
