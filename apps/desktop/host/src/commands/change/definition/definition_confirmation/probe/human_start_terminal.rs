use super::*;

fn observe(
    app: &tauri::AppHandle,
    root: &Path,
    fixture: &Fixture,
    change: &ChangeRecord,
    label: &str,
    expected_stage: Stage,
) -> bool {
    let state = app.state::<RegistryState>();
    let (raw, history) = state
        .change
        .authority
        .read_owned(&change.project_id, |repo| {
            repo.with_read_snapshot(|repo| {
                Ok((
                    repo.orchestration_read()
                        .orchestration_snapshot(&change.project_id)?,
                    repo.orchestration_read()
                        .retained_terminal_subscriptions(&change.project_id)?,
                ))
            })
        })
        .unwrap();
    let view = serde_json::to_value(
        tauri::async_runtime::block_on(crate::commands::orchestration::get_orchestration(
            app.clone(),
            change.project_id.as_str().into(),
            Some(false),
        ))
        .unwrap(),
    )
    .unwrap();
    let public = view["snapshot"]["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|task| task["changeId"] == change.id.as_str());
    let summary = serde_json::to_value(
        tauri::async_runtime::block_on(crate::commands::orchestration::get_orchestration(
            app.clone(),
            change.project_id.as_str().into(),
            Some(true),
        ))
        .unwrap(),
    )
    .unwrap();
    let reason = match expected_stage {
        Stage::Done => "done",
        Stage::Cancelled => "cancelled",
        _ => unreachable!(),
    };
    let stored = history.iter().find(|task| task.change_id == change.id);
    let preserved = stored.is_some_and(|task| {
        task.group == Group::Work
            && task.waiting_reason.is_none()
            && task.settled_reason.as_deref() == Some(reason)
            && !task.current()
    }) && public.is_some_and(|task| {
        task["group"] == "work"
            && task["waitingReason"].is_null()
            && task["settledReason"] == reason
    }) && view["titles"][change.id.as_str()]["stage"] == json!(expected_stage)
        && raw.current_subscription(&change.id).is_none()
        && (
            raw.work_count(),
            raw.blocked_count(),
            raw.human_start_count(),
        ) == (0, 0, 0)
        && summary["snapshot"]["tasks"].as_array().unwrap().is_empty()
        && summary["snapshot"]["humanStartCount"] == 0
        && view["failure"].is_null();
    print_record(
        label,
        json!({"repository":raw,"retainedHistory":history,"publicGetOrchestration":view,
        "publicSummary":summary,"currentSubscription":raw.current_subscription(&change.id),
        "counts":{"work":raw.work_count(),"blocked":raw.blocked_count(),"humanStart":raw.human_start_count()},
        "expectedStage":expected_stage,"preserved":preserved}),
    );
    let prompts = prompt_log(root);
    let db = rusqlite::Connection::open(&fixture.database).unwrap();
    let automatic: i64 = db.query_row(
        "SELECT COUNT(*) FROM orchestration_operations WHERE json_extract(record_json,'$.kind') IN ('prepareAccept','accept')",
        [], |row| row.get(0),
    ).unwrap();
    let active: i64 = db
        .query_row(
            "SELECT count(*) FROM orchestration_subscriptions WHERE change_id=?1 AND active=1",
            [change.id.as_str()],
            |row| row.get(0),
        )
        .unwrap();
    print_record(
        &format!("{label}AutomaticRequests"),
        json!({"prompts":prompts,
        "automaticAcceptOperations":automatic,"activeSubscriptionRows":active,"remainingTurns":turns(&state,change)}),
    );
    assert_eq!(
        prompts.len(),
        1,
        "terminal observation cannot dispatch another Agent"
    );
    assert_eq!(
        automatic, 0,
        "terminal observation cannot request automatic acceptance"
    );
    assert_eq!(
        active, 0,
        "terminal owner must release the active queue index"
    );
    preserved
}

pub(super) fn run(
    app: &tauri::AppHandle,
    root: &Path,
    fixture: &Fixture,
    ready: &ChangeRecord,
) {
    let project = &ready.project_id;
    let change = &ready.id;
    let state = app.state::<RegistryState>();
    state
        .change
        .authority
        .read_owned(project, |repo| {
            assert!(
                repo
                    .orchestration_read()
                    .orchestration_snapshot(project)?
                    .configuration
                    .paused,
                "terminal verification requires paused managed scheduling"
            );
            Ok(())
        })
        .unwrap();
    let stage = if std::env::args().any(|arg| arg == "--terminal-done") {
        let preflight = tauri::async_runtime::block_on(
            crate::commands::acceptance_preflight::preflight_accept(
                app.state::<RegistryState>(),
                project.as_str().into(),
                change.as_str().into(),
            ),
        )
        .unwrap();
        assert!(preflight.eligible, "{preflight:?}");
        let result = tauri::async_runtime::block_on(
            crate::commands::acceptance_and_worktree::accept_change(
                app.state::<RegistryState>(),
                project.as_str().into(),
                change.as_str().into(),
                preflight.revision,
                preflight.acceptance_basis.unwrap(),
                "human-terminal:accept".into(),
                None,
            ),
        )
        .unwrap();
        print_record("terminalPublicAcceptResult", &result);
        Stage::Done
    } else {
        let result =
            tauri::async_runtime::block_on(crate::commands::change_draft::delete_change_result(
                app.clone(),
                project.as_str().into(),
                change.as_str().into(),
                ready.revision,
                false,
            ))
            .unwrap();
        print_record("terminalPublicDeleteResult", &result);
        Stage::Cancelled
    };
    let latest = state
        .change
        .authority
        .read_owned(project, |repo| Ok(repo.change(project, change)?))
        .unwrap();
    assert_eq!(
        latest.stage, stage,
        "terminal state must come from the real owner"
    );
    print_record("terminalChangeOwnerResult", &latest);
    crate::commands::orchestration::wake_change(&state, project, change);
    wait_until(app, || {
        state
            .change
            .authority
            .read_owned(project, |repo| {
                Ok(repo
                    .orchestration_read()
                    .orchestration_snapshot(project)?
                    .current_subscription(change)
                    .is_none())
            })
            .unwrap()
    });
    let mut checks = vec![observe(
        app,
        root,
        fixture,
        &latest,
        "terminalBeforeRepeatedDriver",
        stage,
    )];
    for pass in 0..2 {
        crate::commands::orchestration::wake_change(&state, project, change);
        settle(app);
        checks.push(observe(
            app,
            root,
            fixture,
            &latest,
            &format!("terminalAfterDriver{pass}"),
            stage,
        ));
    }
    fixture.reopen(&state);
    crate::commands::orchestration::wake_change(&state, project, change);
    settle(app);
    checks.push(observe(
        app,
        root,
        fixture,
        &latest,
        "terminalAfterProjectRetireActivate",
        stage,
    ));
    print_record(
        "terminalHumanStartProofBoundary",
        json!({"stage":stage,"checks":checks,
        "productionTerminalCommand":true,"realHumanPlay":true,"realDriver":true,
        "projectRetireActivate":true,"reviewAndCandidateInputs":"fixture",
        "automaticRequests":0,"vendorModel":false,"nativeWindowsCreated":0}),
    );
    assert!(
        checks.iter().all(|passed| *passed),
        "terminal HumanStart group/wait preservation failed"
    );
}
