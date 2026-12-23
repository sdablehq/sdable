use super::*;
use crate::commands::work_round::playback::set_work_round_control;
use sdable_core::error::ErrorInput;
use sdable_core::orchestration::{Group, OperationKind};
use sdable_core::session::AgentTurnOutcome;
use std::{sync::atomic::Ordering, time::Duration};

const ADAPTER: &str = "cursor";

fn prepare_cursor(app: &tauri::AppHandle) {
    use crate::commands::{agent_availability, agent_model_discovery, agent_preparation};
    let state = app.state::<RegistryState>();
    plan_material_exit::drive(app, async {
        agent_availability::check_agent_runtime(
            app.clone(),
            state.clone(),
            ADAPTER.to_owned(),
            Some("cursor-sdk".to_owned()),
        )
        .await
        .unwrap();
        let generation = state.agent_availability_generation.load(Ordering::Acquire);
        let report = agent_availability::wait_settled(
            &state,
            generation,
            std::time::Instant::now() + Duration::from_secs(30),
        )
        .await;
        assert!(
            report.failures.is_empty() && report.pending.is_empty(),
            "Cursor runtime verification did not settle successfully"
        );
        agent_preparation::prepare(&state, ADAPTER.to_owned())
            .await
            .unwrap();
        agent_model_discovery::refresh_agent_models(app.clone(), state.clone(), ADAPTER.to_owned())
            .await
            .unwrap();
    });

    let selection = {
        let metadata = state.agent_metadata.lock().unwrap();
        let entry = &metadata.entries[ADAPTER];
        let model = entry
            .models
            .iter()
            .find(|model| model.is_default)
            .or_else(|| entry.models.first())
            .expect("Cursor model discovery returned an empty catalog");
        agents::intents::IntentSelection {
            agent: ADAPTER.to_owned(),
            model: model.id.clone(),
            reasoning_effort: None,
            service_tier: None,
            managed_execution_permission: Some(agents::AgentPermissionMode::RequestApproval),
            runtime_fingerprint: entry.runtime_fingerprint.clone(),
        }
    };
    let mut intents = state.agent_intents.lock().unwrap();
    let mut config = intents.clone();
    config.default_selections = vec![selection];
    config.intents.entry(agents::intents::AgentIntent::Execute).or_default().prompt =
        Some("This is an isolated orchestration test. Reply exactly SDABLE_ORCHESTRATION_OK and stop. Do not call tools, run commands, or modify files.".to_owned());
    intents.commit(config).unwrap();
}

pub(super) fn run(app: &tauri::AppHandle, root: &Path) {
    crate::control_plane::task_supervisor::install(app);
    prepare_cursor(app);
    let state = app.state::<RegistryState>();
    let fixture = Fixture::new(&state, root);
    let change = work_round_start::running_with_preparation(
        &state,
        &fixture,
        "orchestration-live-cursor",
        Some(Group::Blocked),
        true,
    );
    let project = &change.project_id;
    let snapshot = || {
        state
            .change
            .authority
            .read_owned(project, |repository| {
                repository
                    .orchestration_read()
                    .orchestration_snapshot(project)
                    .map_err(ErrorInput::from)
            })
            .unwrap()
    };
    let initial = snapshot();
    let revision = initial.configuration.revision;
    assert_eq!(
        initial.current_subscription(&change.id).unwrap().group,
        Group::Blocked
    );
    let project_control = |operation: &str, rev, policy| {
        plan_material_exit::drive(
            app,
            crate::commands::orchestration::control_orchestration(
                app.clone(),
                project.as_str().into(),
                operation.into(),
                rev,
                policy,
                None,
                None,
                None,
                None,
            ),
        )
        .unwrap()
    };
    project_control(
        "play",
        revision,
        Some(sdable_core::orchestration::POLICY.into()),
    );
    project_control("pause", revision + 1, None);
    assert!(crate::commands::orchestration::instance_paused(&state, project).unwrap());

    let change_control = |playing, command: &str| {
        plan_material_exit::drive(
            app,
            set_work_round_control(
                app.clone(),
                project.as_str().into(),
                change.id.as_str().into(),
                playing,
                command.into(),
            ),
        )
        .unwrap()
    };
    change_control(true, "orchestration-live-cursor:human-play");
    let turn = plan_material_exit::drive(app, async {
        loop {
            if let Some(turn) = work_round_start::turns(&state, &change)
                .into_iter()
                .filter(|turn| turn.outcome.is_some())
                .min_by_key(|turn| turn.started_at_ms)
            {
                break turn;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    });
    assert_eq!(
        turn.outcome,
        Some(AgentTurnOutcome::Completed),
        "{:?}",
        turn.error
    );
    let sessions = state
        .sessions
        .read_scope(
            project,
            &sdable_core::session::SessionReadScope::Change(change.id.clone()),
        )
        .unwrap();
    let worker = sessions.session(&turn.session_id).unwrap();
    assert_eq!(worker.adapter, ADAPTER);
    assert!(worker.provider_binding().is_some());
    drop(sessions);
    change_control(false, "orchestration-live-cursor:stop");
    let settled = plan_material_exit::drive(app, async {
        loop {
            let observed = snapshot();
            if observed.operations.iter().any(|operation| {
                operation.kind == OperationKind::HumanStart && !operation.state.unsettled()
            }) {
                break observed;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    });
    let starts = settled
        .operations
        .iter()
        .filter(|operation| operation.kind == OperationKind::HumanStart)
        .collect::<Vec<_>>();
    assert_eq!(starts.len(), 1);
    let original_automatic = |snapshot: &sdable_core::orchestration::OrchestrationSnapshot| {
        snapshot
            .operations
            .iter()
            .filter(|op| op.kind != OperationKind::HumanStart)
            .map(|op| op.id.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(original_automatic(&initial), original_automatic(&settled));
    assert!(crate::commands::orchestration::instance_paused(&state, project).unwrap());
    print_record(
        "orchestration_live_agent",
        json!({"agent":ADAPTER,"turnId":turn.id,"turnOutcome":turn.outcome,
            "providerSessionBound":true,"humanStart":starts[0],"paused":true,"newAutomaticOperations":0}),
    );
}
