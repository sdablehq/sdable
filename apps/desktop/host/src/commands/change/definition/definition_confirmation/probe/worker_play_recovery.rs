use super::work_round_start::{
    control, prepare_peer_source, prepare_registered_peer, running_with_preparation, select,
    settle, turns, wait_until,
};
use super::*;
use crate::commands::work_round::playback::set_work_round_control;
use sdable_core::{
    orchestration::Group,
    session::AgentTurnOutcome,
    work_round::{RoundStore, WorkRound, WorkflowControl},
};

#[derive(Serialize, serde::Deserialize)]
struct Checkpoint {
    change: ChangeRecord,
    worker: AgentSession,
    turn: TurnId,
    round: WorkRound,
    waiting_reason: Option<String>,
    human_operation: Option<String>,
}

pub(super) fn run() {
    let mut args = std::env::args_os().skip(2);
    if let Some(phase) = args.next() {
        let root = PathBuf::from(args.next().expect("isolated recovery root"));
        assert!(args.next().is_none());
        match phase.to_str() {
            Some("pause") => super::run_probe_at(&root, paused),
            Some("crash") => super::run_probe_at(&root, crash),
            Some("reopen") => super::run_probe_at(&root, reopen),
            Some("archived") => super::run_probe_at(&root, archived),
            _ => panic!("unknown worker recovery phase"),
        }
        return;
    }
    let pause_root = tempfile::tempdir().unwrap();
    let restart_root = tempfile::tempdir().unwrap();
    let archived_root = tempfile::tempdir().unwrap();
    for (phase, root) in [
        ("pause", pause_root.path()),
        ("crash", restart_root.path()),
        ("reopen", restart_root.path()),
        ("archived", archived_root.path()),
    ] {
        let status = Command::new(std::env::current_exe().unwrap())
            .args(["--worker-play-recovery", phase])
            .arg(root)
            .status()
            .unwrap();
        assert!(status.success(), "worker recovery {phase}: {status}");
    }
}

pub(super) fn run_first_start(app: &tauri::AppHandle, root: &Path, node: &Path) {
    prepare(app, root, node);
    let state = app.state::<RegistryState>();
    let fixture = Fixture::new(&state, &root.join("first-start"));
    let project = &fixture.project.id;
    let draft = state
        .change
        .authority
        .write_owned(project, |repo| {
            let draft = repo.create_change(
                project,
                "first-start:create".to_owned().into(),
                CreateChangeInput {
                    title: "First WorkRound startup".into(),
                    description: "A Draft with a stale restart pause".into(),
                    destination_ref: Some("main".into()),
                    ..Default::default()
                },
            )?;
            let documents = sdable_core::authority::DefinitionDocuments {
            references: Vec::new(),
            files: Vec::new(),
                contexts: Vec::new(),
                proposal: "## Why\n\nProbe startup.\n\n## What Changes\n\n- Start the worker.\n\n## Impact\n\nOnly the isolated probe.\n".into(),
                design: "## Context\n\nProbe.\n\n## Decisions\n\nUse the existing startup path.\n".into(),
                tasks: "## 1. Work\n\n- [ ] Start the worker.\n".into(),
                specs: Vec::new(),
            };
            let fingerprint = sdable_core::authority::definition_documents_fingerprint(&documents);
            let draft = repo.record_definition(
                project,
                &draft.id,
                "first-start:definition".to_owned().into(),
                draft.revision,
                "main".into(),
                "fixture-head".into(),
                fingerprint,
                documents,
                Vec::new(),
                Vec::new(),
            )?;
            repo.save_workflow_control(
                project,
                &WorkflowControl::paused(draft.id.clone(), "hostRestart", 1),
            )?;
            Ok::<_, sdable_core::error::ErrorInput>(draft)
        })
        .unwrap();
    let command = "first-start:approve";
    let (entered, observed) = std::sync::mpsc::channel();
    assert!(app.manage(
        crate::commands::work_round::admission::WorkerAdmissionBarrier {
            command: command.into(),
            entered,
            proceed: tokio::sync::Notify::new(),
        }
    ));
    let startup = tauri::async_runtime::spawn(
        crate::commands::change_execution::approve_and_run_change_result(
            app.clone(),
            project.as_str().into(),
            draft.id.as_str().into(),
            draft.revision,
            fixture.commit,
            OutputLocale::EnUs,
            command.into(),
        ),
    );
    observed.recv_timeout(Duration::from_secs(15)).unwrap();
    let (running, round) = state
        .change
        .authority
        .read_owned(project, |repo| {
            let running = repo.change(project, &draft.id)?;
            let round = repo.current_work_round(project, &draft.id)?.unwrap();
            Ok::<_, sdable_core::error::ErrorInput>((running, round))
        })
        .unwrap();
    bind_existing_peer_session(&state, &running, &round.worker_session_id, 0);
    app.state::<crate::commands::work_round::admission::WorkerAdmissionBarrier>()
        .proceed
        .notify_one();
    let started = tauri::async_runtime::block_on(startup).unwrap().unwrap();
    let crate::commands::startup_execution::StartupOutcome::Started(started) = started else {
        panic!("Approve & Run did not start the worker");
    };
    wait_until(app, || prompts(root) > 0);
    assert_eq!(prompts(root), 1);
    assert!(turns(&state, &started.change).iter().any(|turn| {
        turn.session_id == started.session_id && turn.status == AgentTurnStatus::Running
    }));
    let published =
        tauri::async_runtime::block_on(crate::commands::work_round::get_work_round_control(
            app.clone(),
            project.as_str().into(),
            draft.id.as_str().into(),
        ))
        .unwrap();
    assert!(published.playing);
    assert_eq!(published.reason, None);
    print_record("first startup playback", &published);

    playback(app, &started.change, false, "first-start:pause-for-cleanup");
    state
        .sessions
        .cancel_turn(started.session_id.as_str())
        .unwrap();
    assert!(
        state
            .sessions
            .wait_for_sessions_inactive(
                std::slice::from_ref(&started.session_id),
                Duration::from_secs(15)
            )
            .unwrap(),
        "bounded WorkRound observation timed out"
    );
}

fn prompts(root: &Path) -> usize {
    match fs::read_to_string(root.join("worker-prompts")) {
        Ok(text) => text.lines().count(),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => 0,
        Err(error) => panic!("read ACP observations: {error}"),
    }
}

fn prepare(app: &tauri::AppHandle, root: &Path, node: &Path) {
    let source = r#"import {createInterface} from 'node:readline';
import {appendFileSync} from 'node:fs';
let pending;
const reply=(id,result)=>process.stdout.write(JSON.stringify({jsonrpc:'2.0',id,result})+'\n');
createInterface({input:process.stdin}).on('line', line => {
 const r=JSON.parse(line);
 if(r.method==='session/cancel') {
   if(pending!==undefined) {reply(pending,{stopReason:'cancelled'}); pending=undefined;}
   return;
 }
 if(r.id===undefined) return;
 if(r.method==='session/prompt') {
   appendFileSync(__LOG__,JSON.stringify(r.params)+'\n'); pending=r.id; return;
 }
 let result={};
 if(r.method==='initialize') result={protocolVersion:1,
   agentInfo:{name:'Worker recovery probe',version:'fixture'},agentCapabilities:{loadSession:true}};
 if(r.method==='session/new' || r.method==='session/load') result={sessionId:r.method==='session/load'?r.params.sessionId:'held-session',
   configOptions:[{id:'model',category:'model',type:'select',currentValue:'isolated-model',options:[{value:'isolated-model',name:'Isolated model'}]}]};
 reply(r.id,result);
});
"#;
    let source = source.replace(
        "__LOG__",
        &serde_json::to_string(&root.join("worker-prompts")).unwrap(),
    );
    prepare_peer_source(app, root, node, &source);
    select(&app.state::<RegistryState>(), true, true);
}

fn playback(app: &tauri::AppHandle, change: &ChangeRecord, playing: bool, command: &str) {
    tauri::async_runtime::block_on(set_work_round_control(
        app.clone(),
        change.project_id.as_str().into(),
        change.id.as_str().into(),
        playing,
        command.into(),
    ))
    .unwrap();
}

fn rounds(state: &RegistryState, change: &ChangeRecord) -> RoundStore {
    state
        .change
        .authority
        .read_owned(&change.project_id, |repo| {
            repo.round_store(&change.project_id, &change.id)
        })
        .unwrap()
}

fn snapshot(
    state: &RegistryState,
    change: &ChangeRecord,
) -> sdable_core::orchestration::OrchestrationSnapshot {
    state
        .change
        .authority
        .read_owned(&change.project_id, |repo| {
            repo.orchestration_read()
                .orchestration_snapshot(&change.project_id)
                .map_err(sdable_core::error::ErrorInput::from)
        })
        .unwrap()
}

fn bind_peer_session(state: &tauri::State<'_, RegistryState>, change: &ChangeRecord, ordinal: u32) {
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
            format!(
                "work-round:{}:{}:{ordinal}:open-session",
                change.id.as_str(),
                change.attempt_id.as_ref().unwrap().as_str()
            ),
        ),
    )
    .unwrap()
    .session;
    bind_existing_peer_session(state, change, &session.id, ordinal);
}

pub(super) fn bind_existing_peer_session(
    state: &tauri::State<'_, RegistryState>,
    change: &ChangeRecord,
    session: &sdable_core::session::SessionId,
    ordinal: u32,
) {
    let project = state
        .registry
        .lock()
        .unwrap()
        .projects()
        .iter()
        .find(|p| p.id == change.project_id)
        .unwrap()
        .clone();
    let workspace = state
        .git
        .execute_sync(|git| {
            crate::commands::verified_change_workspace(git, &project.source_path, change)
        })
        .unwrap()
        .path;
    let mut current = state.sessions.lock_session(session).unwrap();
    let mut next = current.clone();
    next.record_provider_session(
        session,
        format!("held-session-{ordinal}"),
        workspace.to_string_lossy().into_owned(),
    )
    .unwrap();
    current.persist(next).unwrap();
}

fn start(app: &tauri::AppHandle, root: &Path, node: &Path, managed: bool) -> Checkpoint {
    prepare(app, root, node);
    let state = app.state::<RegistryState>();
    let fixture = Fixture::new(&state, root);
    let change = running_with_preparation(
        &state,
        &fixture,
        "worker-play-recovery",
        managed.then_some(Group::Blocked),
        true,
    );
    playback(app, &change, false, "initial-pause");
    bind_peer_session(&state, &change, 0);
    settle(app);
    let before = snapshot(&state, &change);
    let waiting_reason = before
        .subscriptions
        .iter()
        .find(|t| t.change_id == change.id)
        .and_then(|task| task.waiting_reason.clone());
    playback(app, &change, true, "initial-play");
    print_record(
        "等待原worker prompt",
        json!({"prompts":prompts(root),"turns":turns(&state,&change)}),
    );
    wait_until(app, || prompts(root) > 0);
    assert_eq!(prompts(root), 1);
    let saved = rounds(&state, &change);
    assert_eq!(saved.rounds.len(), 1);
    let round = saved.rounds.values().next().unwrap().clone();
    let turn = turns(&state, &change).pop().unwrap();
    assert!(!turn.status.is_terminal());
    let worker = state
        .sessions
        .read_session(&round.worker_session_id)
        .unwrap()
        .session(&round.worker_session_id)
        .unwrap();
    assert_eq!(round.worker_resume_count, 0);
    let human_operation = snapshot(&state, &change)
        .active_human_start(&change.id)
        .map(|operation| operation.id.clone());
    Checkpoint {
        change,
        worker,
        turn: turn.id,
        round,
        waiting_reason,
        human_operation,
    }
}

fn assert_original(state: &RegistryState, checkpoint: &Checkpoint, budget: u32) {
    let saved = rounds(state, &checkpoint.change);
    assert_eq!(
        saved.rounds.len(),
        1,
        "recoverable worker must not be replaced"
    );
    let round = &saved.rounds[&checkpoint.round.round_id];
    assert!(round.is_open());
    assert_eq!(round.worker_session_id, checkpoint.worker.id);
    assert_eq!(round.worker_resume_count, budget);
    assert!(round.submission_id.is_none());
    let snapshot = snapshot(state, &checkpoint.change);
    if let Some(operation) = checkpoint.human_operation.as_ref() {
        let task = snapshot
            .subscriptions
            .iter()
            .find(|t| t.change_id == checkpoint.change.id)
            .unwrap();
        assert_eq!(task.group, Group::Blocked);
        assert_eq!(task.waiting_reason, checkpoint.waiting_reason);
        assert_eq!(
            &snapshot
                .active_human_start(&checkpoint.change.id)
                .unwrap()
                .id,
            operation
        );
    } else {
        assert!(snapshot.active_human_start(&checkpoint.change.id).is_none());
    }
}

fn resume(app: &tauri::AppHandle, root: &Path, checkpoint: &Checkpoint) {
    let state = app.state::<RegistryState>();
    assert_original(&state, checkpoint, 0);
    let (entered, observed) = std::sync::mpsc::channel();
    assert!(app.manage(
        crate::commands::work_round::admission::WorkerAdmissionBarrier {
            command: crate::commands::work_round::admission::worker_resume_command(
                &checkpoint.round
            ),
            entered,
            proceed: tokio::sync::Notify::new(),
        }
    ));
    let play_app = app.clone();
    let play_change = checkpoint.change.clone();
    let first = tauri::async_runtime::spawn(async move {
        set_work_round_control(
            play_app,
            play_change.project_id.as_str().into(),
            play_change.id.as_str().into(),
            true,
            "resume-play".into(),
        )
        .await
    });
    if let Err(error) = observed.recv_timeout(Duration::from_secs(10)) {
        let result = tauri::async_runtime::block_on(async {
            tokio::time::timeout(Duration::from_secs(1), first).await
        });
        panic!("resume did not reach admission: {error:?}; Play result: {result:?}");
    }
    let pending_control = control(&state, &checkpoint.change).unwrap();
    let pending_operation = snapshot(&state, &checkpoint.change)
        .active_human_start(&checkpoint.change.id)
        .cloned();
    let release_app = app.clone();
    let release_worker = checkpoint.worker.id.clone();
    let release_turn = checkpoint.turn.clone();
    let mut released = tauri::async_runtime::spawn(async move {
        crate::commands::work_round::reconcile_release(&release_app, &release_worker, &release_turn)
            .await
    });
    tauri::async_runtime::block_on(async {
        for command in ["resume-play", "repeat-before-admission"] {
            let duplicate = tokio::time::timeout(
                Duration::from_secs(10),
                set_work_round_control(
                    app.clone(),
                    checkpoint.change.project_id.as_str().into(),
                    checkpoint.change.id.as_str().into(),
                    true,
                    command.into(),
                ),
            )
            .await
            .expect("duplicate play reads facts without waiting for original admission")
            .unwrap();
            assert_eq!(duplicate, pending_control);
            let saved = snapshot(&state, &checkpoint.change);
            let current = saved.active_human_start(&checkpoint.change.id);
            let projected = saved.projection();
            if let Some(original) = pending_operation.as_ref() {
                let current = current.unwrap();
                assert_eq!(current.id, original.id);
                assert_eq!(current.state, original.state);
                assert_eq!(current.source, original.source);
                assert_eq!(current.result, original.result);
                assert_eq!(saved.human_start_count(), 1);
                let task = projected
                    .tasks
                    .iter()
                    .find(|task| task.change_id == checkpoint.change.id)
                    .unwrap();
                assert_eq!(task.human_start.as_ref().unwrap().id, original.id);
                assert_eq!(task.group, Group::Blocked);
                assert_eq!(task.waiting_reason, checkpoint.waiting_reason);
                assert!(projected.requests.iter().any(|op| op.id == original.id));
                if command == "repeat-before-admission" {
                    assert!(
                        current.basis["playCommands"]
                            .as_array()
                            .unwrap()
                            .iter()
                            .any(|receipt| receipt["commandId"].as_str() == Some(command))
                    );
                }
            } else {
                assert!(current.is_none());
                assert_eq!(saved.human_start_count(), 0);
            }
            assert_original(&state, checkpoint, 0);
            assert_eq!(turns(&state, &checkpoint.change).len(), 1);
            assert_eq!(prompts(root), 1);
            print_record(
                "重复Human play回读当前控制与原名额，尚未准入新Turn",
                json!({"command":command,"control":duplicate,"orchestration":projected,
                    "turns":turns(&state,&checkpoint.change),"prompts":prompts(root)}),
            );
        }
        assert!(
            tokio::time::timeout(Duration::from_millis(200), &mut released)
                .await
                .is_err(),
            "a repeated release must wait for the same pending admission"
        );
    });
    assert_original(&state, checkpoint, 0);
    assert_eq!(turns(&state, &checkpoint.change).len(), 1);
    assert_eq!(prompts(root), 1);
    assert!(control(&state, &checkpoint.change).unwrap().playing);
    print_record(
        "首次resume准入前重复唤醒",
        json!({
            "rounds":rounds(&state,&checkpoint.change),"control":control(&state,&checkpoint.change),
            "prompts":prompts(root),"resumeBudget":0,"duplicatePlaysReadBackAndReleaseWaiting":true,
            "humanOperation":checkpoint.human_operation,
            "barrier":"test-feature-only before run_implement_change_goal admission"
        }),
    );
    app.state::<crate::commands::work_round::admission::WorkerAdmissionBarrier>()
        .proceed
        .notify_one();
    tauri::async_runtime::block_on(async {
        assert!(first.await.unwrap().unwrap().playing);
        released.await.unwrap().unwrap();
    });
    print_record(
        "等待原Session续作prompt",
        json!({"prompts":prompts(root),"turns":turns(&state,&checkpoint.change)}),
    );
    wait_until(app, || prompts(root) >= 2);
    assert_eq!(prompts(root), 2);
    assert_original(&state, checkpoint, 1);
    let actual = turns(&state, &checkpoint.change);
    assert_eq!(actual.len(), 2);
    assert!(
        actual
            .iter()
            .any(|t| t.id == checkpoint.turn && t.status.is_terminal())
    );
    assert_eq!(actual.iter().filter(|t| !t.status.is_terminal()).count(), 1);
    for _ in 0..2 {
        playback(app, &checkpoint.change, true, "repeat-play");
        crate::commands::observe_work_round_release(
            app.clone(),
            checkpoint.worker.id.clone(),
            checkpoint.turn.clone(),
        );
    }
    assert_eq!(prompts(root), 2);
    assert_original(&state, checkpoint, 1);
    print_record(
        "显式play恢复原worker",
        json!({
            "round":rounds(&state,&checkpoint.change),"turns":actual,
        "prompts":prompts(root),"sameSession":true,"humanOperation":checkpoint.human_operation,
        "originalWaitingReason":checkpoint.waiting_reason,
            "realHostPlayback":true,"controlledAcpPeer":true,"vendorModel":false,
        "fixtureProviderBinding":true,
        }),
    );
}

fn interrupt_paused(app: &tauri::AppHandle, change: &ChangeRecord, worker: &AgentSession) {
    playback(app, change, false, "soft-pause");
    app.state::<RegistryState>()
        .sessions
        .cancel_turn(worker.id.as_str())
        .unwrap();
    print_record(
        "等待已暂停worker中断结算",
        json!({"session":worker.id,"turns":turns(&app.state::<RegistryState>(),change)}),
    );
    assert!(
        app.state::<RegistryState>()
            .sessions
            .wait_for_sessions_inactive(std::slice::from_ref(&worker.id), Duration::from_secs(15))
            .unwrap(),
        "bounded WorkRound observation timed out"
    );
    settle(app);
    assert!(
        !control(&app.state::<RegistryState>(), change)
            .unwrap()
            .playing
    );
}

fn paused(app: &tauri::AppHandle, root: &Path, node: &Path) {
    let checkpoint = start(app, root, node, false);
    interrupt_paused(app, &checkpoint.change, &checkpoint.worker);
    let state = app.state::<RegistryState>();
    assert_eq!(
        turns(&state, &checkpoint.change)[0].outcome,
        Some(AgentTurnOutcome::Interrupted)
    );
    assert_eq!(prompts(root), 1);
    resume(app, root, &checkpoint);
    interrupt_paused(app, &checkpoint.change, &checkpoint.worker);
    assert_original(&state, &checkpoint, 1);
    bind_peer_session(&state, &checkpoint.change, 1);
    playback(app, &checkpoint.change, true, "budget-exhausted-play");
    wait_until(app, || prompts(root) == 3);
    let saved = rounds(&state, &checkpoint.change);
    assert_eq!(saved.rounds.len(), 2);
    assert!(!saved.rounds[&checkpoint.round.round_id].is_open());
    let next = saved
        .active_round(
            &checkpoint.change.id,
            checkpoint.change.attempt_id.as_ref().unwrap(),
        )
        .unwrap();
    assert_ne!(next.worker_session_id, checkpoint.worker.id);
    assert_eq!(next.worker_resume_count, 0);
    print_record(
        "原Session续作耗尽后换轮",
        json!({"rounds":saved,"prompts":prompts(root),"realHostPlayback":true,"vendorModel":false}),
    );
    let worker = state
        .sessions
        .read_session(&next.worker_session_id)
        .unwrap()
        .session(&next.worker_session_id)
        .unwrap();
    interrupt_paused(app, &checkpoint.change, &worker);
    playback(app, &checkpoint.change, true, "real-repeated-failure");
    assert_eq!(prompts(root), 3);
    let stopped = control(&state, &checkpoint.change).unwrap();
    assert!(!stopped.playing);
    assert_eq!(stopped.reason.as_deref(), Some("noProgress"));
    assert_eq!(rounds(&state, &checkpoint.change).rounds.len(), 2);
    print_record(
        "真实再次失败才停止",
        json!({"control":stopped,"prompts":prompts(root),"rounds":rounds(&state,&checkpoint.change)}),
    );
}

fn crash(app: &tauri::AppHandle, root: &Path, node: &Path) {
    let checkpoint = start(app, root, node, true);
    fs::write(
        root.join("worker-recovery.json"),
        serde_json::to_vec(&checkpoint).unwrap(),
    )
    .unwrap();
    print_record(
        "在途worker退出Host",
        json!({"checkpoint":checkpoint,"prompts":prompts(root),"gracefulShutdown":false}),
    );
    std::process::exit(0);
}

fn reopen(app: &tauri::AppHandle, root: &Path, _node: &Path) {
    crate::control_plane::task_supervisor::install(app);
    let state = app.state::<RegistryState>();
    let checkpoint: Checkpoint =
        serde_json::from_slice(&fs::read(root.join("worker-recovery.json")).unwrap()).unwrap();
    let project = state.registry.lock().unwrap().projects()[0].clone();
    let lifecycle = crate::control_plane::project_handle::ProjectLifecycle::preparing();
    lifecycle.set("Activating");
    let opened = crate::project_data::open(&project).unwrap();
    crate::project_data::activate_after_preparation(&state, &project, &lifecycle, opened).unwrap();
    lifecycle.set("Active");
    assert!(!control(&state, &checkpoint.change).unwrap().playing);
    let original = state
        .sessions
        .read_session(&checkpoint.worker.id)
        .unwrap()
        .turn(&checkpoint.turn)
        .unwrap();
    assert_eq!(original.outcome, Some(AgentTurnOutcome::Unknown));
    crate::commands::observe_work_round_release(
        app.clone(),
        checkpoint.worker.id.clone(),
        checkpoint.turn.clone(),
    );
    settle(app);
    assert_eq!(prompts(root), 1, "restart cannot dispatch automatically");
    print_record(
        "重启暂停且原Turn核对为Unknown",
        json!({"control":control(&state,&checkpoint.change),"original":original,"prompts":prompts(root)}),
    );
    prepare_registered_peer(app);
    select(&state, true, true);
    assert_eq!(prompts(root), 1, "preparation cannot resume the worker");
    resume(app, root, &checkpoint);
    interrupt_paused(app, &checkpoint.change, &checkpoint.worker);
}

fn archived(app: &tauri::AppHandle, root: &Path, node: &Path) {
    let checkpoint = start(app, root, node, false);
    let missing =
        tauri::async_runtime::block_on(crate::commands::work_round::get_work_round_projection(
            app.clone(),
            checkpoint.change.project_id.as_str().into(),
            "change:missing-probe".into(),
            None,
        ))
        .expect_err("missing Change returns its actual read error");
    let crate::response::CommandError::Failure(ref read_failure) = missing else {
        panic!("missing Change must retain its real diagnostic");
    };
    assert_eq!(read_failure.code.get(), 40003);
    assert!(
        read_failure
            .technical_detail
            .contains("change:missing-probe")
    );
    print_record("WorkRound读取失败保留原生产者", &missing);
    let unavailable =
        tauri::async_runtime::block_on(crate::commands::work_round::get_work_round_projection(
            app.clone(),
            "project:missing-probe".into(),
            checkpoint.change.id.as_str().into(),
            None,
        ))
        .expect_err("unregistered Project returns the command-owned text failure");
    let crate::response::CommandError::Failure(ref command_failure) = unavailable else {
        panic!("unavailable Project must retain its real diagnostic");
    };
    assert_eq!(command_failure.code.get(), 40701);
    assert_eq!(
        command_failure.technical_detail,
        "project is not registered"
    );
    print_record("WorkRound读取失败返回命令诊断", &unavailable);
    interrupt_paused(app, &checkpoint.change, &checkpoint.worker);
    let state = app.state::<RegistryState>();
    let old = state
        .sessions
        .read_session(&checkpoint.worker.id)
        .unwrap()
        .session(&checkpoint.worker.id)
        .unwrap();
    let archived = crate::commands::session_context::archive_agent_session(
        state.clone(),
        old.id.as_str().into(),
        "archive-interrupted-worker".into(),
        old.revision,
    )
    .unwrap();
    assert_eq!(
        archived.status,
        sdable_core::session::SessionStatus::Archived
    );
    bind_peer_session(&state, &checkpoint.change, 1);
    playback(app, &checkpoint.change, true, "archived-worker-play");
    wait_until(app, || prompts(root) == 2);
    let saved = rounds(&state, &checkpoint.change);
    assert_eq!(saved.rounds.len(), 2);
    let old_round = &saved.rounds[&checkpoint.round.round_id];
    assert!(!old_round.is_open());
    assert_eq!(old_round.worker_resume_count, 0);
    let next = saved
        .active_round(
            &checkpoint.change.id,
            checkpoint.change.attempt_id.as_ref().unwrap(),
        )
        .unwrap();
    assert_ne!(next.worker_session_id, old.id);
    assert_eq!(next.attempt_id, checkpoint.round.attempt_id);
    let store = state
        .sessions
        .read_session(&next.worker_session_id)
        .unwrap();
    let worker = store.session(&next.worker_session_id).unwrap();
    assert_eq!(worker.adapter, "work-round-start-probe");
    assert_eq!(store.turns_for_session(&worker.id).len(), 1);
    let original = state
        .sessions
        .read_session(&old.id)
        .unwrap()
        .turn(&checkpoint.turn)
        .unwrap();
    assert_eq!(original.outcome, Some(AgentTurnOutcome::Interrupted));
    assert_eq!(prompts(root), 2);
    print_record(
        "归档原worker后新轮次",
        json!({
            "archived":archived,"originalTurn":original,"rounds":saved,"newWorker":worker,
            "turns":turns(&state,&checkpoint.change),"prompts":prompts(root),
            "sameAttemptAndWorkspace":true,"currentSelection":"work-round-start-probe/isolated-model",
            "fixtureProviderBindings":["held-session-0","held-session-1"],
            "controlledAcpPeer":true,"vendorModel":false,"nativeWindow":false
        }),
    );
    interrupt_paused(app, &checkpoint.change, &worker);
}
