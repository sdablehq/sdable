use super::*;
use crate::commands::work_round::playback::set_work_round_control;
use sdable_core::{
    orchestration::{Delegation, Group, OperationState, POLICY},
    work_round::WorkflowControl,
};
use std::time::Instant;

const ADAPTER: &str = "work-round-start-probe";

pub(super) fn prepare_peer(
    app: &tauri::AppHandle,
    root: &Path,
    node: &Path,
) -> Arc<Mutex<Vec<sdable_core::error::ScopedError>>> {
    prepare_peer_mode(app, root, node, false)
}

pub(super) fn prepare_peer_mode(
    app: &tauri::AppHandle,
    root: &Path,
    node: &Path,
    completed: bool,
) -> Arc<Mutex<Vec<sdable_core::error::ScopedError>>> {
    let source = r#"import {createInterface} from 'node:readline';
createInterface({input:process.stdin}).on('line', line => {
 const r=JSON.parse(line); if(r.id===undefined) return;
 if(r.method==='session/prompt') { __PROMPT__ }
 let result={};
 if(r.method==='initialize') result={protocolVersion:1,
  agentInfo:{name:'WorkRound probe',version:'fixture'},agentCapabilities:{}};
 if(r.method==='session/new') result={sessionId:'held-session',
  configOptions:[{id:'model',category:'model',type:'select',currentValue:'isolated-model',options:[{value:'isolated-model',name:'Isolated model'}]}]};
 process.stdout.write(JSON.stringify({jsonrpc:'2.0',id:r.id,result})+'\n');
});
"#;
    let source = source.replace("__PROMPT__", if completed {
        "process.stdout.write(JSON.stringify({jsonrpc:'2.0',id:r.id,result:{stopReason:'end_turn'}})+'\\n'); return;"
    } else {
        "return; /* Hold the admitted Turn for readback. */"
    });
    prepare_peer_source(app, root, node, &source)
}

pub(super) fn prepare_peer_source(
    app: &tauri::AppHandle,
    root: &Path,
    node: &Path,
    source: &str,
) -> Arc<Mutex<Vec<sdable_core::error::ScopedError>>> {
    let script = root.join("work-round-peer.mjs");
    fs::write(&script, source).unwrap();
    let state = app.state::<RegistryState>();
    let mut current = state.agent_configuration.lock().unwrap();
    let mut next = current.clone();
    next.custom_agents.push(agents::CustomAgentDefinition {
        id: ADAPTER.into(),
        name: "WorkRound probe".into(),
        program: node.into(),
        args: vec![script.to_string_lossy().into_owned()],
        env: Default::default(),
    });
    current.commit(next).unwrap();
    drop(current);
    prepare_adapter(app, ADAPTER)
}

pub(super) fn prepare_adapter(
    app: &tauri::AppHandle,
    adapter: &str,
) -> Arc<Mutex<Vec<sdable_core::error::ScopedError>>> {
    let failures = Arc::new(Mutex::new(Vec::new()));
    let reported = Arc::clone(&failures);
    let owner = Arc::new(crate::control_plane::task_supervisor::TaskSupervisor::new(
        tauri::async_runtime::handle().inner().clone(),
        || {},
        move |error| {
            eprintln!("{error:?}");
            reported.lock().unwrap().push(error);
        },
    ));
    assert!(app.manage(owner));
    prepare_registered_adapter(app, adapter);
    failures
}

pub(super) fn prepare_registered_peer(app: &tauri::AppHandle) {
    prepare_registered_adapter(app, ADAPTER);
}

fn prepare_registered_adapter(app: &tauri::AppHandle, adapter: &str) {
    let state = app.state::<RegistryState>();
    tauri::async_runtime::block_on(crate::commands::agent_preparation::prepare(
        &state,
        adapter.into(),
    ))
    .unwrap();
    settle(app);
    tauri::async_runtime::block_on(
        crate::commands::agent_model_discovery::refresh_agent_models(
            app.clone(),
            state.clone(),
            adapter.into(),
        ),
    )
    .unwrap();
}

pub(super) fn select(state: &RegistryState, available: bool, permission: bool) {
    select_model(state, ADAPTER, "isolated-model", available, permission);
}

pub(super) fn select_model(
    state: &RegistryState,
    adapter: &str,
    model: &str,
    available: bool,
    permission: bool,
) {
    let agent = if available {
        adapter
    } else {
        "unavailable-agent"
    };
    let mut fingerprint = state.agent_metadata.lock().unwrap().entries[adapter]
        .runtime_fingerprint
        .clone();
    fingerprint.agent = agent.into();
    let mut current = state.agent_intents.lock().unwrap();
    let mut next = current.clone();
    next.default_selections = vec![agents::intents::IntentSelection {
        agent: agent.into(),
        model: model.into(),
        reasoning_effort: None,
        service_tier: None,
        managed_execution_permission: Some(if permission {
            agents::AgentPermissionMode::RequestApproval
        } else {
            agents::AgentPermissionMode::FullAccess
        }),
        runtime_fingerprint: fingerprint,
    }];
    current.commit(next).unwrap();
}

pub(super) fn settle(app: &tauri::AppHandle) {
    let owner = crate::control_plane::task_supervisor::supervisor(app).unwrap();
    assert!(
        tauri::async_runtime::block_on(
            owner.wait_settled(Instant::now() + Duration::from_secs(15), false,)
        )
        .unwrap()
    );
}

fn running(
    state: &RegistryState,
    fixture: &Fixture,
    tag: &str,
    group: Option<Group>,
) -> ChangeRecord {
    running_with_preparation(state, fixture, tag, group, true)
}

pub(super) fn running_with_preparation(
    state: &RegistryState,
    fixture: &Fixture,
    tag: &str,
    group: Option<Group>,
    prepared: bool,
) -> ChangeRecord {
    let project = &fixture.project.id;
    let draft = state
        .change
        .authority
        .write_owned(project, |repo| {
            let draft = repo
                .create_change(
                    project,
                    format!("{tag}:create").into(),
                    CreateChangeInput {
                        title: tag.into(),
                        description: "隔离的 WorkRound 启动验证".into(),
                        destination_ref: Some("main".into()),
                        ..Default::default()
                    },
                )
                .map_err(sdable_core::error::ErrorInput::from)?;
            let documents = sdable_core::authority::DefinitionDocuments {
                references: Vec::new(),
                files: Vec::new(),
                contexts: Vec::new(),
                proposal: "## Why\n\nProbe".into(),
                design: "## Context\n\nProbe".into(),
                tasks: "## Tasks\n\n- [ ] Probe".into(),
                specs: Vec::new(),
            };
            let fingerprint = sdable_core::authority::definition_documents_fingerprint(&documents);
            repo.record_definition(
                project,
                &draft.id,
                format!("{tag}:definition").into(),
                draft.revision,
                "main".into(),
                fixture.commit.clone(),
                fingerprint,
                documents,
                Vec::new(),
                Vec::new(),
            )
            .map_err(sdable_core::error::ErrorInput::from)
        })
        .unwrap();
    let workspace = state
        .git
        .execute_sync(|git| {
            git.ensure_workspace_at_commit(
                &fixture.project.source_path,
                draft.workspace.id.as_ref().unwrap().as_str(),
                &fixture.commit,
                None,
            )
            .map_err(sdable_core::error::ErrorInput::source)
        })
        .unwrap();
    let catalog = sdable_core::openspec::OpenSpecCatalog::read_baseline(&workspace.path).unwrap();
    let basis = sdable_core::principle::basis_fingerprint(&catalog.physical_fingerprint(), &[]);
    let running = state
        .change
        .authority
        .write_owned(project, |repo| {
            if let Some(group) = group {
                repo.set_change_prepared(project, &draft.id, 0, true, tag)?;
                let s = repo.orchestration_read().orchestration_snapshot(project)?;
                repo.orchestration().play_orchestration(
                    project,
                    s.configuration.revision,
                    Delegation {
                        id: format!("{tag}:delegation"),
                        policy: POLICY.into(),
                        granted_at_ms: 1,
                    },
                )?;
                let operation = format!("{tag}:start");
                let admitted = repo
                    .orchestration()
                    .admit_next_prepared(project, &operation, |_| Ok(json!({})))?
                    .unwrap();
                let task = admitted.operation().subscription_id.clone();
                repo.orchestration().settle_orchestration_operation(
                    project,
                    &operation,
                    OperationState::Succeeded,
                    None,
                )?;
                if group == Group::Blocked {
                    repo.orchestration().update_orchestration_subscription(
                        project,
                        &task,
                        Some("humanDecision".into()),
                        None,
                        false,
                    )?;
                }
            }
            repo.begin_running_with_basis(
                project,
                &draft.id,
                format!("{tag}:run").into(),
                draft.revision,
                format!("attempt:{tag}").into(),
                draft.workspace.id.clone().unwrap(),
                "main".into(),
                fixture.commit.clone(),
                basis,
                vec![],
            )
            .map_err(sdable_core::error::ErrorInput::from)
        })
        .unwrap();
    if prepared {
        tauri::async_runtime::block_on(
            crate::commands::workspace_preparation::prepare_attempt_workspace(
                state,
                project,
                running.attempt_id.as_ref().unwrap(),
            ),
        )
        .unwrap();
    }
    running
}

pub(super) fn control(state: &RegistryState, change: &ChangeRecord) -> Option<WorkflowControl> {
    state
        .change
        .authority
        .read_owned(&change.project_id, |repo| {
            repo.read_workflow_control(&change.project_id, &change.id)
        })
        .unwrap()
}

fn round_count(state: &RegistryState, change: &ChangeRecord) -> usize {
    state
        .change
        .authority
        .read_owned(&change.project_id, |repo| {
            Ok(repo
                .round_store(&change.project_id, &change.id)?
                .rounds
                .len())
        })
        .unwrap()
}

fn failures(app: &tauri::AppHandle, root: &Path) {
    let state = app.state::<RegistryState>();
    for (available, permission, prefix) in
        [(false, false, "no-agent"), (true, false, "no-permission")]
    {
        select(&state, available, permission);
        for (label, group) in [
            ("unmanaged", None),
            ("work", Some(Group::Work)),
            ("blocked", Some(Group::Blocked)),
        ] {
            let tag = format!("{prefix}-{label}");
            let directory = root.join(&tag);
            fs::create_dir(&directory).unwrap();
            let fixture = Fixture::new(&state, &directory);
            let change = running(&state, &fixture, &tag, group);
            let result = tauri::async_runtime::block_on(set_work_round_control(
                app.clone(),
                fixture.project.id.as_str().into(),
                change.id.as_str().into(),
                true,
                format!("{tag}:play"),
            ));
            assert!(result.is_err(), "{tag}: expected preparation failure");
            let saved = control(&state, &change).unwrap();
            assert!(!saved.playing, "{tag}: failed play must persist a stop");
            assert_eq!(saved.reason.as_deref(), Some("workerUnavailable"));
            assert_eq!(round_count(&state, &change), 0);
            settle(app);
            let snapshot = state
                .change
                .authority
                .read_owned(&fixture.project.id, |repo| {
                    repo.orchestration_read()
                        .orchestration_snapshot(&fixture.project.id)
                        .map_err(sdable_core::error::ErrorInput::from)
                })
                .unwrap();
            let task = snapshot
                .subscriptions
                .iter()
                .find(|task| task.change_id == change.id);
            if group == Some(Group::Blocked) {
                assert_eq!(task.unwrap().group, Group::Blocked);
                assert_eq!(
                    task.unwrap().waiting_reason.as_deref(),
                    Some("humanDecision")
                );
                assert!(snapshot.active_human_start(&change.id).is_none());
            } else {
                assert!(!snapshot.operations.iter().any(|op| op.kind
                    == sdable_core::orchestration::OperationKind::HumanStart
                    && op.basis["changeId"] == change.id.as_str()));
            }
            print_record(
                "启动准备失败回读",
                json!({"case":tag,"error":format!("{result:?}"),"control":saved,"rounds":0,"group":task.map(|task|task.group),"realHostCommand":true,"realAgent":false}),
            );
        }
    }
}

pub(super) fn wait_until(app: &tauri::AppHandle, mut condition: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(15);
    let owner = crate::control_plane::task_supervisor::supervisor(app).unwrap();
    while !condition() {
        assert!(
            Instant::now() < deadline,
            "bounded WorkRound observation timed out"
        );
        owner.poll();
        std::thread::sleep(Duration::from_millis(10));
    }
}

pub(super) fn turns(
    state: &RegistryState,
    change: &ChangeRecord,
) -> Vec<sdable_core::session::AgentTurn> {
    let store = state
        .sessions
        .read_scope(
            &change.project_id,
            &sdable_core::session::SessionReadScope::Change(change.id.clone()),
        )
        .unwrap();
    store
        .sessions_for_project(&change.project_id)
        .iter()
        .flat_map(|session| store.turns_for_session(&session.id))
        .collect()
}

fn observation(app: &tauri::AppHandle, root: &Path) {
    let state = app.state::<RegistryState>();
    select(&state, true, true);
    let directory = root.join("observation");
    fs::create_dir(&directory).unwrap();
    let fixture = Fixture::new(&state, &directory);
    let project = &fixture.project.id;
    let first = running(&state, &fixture, "idle-unmanaged", None);
    let second = running(&state, &fixture, "idle-handed-over", Some(Group::Work));
    state
        .change
        .authority
        .write_owned(project, |repo| {
            repo.orchestration()
                .handover_orchestration(project, &second.id)?;
            Ok(())
        })
        .unwrap();
    let mut gated = vec![];
    for reason in ["humanPaused", "hostRestart", "noProgress"] {
        let change = running(&state, &fixture, reason, None);
        state
            .change
            .authority
            .write_owned(project, |repo| {
                repo.save_workflow_control(
                    project,
                    &WorkflowControl::paused(change.id.clone(), reason, 1),
                )
            })
            .unwrap();
        gated.push(change);
    }
    let stopped = running(&state, &fixture, "change-stop", None);
    state
        .change
        .authority
        .write_owned(project, |repo| {
            repo.stop_change(
                project,
                &stopped.id,
                "change-stop:stop".to_owned().into(),
                stopped.revision,
            )
            .map_err(sdable_core::error::ErrorInput::from)
        })
        .unwrap();
    gated.push(stopped);
    emit_change_projection_invalidation(&state, project);
    assert!(
        tauri::async_runtime::block_on(set_work_round_control(
            app.clone(),
            project.as_str().into(),
            first.id.as_str().into(),
            true,
            "idle-observation:concurrent-play".into(),
        ))
        .unwrap()
        .playing
    );
    wait_until(app, || {
        turns(&state, &first).len() == 1 && turns(&state, &second).len() == 1
    });
    for _ in 0..5 {
        emit_change_projection_invalidation(&state, project);
    }
    wait_until(app, || {
        crate::commands::work_round::observation::is_idle(&state, project)
    });
    for change in [&first, &second] {
        assert_eq!(round_count(&state, change), 1);
        assert_eq!(turns(&state, change).len(), 1);
    }
    for change in &gated {
        assert_eq!(round_count(&state, change), 0);
        assert!(turns(&state, change).is_empty());
    }
    print_record(
        "事实通知自动启动及门槛",
        json!({
            "first":first.id,"second":second.id,"roundsPerEligibleChange":1,
            "turnsPerEligibleChange":1,"notifications":6,"secondExplicitPlay":false,
            "firstConcurrentPlay":true,
            "managedPaused":true,"handedOver":true,"gatedChanges":gated.iter().map(|c|&c.id).collect::<Vec<_>>(),
            "gatedRounds":0,"gatedTurns":0,"controlledAcpPeer":true,"realAgent":false,
        }),
    );
    select(&state, false, false);
    let recovered = running(&state, &fixture, "recover-failed-play", None);
    assert!(
        tauri::async_runtime::block_on(set_work_round_control(
            app.clone(),
            project.as_str().into(),
            recovered.id.as_str().into(),
            true,
            "recover:failed".into()
        ))
        .is_err()
    );
    assert_eq!(
        control(&state, &recovered).unwrap().reason.as_deref(),
        Some("workerUnavailable")
    );
    wait_until(app, || {
        crate::commands::work_round::observation::is_idle(&state, project)
    });
    assert_eq!(round_count(&state, &recovered), 0);
    select(&state, true, true);
    let resumed = tauri::async_runtime::block_on(set_work_round_control(
        app.clone(),
        project.as_str().into(),
        recovered.id.as_str().into(),
        true,
        "recover:explicit-play".into(),
    ))
    .unwrap();
    assert!(resumed.playing);
    wait_until(app, || turns(&state, &recovered).len() == 1);
    assert_eq!(round_count(&state, &recovered), 1);
    print_record(
        "修正条件后明确恢复",
        json!({"control":resumed,"rounds":1,"turns":turns(&state,&recovered),"realAgent":false}),
    );
    for change in [&first, &second, &recovered] {
        tauri::async_runtime::block_on(set_work_round_control(
            app.clone(),
            project.as_str().into(),
            change.id.as_str().into(),
            false,
            format!("{}:cleanup-pause", change.id.as_str()),
        ))
        .unwrap();
    }
    state.sessions.signal_project_turns(project).unwrap();
    settle(app);
}

pub(super) fn run(app: &tauri::AppHandle, root: &Path, node: &Path) {
    prepare_peer(app, root, node);
    failures(app, root);
    observation(app, root);
    print_record(
        "启动验证边界",
        json!({"realHostCommands":true,"controlledAcpPeer":true,"nativeWindow":false}),
    );
}
