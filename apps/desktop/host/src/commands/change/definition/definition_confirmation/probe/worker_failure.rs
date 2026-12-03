use super::work_round_start::{
    control, prepare_peer_mode, running_with_preparation, select, settle, turns,
};
use super::*;
use sdable_core::work_round::{SubmissionStatus, WorkflowControl};

pub(super) fn run(app: &tauri::AppHandle, root: &Path, node: &Path) {
    let failures = prepare_peer_mode(app, root, node, true);
    let marker = root.join("fail-worker");
    let finish = root.join("finish-prompts");
    let script = root.join("work-round-peer.mjs");
    let source = fs::read_to_string(&script).unwrap();
    let prompt = format!(
        r#"if(r.method==='session/prompt') {{
 const worker=!globalThis.seen && JSON.stringify(r.params).includes('Read the current Sdable context');
 if(worker) globalThis.seen=true;
 console.error('worker-probe prompt',JSON.stringify(r.params).includes('Read the current Sdable context'));
 const released=()=>{{
  if(!pending.has(r.id)) return;
  const result=existsSync({finish})?{{result:{{stopReason:'end_turn'}}}}:
   worker && existsSync({marker})?{{error:{{code:-32000,message:'injected worker transport failure'}}}}:undefined;
  if(!result) return;
  pending.get(r.id).close();pending.delete(r.id);
  process.stdout.write(JSON.stringify({{jsonrpc:'2.0',id:r.id,...result}})+'\n');
 }};
 pending.set(r.id,watch(dirname({finish}),released));
 released();
 return;"#,
        finish = serde_json::to_string(&finish).unwrap(),
        marker = serde_json::to_string(&marker).unwrap()
    );
    let source = format!(
        "import {{existsSync,watch}} from 'node:fs';\nimport {{dirname}} from 'node:path';\nconst pending=new Map();\n{}",
        source.replace("if(r.method==='session/prompt') {", &prompt)
    );
    fs::write(&script, source.replace(
        "if(r.id===undefined) return;",
        "if(r.method==='session/cancel') { for(const [id,watcher] of pending) { watcher.close(); process.stdout.write(JSON.stringify({jsonrpc:'2.0',id,result:{stopReason:'cancelled'}})+'\\n'); } pending.clear(); return; } if(r.id===undefined) return;"
    )).unwrap();
    let state = app.state::<RegistryState>();
    select(&state, true, true);
    for pending in [false, true] {
        let tag = if pending {
            "ready-worker"
        } else {
            "recover-worker"
        };
        let directory = root.join(tag);
        fs::create_dir(&directory).unwrap();
        let fixture = Fixture::new(&state, &directory);
        let change = running_with_preparation(&state, &fixture, tag, None, true);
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
        tauri::async_runtime::block_on(
            crate::commands::work_round::playback::set_work_round_control(
                app.clone(),
                change.project_id.as_str().into(),
                change.id.as_str().into(),
                true,
                format!("{tag}:play"),
            ),
        )
        .unwrap();
        print_record("等待原worker", tag);
        wait(app, || {
            turns(&state, &change)
                .iter()
                .any(|t| t.status == AgentTurnStatus::Running)
        });
        let original = turns(&state, &change)[0].clone();
        let worker = state
            .sessions
            .read_session(&original.session_id)
            .unwrap()
            .session(&original.session_id)
            .unwrap()
            .clone();
        let submitted = if pending {
            let invocation = agents::ToolInvocation::from_bridge(
                worker.id.as_str(),
                &json!({"invocationId":"worker-ready"}),
            )
            .unwrap();
            let result = agents::with_tool_invocation(invocation, || crate::commands::ready_request::handle(
                app, &worker, &original.id, None, OutputLocale::ZhCn,
                "submit",
                json!({"requestKey":"worker:failure","commitMessage":"test(worker): 保留已受理 Review\n",
                "workReport":{"authorSummary":"验证实际 worker 失败出口。","verification":"生产 Host 与脚本 ACP，持久回读。","unresolvedGaps":"没有真实模型或原生窗口。"}}),
            )).unwrap();
            assert_eq!(result["status"], "working");
            Some(result)
        } else {
            None
        };
        failures.lock().unwrap().clear();
        let diagnostic_count = app
            .state::<crate::startup::StartupDiagnostics>()
            .snapshot()
            .len();
        fs::write(&marker, "fail original worker").unwrap();
        print_record("等待真实RPC失败结算", tag);
        wait(app, || {
            app.state::<crate::startup::StartupDiagnostics>()
                .snapshot()
                .len()
                > diagnostic_count
        });
        if !pending {
            print_record("等待同Session第二Turn", tag);
            wait(app, || {
                let current = turns(&state, &change);
                current.len() == 2
                    && current.iter().any(|turn| {
                        turn.id != original.id && turn.status == AgentTurnStatus::Running
                    })
            });
        }
        let actual = turns(&state, &change);
        let worker_turns: Vec<_> = actual
            .iter()
            .filter(|t| t.session_id == worker.id)
            .collect();
        let rounds = state
            .change
            .authority
            .read_owned(&change.project_id, |repo| {
                repo.round_store(&change.project_id, &change.id)
            })
            .unwrap();
        let round = rounds.rounds.values().next().unwrap();
        assert_eq!(rounds.rounds.len(), 1);
        assert_eq!(
            worker_turns
                .iter()
                .find(|t| t.id == original.id)
                .unwrap()
                .outcome,
            Some(sdable_core::session::AgentTurnOutcome::Failed)
        );
        assert!(round.outcome.is_none());
        assert!(control(&state, &change).unwrap().playing);
        let request = submitted.as_ref().map(|result| {
            state
                .change
                .authority
                .read_owned(&change.project_id, |repo| {
                    Ok(repo
                        .actions_for_change(&change.project_id, &change.id)?
                        .submission_by_id(result["requestId"].as_str().unwrap()))
                })
                .unwrap()
                .unwrap()
        });
        if pending {
            assert_eq!(worker_turns.len(), 1);
            assert_eq!(round.worker_resume_count, 0);
            assert_eq!(request.as_ref().unwrap().status, SubmissionStatus::Working);
        } else {
            assert_eq!(round.worker_resume_count, 1);
            assert_eq!(worker_turns.len(), 2);
            assert_ne!(worker_turns[0].id, worker_turns[1].id);
        }
        print_record(
            "实际worker传输失败出口",
            json!({"pendingReady":pending,"round":round,"turns":actual,"request":request,
            "reported":failures.lock().unwrap().iter().map(|e| e.diagnostic_data()).collect::<Vec<_>>(),
            "hostDiagnostics":app.state::<crate::startup::StartupDiagnostics>().snapshot(),
            "realHostDispatch":true,"scriptedACP":true,"realAgent":false,"nativeWindow":false}),
        );
        tauri::async_runtime::block_on(
            crate::commands::work_round::playback::set_work_round_control(
                app.clone(),
                change.project_id.as_str().into(),
                change.id.as_str().into(),
                false,
                format!("{tag}:pause-cleanup"),
            ),
        )
        .unwrap();
        fs::write(&finish, "finish scripted prompts after observation").unwrap();
        settle(app);
        fs::remove_file(&finish).unwrap();

        let current = state
            .change
            .authority
            .read_owned(&change.project_id, |repo| {
                repo.change(&change.project_id, &change.id)
                    .map_err(sdable_core::error::ErrorInput::from)
            })
            .unwrap();
        crate::commands::project_execution_stop::stop_change(
            state.clone(),
            change.project_id.as_str().into(),
            change.id.as_str().into(),
            current.revision,
            format!("{tag}:cleanup"),
        )
        .unwrap();
        settle(app);
        fs::remove_file(&marker).unwrap();
    }
    let directory = root.join("preparation-refusal");
    fs::create_dir(&directory).unwrap();
    let fixture = Fixture::new(&state, &directory);
    let change = running_with_preparation(&state, &fixture, "preparation-refusal", None, false);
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
    let refused = tauri::async_runtime::block_on(
        crate::commands::work_round::playback::set_work_round_control(
            app.clone(),
            change.project_id.as_str().into(),
            change.id.as_str().into(),
            true,
            "preparation-refusal:play".into(),
        ),
    );
    assert!(refused.is_err());
    settle(app);
    assert!(turns(&state, &change).is_empty());
    assert_eq!(
        control(&state, &change).unwrap().reason.as_deref(),
        Some("workerUnavailable")
    );
    let saved = state
        .change
        .authority
        .read_owned(&change.project_id, |repo| {
            repo.change(&change.project_id, &change.id)
                .map_err(sdable_core::error::ErrorInput::from)
        })
        .unwrap();
    assert_eq!(
        saved.execution_state,
        sdable_core::authority::ExecutionState::Active
    );
    print_record(
        "准备失败不冒充Human停止",
        json!({"error":format!("{refused:?}"),"change":saved,"turnCount":0,"realAgent":false}),
    );
}

fn wait(app: &tauri::AppHandle, mut predicate: impl FnMut() -> bool) {
    let deadline = std::time::Instant::now() + Duration::from_secs(20);
    let owner = crate::control_plane::task_supervisor::supervisor(app).unwrap();
    while !predicate() {
        assert!(
            std::time::Instant::now() < deadline,
            "worker failure observation timed out"
        );
        owner.poll();
        std::thread::sleep(Duration::from_millis(10));
    }
}
