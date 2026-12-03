use super::*;
use crate::commands::work_round::playback::set_work_round_control;
use sdable_core::work_round::WorkflowControl;
use std::time::Duration;

const ADAPTER: &str = "work-round-start-probe";

pub(super) fn dispatch(app: &tauri::AppHandle, root: &Path, node: &Path) {
    work_round_start::prepare_peer_mode(app, root, node, false);
    let state = app.state::<RegistryState>();
    work_round_start::select(&state, true, true);
    let fixture = Fixture::new(&state, &root.join("executor-wait"));
    let change =
        work_round_start::running_with_preparation(&state, &fixture, "executor-wait", None, true);
    state
        .change
        .authority
        .write_owned(&change.project_id, |repository| {
            repository.save_workflow_control(
                &change.project_id,
                &WorkflowControl::playing(change.id.clone(), 5),
            )
        })
        .unwrap();
    assert!(
        state
            .change
            .authority
            .read_owned(&change.project_id, |repository| {
                repository.current_work_round(&change.project_id, &change.id)
            })
            .unwrap()
            .is_none()
    );

    let maintenance = state.sessions.begin_connector_maintenance(ADAPTER).unwrap();
    tauri::async_runtime::block_on(crate::commands::work_round::reconcile_change(
        app,
        &change.project_id,
        &change.id,
    ))
    .unwrap();
    work_round_start::settle(app);
    let waited = work_round_start::control(&state, &change).expect("waiting control");
    assert!(waited.playing);
    assert_eq!(waited.reason.as_deref(), Some("executorWaiting"));
    assert_eq!(work_round_start::turns(&state, &change).len(), 0);
    assert!(
        state
            .change
            .authority
            .read_owned(&change.project_id, |repository| {
                repository.current_work_round(&change.project_id, &change.id)
            })
            .unwrap()
            .is_none()
    );
    print_record("等待执行者时未派发 Turn", json!({"control":waited}));

    tauri::async_runtime::block_on(crate::commands::work_round::reconcile_change(
        app,
        &change.project_id,
        &change.id,
    ))
    .unwrap();
    work_round_start::settle(app);
    assert_eq!(
        work_round_start::turns(&state, &change).len(),
        0,
        "a repeated observation must not dispatch while the instance is unavailable"
    );
    assert_eq!(
        work_round_start::control(&state, &change).and_then(|control| control.reason),
        Some("executorWaiting".into())
    );

    drop(maintenance);
    crate::commands::work_round::executor_wait::wake_availability(&state, ADAPTER);
    work_round_start::wait_until(app, || {
        work_round_start::turns(&state, &change).len() == 1
            && work_round_start::control(&state, &change)
                .is_some_and(|control| control.reason.is_none())
    });
    let dispatched = work_round_start::control(&state, &change).expect("dispatched control");
    assert!(dispatched.playing);
    assert_eq!(dispatched.reason, None);
    let rounds = state
        .change
        .authority
        .read_owned(&change.project_id, |repository| {
            repository.round_store(&change.project_id, &change.id)
        })
        .unwrap();
    assert_eq!(rounds.rounds.len(), 1);
    print_record(
        "可用性恢复后只派发一次",
        json!({
            "control":dispatched,"rounds":rounds,"turns":work_round_start::turns(&state,&change),
            "realHostCommands":true,"controlledAcpPeer":true,"vendorModel":false,
            "nativeWindow":false,"processRestart":false
        }),
    );

    tauri::async_runtime::block_on(set_work_round_control(
        app.clone(),
        change.project_id.as_str().into(),
        change.id.as_str().into(),
        false,
        "executor-wait:stop".into(),
    ))
    .unwrap();
    let worker = rounds
        .rounds
        .values()
        .next()
        .expect("one round")
        .worker_session_id
        .clone();
    state.sessions.cancel_turn(worker.as_str()).unwrap();
    assert!(
        state
            .sessions
            .wait_for_sessions_inactive(std::slice::from_ref(&worker), Duration::from_secs(15))
            .unwrap()
    );
}

pub(super) fn resume(app: &tauri::AppHandle, root: &Path, node: &Path) {
    work_round_start::prepare_peer_mode(app, root, node, false);
    let state = app.state::<RegistryState>();
    work_round_start::select(&state, true, true);
    let fixture = Fixture::new(&state, &root.join("executor-wait-resume"));
    let change = work_round_start::running_with_preparation(
        &state,
        &fixture,
        "executor-wait-resume",
        None,
        true,
    );
    state
        .change
        .authority
        .write_owned(&change.project_id, |repository| {
            repository.save_workflow_control(
                &change.project_id,
                &WorkflowControl::playing(change.id.clone(), 6),
            )?;
            repository.mark_execution_idle_for_test(&change.project_id, &change.id)?;
            Ok(())
        })
        .unwrap();
    assert!(
        state
            .change
            .authority
            .read_owned(&change.project_id, |repository| {
                repository.running_change_needs_resume(&change.project_id, &change.id)
            })
            .unwrap(),
        "the resume fixture uses the real idle resume route"
    );

    let maintenance = state.sessions.begin_connector_maintenance(ADAPTER).unwrap();
    let resumed = tauri::async_runtime::block_on(
        crate::commands::execution_and_acceptance::resume_change_execution_result(
            app.clone(),
            change.project_id.as_str().into(),
            change.id.as_str().into(),
            change.revision,
            sdable_core::session_context::OutputLocale::ZhCn,
            "executor-wait:resume".into(),
        ),
    )
    .expect("resume returns the startup receipt");
    assert!(matches!(
        resumed,
        crate::commands::startup_execution::StartupOutcome::Unready { .. }
    ));
    work_round_start::settle(app);
    let waited = work_round_start::control(&state, &change).expect("resume waiting control");
    assert!(waited.playing);
    assert_eq!(waited.reason.as_deref(), Some("executorWaiting"));
    assert_eq!(work_round_start::turns(&state, &change).len(), 0);
    print_record(
        "启动恢复回执返回等待且未创建 Turn",
        json!({"outcome":"unready","control":waited,"turns":0}),
    );

    drop(maintenance);
    crate::commands::work_round::executor_wait::wake_availability(&state, ADAPTER);
    work_round_start::wait_until(app, || {
        work_round_start::turns(&state, &change).len() == 1
            && work_round_start::control(&state, &change)
                .is_some_and(|control| control.reason.is_none())
    });
    let dispatched = work_round_start::control(&state, &change).expect("resume dispatched control");
    assert!(dispatched.playing);
    assert_eq!(dispatched.reason, None);
    print_record(
        "启动恢复等待后只派发一次",
        json!({"control":dispatched,"turns":work_round_start::turns(&state,&change)}),
    );
    let rounds = state
        .change
        .authority
        .read_owned(&change.project_id, |repository| {
            repository.round_store(&change.project_id, &change.id)
        })
        .unwrap();
    let worker = rounds
        .rounds
        .values()
        .next()
        .expect("resume round")
        .worker_session_id
        .clone();
    tauri::async_runtime::block_on(set_work_round_control(
        app.clone(),
        change.project_id.as_str().into(),
        change.id.as_str().into(),
        false,
        "executor-wait:resume-stop".into(),
    ))
    .unwrap();
    state.sessions.cancel_turn(worker.as_str()).unwrap();
    assert!(
        state
            .sessions
            .wait_for_sessions_inactive(std::slice::from_ref(&worker), Duration::from_secs(15))
            .unwrap()
    );
}
