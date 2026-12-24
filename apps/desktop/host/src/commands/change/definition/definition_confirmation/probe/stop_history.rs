use super::round_progress::bind_peer;
use super::work_round_start::{running_with_preparation, settle, wait_until};
use super::*;
use sdable_core::session::{QueuedMessageInput, TurnId};

#[path = "stop_history_service.rs"]
mod service;

#[path = "stop_history_independent.rs"]
mod independent;

fn traffic(root: &Path) -> Vec<Value> {
    fs::read_to_string(root.join("traffic"))
        .unwrap_or_default()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

const MODEL: &str = if cfg!(unix) {
    "fixture/model"
} else {
    "isolated-model"
};

fn prepare(app: &tauri::AppHandle, root: &Path, node: &Path) {
    fs::create_dir(root.join("gates")).unwrap();
    fs::write(root.join("traffic"), b"").unwrap();
    let retained = tempfile::Builder::new()
        .prefix("sdable-stop-history-")
        .tempdir()
        .unwrap()
        .keep();
    let original = retained.join("traffic.ndjson");
    fs::hard_link(root.join("traffic"), &original).unwrap();
    print_record(
        "original_controlled_acp_traffic",
        json!({"path":original,"format":"original append-only NDJSON bytes; preserved after fixture deletion"}),
    );
    let source = r#"import {createInterface} from 'node:readline';
import {appendFileSync,existsSync,watch} from 'node:fs';
import {join} from 'node:path';
if(process.argv[2]==='--version') {process.stdout.write('1.0.0\n');process.exit(0);}
if(process.argv[2]==='models') {process.stdout.write('fixture/model\n{"id":"model","providerID":"fixture","name":"Isolated model"}\n');process.exit(0);}
const model=__MODEL__;
const configOptions=[{id:'model',category:'model',type:'select',currentValue:model,options:[{value:model,name:'Isolated model'}]}];
let pending;
const log=(v)=>appendFileSync(__LOG__,JSON.stringify({...v,pid:process.pid})+'\n');
const reply=(id,result)=>process.stdout.write(JSON.stringify({jsonrpc:'2.0',id,result})+'\n');
log({kind:'spawn'});
process.on('exit',()=>log({kind:'exit'}));
createInterface({input:process.stdin}).on('line',line=>{
 const r=JSON.parse(line);
 if(r.method==='session/cancel') {
  log({kind:'cancel',sessionId:r.params.sessionId});
  if(pending) {pending.watcher.close();reply(pending.id,{stopReason:'cancelled'});pending=undefined;}
  return;
 }
 if(r.id===undefined) return;
 if(r.method==='session/prompt') {
  log({kind:'prompt',sessionId:r.params.sessionId,prompt:r.params.prompt});
  const released=()=>{
   if(pending?.id===r.id && existsSync(join(__GATES__,r.params.sessionId))) {
    pending.watcher.close();pending=undefined;reply(r.id,{stopReason:'end_turn'});
   }
  };
  pending={id:r.id,watcher:watch(__GATES__,released)};
  released();
  return;
 }
 let result={};
 if(r.method==='initialize') result={protocolVersion:1,agentInfo:{name:'OpenCode',version:'1.0.0'},agentCapabilities:{loadSession:true}};
 if(r.method==='session/new'||r.method==='session/load') result={sessionId:r.method==='session/load'?r.params.sessionId:'discovery',configOptions};
 if(r.method==='session/set_config_option' && r.params.configId==='model' && r.params.value===model) result={configOptions};
 reply(r.id,result);
});
"#;
    let source = source
        .replace("__MODEL__", &serde_json::to_string(MODEL).unwrap())
        .replace(
            "__LOG__",
            &serde_json::to_string(&root.join("traffic")).unwrap(),
        )
        .replace(
            "__GATES__",
            &serde_json::to_string(&root.join("gates")).unwrap(),
        );
    #[cfg(unix)]
    round_progress::prepare_peer(app, root, node, &source);
    #[cfg(not(unix))]
    {
        work_round_start::prepare_peer_source(app, root, node, &source);
        work_round_start::select(&app.state::<RegistryState>(), true, true);
    }
    round_progress::rotate_workers(&app.state::<RegistryState>());
}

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

fn pid(root: &Path, provider: &str) -> u32 {
    traffic(root)
        .iter()
        .rev()
        .find(|v| v["kind"] == "prompt" && v["sessionId"] == provider)
        .unwrap()["pid"]
        .as_u64()
        .unwrap()
        .try_into()
        .unwrap()
}

fn alive(pid: u32) -> bool {
    let output = Command::new("/bin/kill")
        .args(["-0", &pid.to_string()])
        .output()
        .unwrap();
    if output.status.success() {
        return true;
    }
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("No such process"),
        "PID observation failed, not proof of exit: {stderr}"
    );
    false
}

fn rounds(fixture: &Fixture, change: &ChangeRecord) -> Vec<String> {
    let db = rusqlite::Connection::open(&fixture.database).unwrap();
    let mut stmt = db
        .prepare("SELECT record_json FROM work_rounds WHERE change_id=?1 ORDER BY id")
        .unwrap();
    stmt.query_map([change.id.as_str()], |r| r.get(0))
        .unwrap()
        .map(Result::unwrap)
        .collect()
}

fn change(app: &tauri::AppHandle, target: &ChangeRecord) -> ChangeRecord {
    app.state::<RegistryState>()
        .change
        .authority
        .read_owned(&target.project_id, |repo| {
            repo.change(&target.project_id, &target.id)
                .map_err(sdable_core::error::ErrorInput::from)
        })
        .unwrap()
}

fn stop(
    app: &tauri::AppHandle,
    target: &ChangeRecord,
    revision: u64,
    command: &str,
) -> Result<ChangeRecord, crate::response::CommandError> {
    tauri::async_runtime::block_on(
        crate::commands::project_execution_stop::stop_change_execution(
            app.clone(),
            target.project_id.as_str().into(),
            target.id.as_str().into(),
            revision,
            command.into(),
        ),
    )
}

pub(super) fn run(app: &tauri::AppHandle, root: &Path, node: &Path) {
    eprintln!("stop-history: preparing controlled ACP");
    prepare(app, root, node);
    let state = app.state::<RegistryState>();
    let fixture = Fixture::new(&state, root);
    let target = running_with_preparation(&state, &fixture, "target", None, true);
    let side = running_with_preparation(&state, &fixture, "side", None, true);
    for change in [&target, &side] {
        round_progress::record_worker_definition(&state, &fixture, change, node);
    }
    let services = service::Services::start(app, node, &target, &side);
    play(app, &target, false, "pause-target");
    play(app, &side, false, "pause-side");
    let (old, old_peer) = bind_peer(app, &fixture, &target, 0);
    let (current, current_peer) = bind_peer(app, &fixture, &target, 1);
    let (side_worker, side_peer) = bind_peer(app, &fixture, &side, 0);
    play(app, &target, true, "play-target");
    wait_until(app, || {
        traffic(root)
            .iter()
            .any(|v| v["kind"] == "prompt" && v["sessionId"] == old_peer)
    });
    fs::write(root.join("gates").join(&old_peer), b"end_turn\n").unwrap();
    wait_until(app, || {
        traffic(root)
            .iter()
            .any(|v| v["kind"] == "prompt" && v["sessionId"] == current_peer)
    });
    wait_until(app, || {
        crate::commands::work_round::observation::is_idle(&state, &target.project_id)
    });
    fs::remove_file(root.join("gates").join(&old_peer)).unwrap();
    eprintln!("stop-history: predecessor closed and current worker prompted");
    let before = rounds(&fixture, &target);
    let supervisor = crate::control_plane::task_supervisor::supervisor(app).unwrap();
    crate::commands::session_message_queue::start_maintenance(app, supervisor.clone()).unwrap();
    let admission = tauri::async_runtime::block_on(
        crate::commands::session_message_queue::enqueue_session_message(
            app.clone(),
            old.id.as_str().into(),
            "historical-human-turn".into(),
            None,
            QueuedMessageInput {
                image_offsets: Vec::new(),
                intent_snapshot: None,
                model: MODEL.into(),
                reasoning_effort: None,
                service_tier: None,
                content: "historical-human-conversation-marker".into(),
                images: vec![],
                output_locale: "en-US".into(),
                permission_mode: "requestApproval".into(),
            },
        ),
    )
    .unwrap();
    print_record("ordinary_message_admission", &admission);
    wait_until(app, || {
        traffic(root)
            .iter()
            .filter(|v| v["kind"] == "prompt" && v["sessionId"] == old_peer)
            .count()
            == 2
    });
    let received = traffic(root)
        .into_iter()
        .rev()
        .find(|v| v["kind"] == "prompt" && v["sessionId"] == old_peer)
        .unwrap();
    assert!(
        received["prompt"]
            .to_string()
            .contains("historical-human-conversation-marker")
    );
    eprintln!("stop-history: historical ordinary prompt received");
    let summary = state
        .change
        .authority
        .read_owned(&target.project_id, |repo| {
            repo.read_work_round_summary(&target.project_id, &target.id, |id| {
                state.sessions.has_committed_turn_activity(id)
            })
        })
        .unwrap()
        .unwrap();
    assert_eq!(summary.last_active_session_id.as_ref(), Some(&current.id));
    print_record("round_during_historical_chat", &summary);
    let old_turn = TurnId::from("historical-human-turn".to_owned());
    let invocation = || {
        agents::ToolInvocation::from_bridge(
            old.id.as_str(),
            &json!({"invocationId":"historical-command-probe"}),
        )
        .unwrap()
        .unwrap()
    };
    let ready=agents::with_tool_invocation(Some(invocation()), ||crate::commands::ready_request::handle(
        app, &old, &old_turn, None, OutputLocale::EnUs,
        "submit",
        json!({"requestKey":"historical-denied","commitMessage":"test: historical worker must not submit",
            "workReport":{"authorSummary":"probe","verification":"probe","unresolvedGaps":"probe"}}),
    )).unwrap_err();
    assert!(format!("{ready:?}").contains("intercepted"), "{ready:?}");
    let blocker = agents::with_tool_invocation(Some(invocation()), || {
        crate::commands::report_implement_change_blocker(
            app,
            &old,
            &old_turn,
            &[sdable_core::work_round::HumanBlockerInput {
                title: "Probe decision".into(),
                explanation: "Probe only".into(),
                human_action: "Reply Yes or No".into(),
            }],
        )
    })
    .unwrap_err();
    assert!(
        format!("{blocker:?}").contains("intercepted"),
        "{blocker:?}"
    );
    assert_eq!(before, rounds(&fixture, &target));
    print_record(
        "historical_actual_admission_and_command_rejection",
        json!({"admission":admission,"traffic":traffic(root),"readyError":format!("{ready:?}"),"blockerError":format!("{blocker:?}"),"roundRecordsUnchanged":true,"oldWorker":old.id,"currentWorker":current.id,"ordinaryTurn":old_turn,"limits":"Authenticated handler calls, not vendor MCP."}),
    );
    play(app, &side, true, "play-side");
    wait_until(app, || {
        traffic(root)
            .iter()
            .any(|v| v["kind"] == "prompt" && v["sessionId"] == side_peer)
    });
    wait_until(app, || {
        crate::commands::work_round::observation::is_idle(&state, &target.project_id)
    });
    let target_pids = [pid(root, &old_peer), pid(root, &current_peer)];
    let side_pid = pid(root, &side_peer);
    assert!(target_pids.into_iter().all(alive) && alive(side_pid));
    let side_before = rounds(&fixture, &side);
    assert_ne!(target_pids[0], side_pid);
    assert_ne!(target_pids[1], side_pid);
    play(app, &target, false, "pause-active-target");
    let independent = std::env::var_os("SDABLE_INDEPENDENT_BROWSER_ROOT").map(|repository| {
        independent::observe(app, root, node, &fixture, &target, Path::new(&repository))
    });
    services.assert_both_running(app, "service_pause_preserves_both");
    assert!(target_pids.into_iter().all(alive) && alive(side_pid));
    assert_eq!(before, rounds(&fixture, &target));
    let paused =
        tauri::async_runtime::block_on(crate::commands::work_round::get_work_round_control(
            app.clone(),
            target.project_id.as_str().into(),
            target.id.as_str().into(),
        ))
        .unwrap();
    assert!(!paused.playing);
    assert_eq!(paused.reason.as_deref(), Some("humanPaused"));
    print_record(
        "pause_preserves_active_resources",
        json!({"control":paused,"change":change(app,&target),"targetPids":target_pids,"sidePid":side_pid,"allAlive":true,"roundRecordsUnchanged":true}),
    );
    let revision = change(app, &target).revision;
    // Stop follows execution state, not the material revision. Reuse the
    // fixture's create command ID to exercise a rejected admission.
    let conflict = stop(app, &target, revision, "target:create").unwrap_err();
    services.assert_both_running(app, "service_conflicting_stop_preserves_both");
    assert!(target_pids.into_iter().all(alive) && alive(side_pid));
    assert_eq!(before, rounds(&fixture, &target));
    print_record(
        "conflicting_stop_has_no_external_effects",
        json!({"error":conflict,"targetPids":target_pids,"sidePid":side_pid,"allAlive":true,"roundRecordsUnchanged":true}),
    );
    let db = rusqlite::Connection::open(&fixture.database).unwrap();
    db.execute(
        "UPDATE work_round_workflows SET reason=CAST(x'ff' AS TEXT) WHERE change_id=?1",
        [target.id.as_str()],
    )
    .unwrap();
    let read_error =
        tauri::async_runtime::block_on(crate::commands::work_round::get_work_round_control(
            app.clone(),
            target.project_id.as_str().into(),
            target.id.as_str().into(),
        ))
        .unwrap_err();
    print_record("control_read_failed_before_real_stop", &read_error);
    let stopped = stop(app, &target, revision + 1, "actual-stop").unwrap();
    assert_eq!(
        stopped.execution_state,
        sdable_core::authority::ExecutionState::Idle
    );
    services.assert_target_stopped(app);
    if let Some(independent) = independent {
        independent.assert_stopped(app);
    }
    wait_until(app, || target_pids.into_iter().all(|pid| !alive(pid)));
    assert!(alive(side_pid));
    assert!(state.sessions.has_active_turn(side_worker.id.as_str()));
    assert!(!state.sessions.has_active_turn(old.id.as_str()));
    assert!(!state.sessions.has_active_turn(current.id.as_str()));
    assert_eq!(side_before, rounds(&fixture, &side));
    let recovered =
        tauri::async_runtime::block_on(crate::commands::work_round::get_work_round_control(
            app.clone(),
            target.project_id.as_str().into(),
            target.id.as_str().into(),
        ))
        .unwrap();
    assert!(!recovered.playing);
    assert_eq!(recovered.reason.as_deref(), Some("humanStopped"));
    print_record(
        "real_change_stop_after_failed_control_read",
        json!({"stopped":stopped,"recoveredControl":recovered,"targetPids":target_pids,"targetPidsGone":true,"sidePid":side_pid,"sideStillAlive":true,"sideRoundRecordsUnchanged":true,"traffic":traffic(root),"targetRounds":rounds(&fixture,&target),"limits":"Actual ACP transports, Turns and registered HTTP Service resource owners; Service start/basis/generation controlled, no Bundle startup, Tilt, native Header, vendor model or OS restart."}),
    );
    let side_revision = change(app, &side).revision;
    stop(app, &side, side_revision, "cleanup-side").unwrap();
    services.assert_both_stopped(app);
    wait_until(app, || !alive(side_pid));
    supervisor.stop_maintenance();
    settle(app);
}
