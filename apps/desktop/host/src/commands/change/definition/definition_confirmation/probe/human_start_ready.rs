use super::round_progress::{basis, bind_peer, prepare, prompt_log};
use super::work_round_start::{running_with_preparation, settle, turns, wait_until};
use super::*;
use sdable_core::orchestration::{Group, OperationState, POLICY};
use sdable_core::work_round::WorkRoundOutcome;

#[path = "human_start_terminal.rs"]
mod terminal;

fn play(app: &tauri::AppHandle, change: &ChangeRecord, playing: bool, command: &str) {
    tauri::async_runtime::block_on(
        crate::commands::work_round::playback::set_work_round_control(
            app.clone(),
            change.project_id.as_str().into(),
            change.id.as_str().into(),
            playing,
            command.into(),
        ),
    )
    .unwrap();
}

fn read(app: &tauri::AppHandle, change: &ChangeRecord, label: &str) {
    let projection = tauri::async_runtime::block_on(
        crate::commands::orchestration::read_commands::get_orchestration(
            app.clone(),
            change.project_id.as_str().into(),
            Some(false),
        ),
    )
    .unwrap();
    let view = serde_json::to_value(projection).unwrap();
    let task = view["snapshot"]["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|task| task["changeId"] == change.id.as_str())
        .unwrap();
    assert_eq!(task["group"], "work");
    assert!(task["waitingReason"].is_null());
    assert_eq!(view["snapshot"]["humanStartCount"], 0);
    assert_eq!(view["titles"][change.id.as_str()]["stage"], "Ready");
    assert!(view["failure"].is_null());
    print_record(
        label,
        json!({"publicCommand":"get_orchestration","projection":view,
        "latestStageFromOwner":"Ready","automaticAdmission":false}),
    );
}

fn assert_no_automatic_work(state: &RegistryState, fixture: &Fixture, change: &ChangeRecord) {
    assert_eq!(
        turns(state, change).len(),
        1,
        "Ready must not create another Agent Turn"
    );
    let db = rusqlite::Connection::open(&fixture.database).unwrap();
    let count: i64 = db.query_row(
        "SELECT COUNT(*) FROM orchestration_operations WHERE json_extract(record_json,'$.kind') IN ('prepareAccept','accept')",
        [], |row| row.get(0),
    ).unwrap();
    assert_eq!(
        count, 0,
        "Paused managed scheduling cannot admit automatic acceptance"
    );
}

pub(super) fn run(app: &tauri::AppHandle, root: &Path, node: &Path) {
    prepare(app, root, node);
    let retained = tempfile::Builder::new()
        .prefix("sdable-human-start-ready-")
        .tempdir()
        .unwrap()
        .keep();
    let original = retained.join("prompts.ndjson");
    fs::write(root.join("prompts"), b"").unwrap();
    fs::hard_link(root.join("prompts"), &original).unwrap();
    print_record(
        "originalHumanStartReadyTraffic",
        json!({"path":original,"controlledAcp":true}),
    );
    let directory = root.join("human-start-ready");
    fs::create_dir(&directory).unwrap();
    let state = app.state::<RegistryState>();
    let fixture = Fixture::new(&state, &directory);
    let running = running_with_preparation(
        &state,
        &fixture,
        "human-start-ready",
        Some(Group::Blocked),
        true,
    );
    let project = &running.project_id;
    let change = &running.id;
    play(app, &running, false, "human-start-ready:initial-pause");
    let (worker, provider) = bind_peer(app, &fixture, &running, 0);
    settle(app);
    let revision = state
        .change
        .authority
        .read_owned(project, |repo| {
            Ok(repo
                .orchestration_read()
                .orchestration_snapshot(project)?
                .configuration
                .revision)
        })
        .unwrap();
    tauri::async_runtime::block_on(crate::commands::orchestration::control_orchestration(
        app.clone(),
        project.as_str().into(),
        "play".into(),
        revision,
        Some(POLICY.into()),
        None,
        None,
        None,
        None,
    ))
    .unwrap();
    settle(app);
    let original_wait = state
        .change
        .authority
        .read_owned(project, |repo| {
            assert!(!crate::commands::orchestration::instance_paused(
                state.inner(),
                project,
            )?);
            let snapshot = repo.orchestration_read().orchestration_snapshot(project)?;
            let task = snapshot.current_subscription(change).unwrap();
            assert_eq!(task.group, Group::Blocked);
            Ok(task.waiting_reason.clone())
        })
        .unwrap();
    assert!(original_wait.is_some());
    play(app, &running, true, "human-start-ready:play");
    wait_until(app, || {
        prompt_log(root)
            .iter()
            .any(|record| record["sessionId"] == provider)
    });
    let operation_id = state
        .change
        .authority
        .read_owned(project, |repo| {
            let snapshot = repo.orchestration_read().orchestration_snapshot(project)?;
            let operation = snapshot.active_human_start(change).unwrap();
            assert_eq!(snapshot.human_start_count(), 1);
            assert_eq!(
                snapshot
                    .current_subscription(change)
                    .unwrap()
                    .waiting_reason,
                original_wait
            );
            Ok(operation.id.clone())
        })
        .unwrap();
    print_record(
        "realHumanPlayBeforeReady",
        json!({"operationId":operation_id,"originalWait":original_wait,
        "prompts":prompt_log(root),"turns":turns(&state,&running),"managedPlaying":true}),
    );

    tauri::async_runtime::block_on(crate::commands::orchestration::control_orchestration(
        app.clone(),
        project.as_str().into(),
        "pause".into(),
        revision,
        None,
        None,
        None,
        None,
        None,
    ))
    .unwrap();
    let material = basis(app, &running);
    let ready = state
        .change
        .authority
        .write_owned(project, |repo| {
            repo.seed_change_domains_for_test(project, change, &[], &[], |authority, work| {
                let current = authority
                    .changes()
                    .find(|record| &record.id == change)
                    .unwrap()
                    .clone();
                let (ready, _, candidates, evidence, mut actions) =
                    crate::commands::review_ready_fixture::form_ready_with_material(
                        authority,
                        project,
                        change,
                        CommandId::from("human-start-ready:form-ready".to_owned()),
                        current.revision,
                        current.attempt_id.unwrap(),
                        material.clone(),
                        material.clone(),
                    );
                for mut execution in actions.executions_for_project(project) {
                    execution.complete();
                    actions.put(execution).unwrap();
                }
                assert!(work.actions.submissions_for_change(change).is_empty());
                assert!(work.actions.pending_commits().is_empty());
                for execution in work.actions.executions_for_project(project) {
                    actions.put(execution).unwrap();
                }
                work.actions = actions;
                work.candidates = candidates;
                work.evidence = evidence;
                Ok(ready)
            })
        })
        .unwrap();
    assert_eq!(ready.stage, Stage::Ready);
    print_record(
        "productionCoreFormReady",
        json!({"ready":ready,"transition":"authority.form_ready",
        "reviewAndCandidateInputs":"existing reviewed Candidate fixture","sqlStageUpdate":false,
        "formalReviewerRun":false,"vendorModel":false}),
    );
    state
        .change
        .authority
        .write_owned(project, |repo| {
            let round = repo.current_work_round(project, change)?.unwrap();
            repo.close_work_round(
                project,
                change,
                &round.round_id,
                WorkRoundOutcome::Ready,
                round.updated_at_ms + 1,
            )?;
            Ok(())
        })
        .unwrap();
    fs::write(root.join("gates").join(&provider), b"end_turn\n").unwrap();
    assert!(
        state
            .sessions
            .wait_for_sessions_inactive(std::slice::from_ref(&worker.id), Duration::from_secs(15))
            .unwrap(),
        "bounded WorkRound observation timed out"
    );
    crate::commands::orchestration::wake_change(&state, project, change);
    wait_until(app, || {
        state
            .change
            .authority
            .read_owned(project, |repo| {
                Ok(!repo
                    .orchestration_read()
                    .orchestration_operation(&operation_id)?
                    .unwrap()
                    .state
                    .unsettled())
            })
            .unwrap()
    });
    settle(app);
    let operation = state
        .change
        .authority
        .read_owned(project, |repo| {
            Ok(repo
                .orchestration_read()
                .orchestration_operation(&operation_id)?
                .unwrap())
        })
        .unwrap();
    assert_eq!(operation.state, OperationState::Succeeded);
    assert_eq!(operation.result.as_ref().unwrap()["reason"], "ready");
    print_record("driverSettledHumanStartFromStageReady", &operation);

    let preflight =
        tauri::async_runtime::block_on(crate::commands::acceptance_preflight::preflight_accept(
            app.state::<RegistryState>(),
            project.as_str().into(),
            change.as_str().into(),
        ))
        .unwrap();
    assert_eq!(preflight.revision, ready.revision);
    assert!(preflight.eligible, "{:?}", preflight.checks);
    state
        .change
        .authority
        .write_owned(project, |repo| {
            let snapshot = repo.orchestration_read().orchestration_snapshot(project)?;
            let task = snapshot.current_subscription(change).unwrap();
            repo.orchestration().record_orchestration_preflight(
                project,
                &task.id,
                preflight.clone(),
            )?;
            Ok(())
        })
        .unwrap();
    print_record("realReadyPreflightRecomputesWait", &preflight);
    for pass in 0..2 {
        crate::commands::orchestration::wake_change(&state, project, change);
        settle(app);
        read(app, &ready, &format!("readyAfterDriverObservation{pass}"));
        assert_no_automatic_work(&state, &fixture, &ready);
    }
    if std::env::args().any(|arg| arg == "--terminal-done" || arg == "--terminal-cancelled") {
        terminal::run(app, root, &fixture, &ready);
        return;
    }
    fixture.reopen(&state);
    crate::commands::orchestration::wake_change(&state, project, change);
    settle(app);
    read(app, &ready, "readyAfterProjectReopen");
    assert_no_automatic_work(&state, &fixture, &ready);
    print_record(
        "humanStartReadyProofBoundary",
        json!({"realHumanPlay":true,"productionCoreReadyTransition":true,
        "publicGetOrchestration":true,"realDriverReobservation":true,"projectReopen":true,
        "automaticAcceptOperations":0,"turnCount":1,"reviewAndCandidateInputs":"fixture",
        "formalReviewerRun":false,"vendorModel":false,"nativeWindowsCreated":0}),
    );
}
