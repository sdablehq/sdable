use super::work_round_start::{
    control, prepare_peer_source, running_with_preparation, select, settle, turns, wait_until,
};
use super::*;

use crate::commands::work_round::playback::set_work_round_control;
use sdable_core::{
    evidence::review::{CodebaseVerdict, EvidenceReview, ReviewInput, ReviewResult},
    session::AgentTurnOutcome,
    work_round::{WorkReport, WorkRound, WorkRoundOutcome, WorkflowControl},
};

#[derive(Clone, Copy, Debug)]
enum Route {
    Completed,
    ReadyContinue,
    ReviewRejected,
    MechanicalGap,
}

impl Route {
    fn review(self) -> bool {
        matches!(self, Self::ReviewRejected | Self::MechanicalGap)
    }

    fn label(self) -> &'static str {
        match self {
            Self::Completed => "workerCompletedWithoutCommand",
            Self::ReadyContinue => "readyCommandContinued",
            Self::ReviewRejected => "reviewRejected",
            Self::MechanicalGap => "mechanicalGap",
        }
    }
}

// Custom agents cannot receive native Turn context. Use the same isolated
// OpenCode protocol fixture as the preparation tests, with no vendor process.
#[cfg(unix)]
pub(super) fn prepare_peer(app: &tauri::AppHandle, root: &Path, node: &Path, source: &str) {
    use std::os::unix::fs::PermissionsExt;

    let script = root.join("round-peer.mjs");
    fs::write(&script, format!("#!{}\n{source}", node.display())).unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o700)).unwrap();
    let state = app.state::<RegistryState>();
    let mut observation =
        crate::commands::agent_availability::AgentAvailabilityObservation::default();
    observation.options.insert(
        "opencode".into(),
        vec![agents::AgentRuntimeOptionProbe {
            id: "opencode-cli".into(),
            label: "CLI".into(),
            available: true,
            checked: true,
            version: Some("1.0.0".into()),
            executable_path: Some(script),
            detail: None,
            diagnostic: None,
        }],
    );
    {
        let configuration = state.agent_configuration.verified().unwrap();
        let mut entries = state.agent_availability_confirmations.verified().unwrap();
        let mut next = entries.clone();
        next.record(&observation, &configuration);
        entries.commit(next).unwrap();
    }
    work_round_start::prepare_adapter(app, "opencode");
    work_round_start::select_model(&state, "opencode", "fixture/model", true, true);
}

pub(super) fn rotate_workers(state: &RegistryState) {
    // Exercise a change of worker identity even when the application defaults
    // to continuing with the previous worker after a rejected review.
    let mut current = state.agent_intents.lock().unwrap();
    let mut next = current.clone();
    next.intents
        .entry(agents::intents::AgentIntent::Execute)
        .or_default()
        .reuse_worker = Some(false);
    current.commit(next).unwrap();
}

pub(super) fn record_worker_definition(
    state: &RegistryState,
    fixture: &Fixture,
    change: &ChangeRecord,
    node: &Path,
) {
    // This fixture admits the round directly. Populate the isolated worker's
    // recorded definition just as the normal change startup does.
    let workspace = state
        .git
        .execute_sync(|git| {
            crate::commands::verified_change_workspace(git, &fixture.project.source_path, change)
        })
        .unwrap()
        .path;
    crate::commands::definition_documents::write_definition_documents(
        crate::control_plane::process::command_executor().as_ref(),
        &workspace,
        &state.resource_dir,
        Some(node),
        change,
        change.definition_documents.as_ref().unwrap(),
        None,
    )
    .unwrap();
    git(&workspace, &["add", "--", "openspec/changes"]);
    git(&workspace, &["commit", "-m", "test: prepare round fixture"]);
}

pub(super) fn prepare(app: &tauri::AppHandle, root: &Path, node: &Path) {
    fs::create_dir(root.join("gates")).unwrap();
    let source = r#"import {createInterface} from 'node:readline';
import {appendFileSync,existsSync,readFileSync,watch} from 'node:fs';
import {join} from 'node:path';
const browserPeer=process.argv[2]==='acp';
if(process.argv[2]==='--version') {process.stdout.write('1.0.0\n');process.exit(0);}
if(process.argv[2]==='models') {process.stdout.write('fixture/model\n{"id":"model","providerID":"fixture","name":"Isolated model"}\n');process.exit(0);}
const model=browserPeer?'fixture/model':'isolated-model';
const configOptions=[{id:'model',category:'model',type:'select',currentValue:model,options:[{value:model,name:'Isolated model'}]}];
let pending;
const reply=(id,result)=>process.stdout.write(JSON.stringify({jsonrpc:'2.0',id,result})+'\n');
createInterface({input:process.stdin}).on('line', line => {
 const r=JSON.parse(line);
 if(r.method==='session/cancel') {
  if(pending) {pending.watcher.close();reply(pending.id,{stopReason:'cancelled'});pending=undefined;}
  return;
 }
 if(r.id===undefined) return;
 if(r.method==='session/prompt') {
  if(pending) throw new Error('duplicate prompt while held');
  if(browserPeer && !r.params.prompt.some(block=>block.annotations?.audience?.includes('assistant') && block.text))
   throw new Error('Missing native Turn context');
  const material=existsSync(__WATCH__)?readFileSync(readFileSync(__WATCH__,'utf8'),'utf8'):undefined;
  appendFileSync(__LOG__,JSON.stringify({sessionId:r.params.sessionId,id:r.id,material,blockerAnswer:JSON.stringify(r.params.prompt).includes('blocker-decision-probe')})+'\n');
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
 if(r.method==='initialize') result={protocolVersion:1,
  agentInfo:{name:browserPeer?'OpenCode':'Round progress probe',version:'1.0.0'},agentCapabilities:{loadSession:true}};
 if(r.method==='session/new' || r.method==='session/load') result={
  sessionId:r.method==='session/load'?r.params.sessionId:'unused-fresh-session',configOptions};
 if(r.method==='session/set_config_option' && r.params.configId==='model' && r.params.value===model)
  result={configOptions};
 reply(r.id,result);
});
"#;
    let source = source
        .replace(
            "__WATCH__",
            &serde_json::to_string(&root.join("watch-file")).unwrap(),
        )
        .replace(
            "__LOG__",
            &serde_json::to_string(&root.join("prompts")).unwrap(),
        )
        .replace(
            "__GATES__",
            &serde_json::to_string(&root.join("gates")).unwrap(),
        );
    #[cfg(unix)]
    if std::env::var_os("SDABLE_ROUND_PROGRESS_BROWSER_ROOT").is_some()
        || std::env::var_os("SDABLE_ROUND_PROGRESS_UNBOUND_BROWSER_ROOT").is_some()
    {
        prepare_peer(app, root, node, &source);
        return;
    }
    prepare_peer_source(app, root, node, &source);
    select(&app.state::<RegistryState>(), true, true);
}

pub(super) fn prompt_log(root: &Path) -> Vec<Value> {
    match fs::read_to_string(root.join("prompts")) {
        Ok(text) => text
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect(),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => vec![],
        Err(error) => panic!("read controlled ACP prompt log: {error}"),
    }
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

pub(super) fn bind_peer(
    app: &tauri::AppHandle,
    fixture: &Fixture,
    change: &ChangeRecord,
    ordinal: u32,
) -> (AgentSession, String) {
    let state = app.state::<RegistryState>();
    let session = tauri::async_runtime::block_on(
        crate::commands::intent_agent_session::ensure_intent_agent_session(
            app.state::<RegistryState>(),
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
    let workspace = state
        .git
        .execute_sync(|git| {
            crate::commands::verified_change_workspace(git, &fixture.project.source_path, change)
        })
        .unwrap()
        .path;
    let provider = format!("round-progress-{}-{ordinal}", change.id.as_str());
    let mut current = state.sessions.lock_session(&session.id).unwrap();
    let mut next = current.clone();
    next.record_provider_session(
        &session.id,
        provider.clone(),
        workspace.to_string_lossy().into_owned(),
    )
    .unwrap();
    current.persist(next).unwrap();
    (session, provider)
}

fn persisted(fixture: &Fixture, change: &ChangeRecord) -> (Vec<WorkRound>, Vec<Value>) {
    let db = rusqlite::Connection::open(&fixture.database).unwrap();
    let mut statement = db
        .prepare("SELECT record_json FROM work_rounds WHERE change_id=?1")
        .unwrap();
    let mut rounds: Vec<WorkRound> = statement
        .query_map([change.id.as_str()], |row| row.get::<_, String>(0))
        .unwrap()
        .map(|row| serde_json::from_str(&row.unwrap()).unwrap())
        .collect();
    rounds.sort_by_key(|round| round.ordinal);
    let mut statement = db.prepare(
        "SELECT t.id,t.session_id,t.status,t.outcome FROM turns t JOIN sessions s ON s.id=t.session_id
         WHERE s.subject_kind='change' AND s.subject_key=?1 ORDER BY t.started_at_ms,t.id",
    ).unwrap();
    let actual = statement
        .query_map([change.id.as_str()], |row| {
            Ok(
                json!({"id":row.get::<_,String>(0)?,"sessionId":row.get::<_,String>(1)?,
            "status":row.get::<_,String>(2)?,"outcome":row.get::<_,Option<String>>(3)?}),
            )
        })
        .unwrap()
        .map(Result::unwrap)
        .collect();
    (rounds, actual)
}

fn assert_admitted(
    app: &tauri::AppHandle,
    root: &Path,
    fixture: &Fixture,
    change: &ChangeRecord,
    workers: &[(AgentSession, String)],
    ordinal: usize,
) {
    wait_until(app, || {
        prompt_log(root)
            .iter()
            .any(|p| p["sessionId"] == workers[ordinal].1)
    });
    let (rounds, actual) = persisted(fixture, change);
    assert_eq!(rounds.len(), ordinal + 1);
    assert_eq!(
        actual.len(),
        ordinal + 1,
        "one real Turn for every new worker"
    );
    for (index, round) in rounds.iter().enumerate() {
        assert_eq!(round.worker_session_id, workers[index].0.id);
        assert_eq!(round.worker_resume_count, 0);
        assert_eq!(round.attempt_id, *change.attempt_id.as_ref().unwrap());
        assert_eq!(
            actual
                .iter()
                .filter(|t| t["sessionId"] == round.worker_session_id.as_str())
                .count(),
            1
        );
        assert_eq!(
            prompt_log(root)
                .iter()
                .filter(|p| p["sessionId"] == workers[index].1)
                .count(),
            1
        );
    }
    if ordinal > 0 {
        assert_ne!(
            rounds[ordinal - 1].worker_session_id,
            rounds[ordinal].worker_session_id
        );
        assert!(rounds[ordinal - 1].progress_fingerprint.is_some());
        assert_eq!(
            rounds[ordinal].progress_fingerprint,
            rounds[ordinal - 1].progress_fingerprint,
            "dispatch must inherit the COMMITTED predecessor fingerprint before this prompt settles"
        );
    }
    print_record(
        "新worker持久指纹与Turn回读",
        json!({"rounds":rounds,"turns":actual,
        "sqliteRead":true,"controlledAcpPeer":true,"fixtureProviderBinding":true}),
    );
}

pub(super) fn attach_continue(
    app: &tauri::AppHandle,
    change: &ChangeRecord,
    worker: &AgentSession,
    ordinal: usize,
) {
    let state = app.state::<RegistryState>();
    let turn = turns(&state, change)
        .into_iter()
        .find(|t| t.session_id == worker.id)
        .unwrap();
    let execution = crate::commands::implement_change_execution::ensure_implementation_receipt(
        app,
        worker,
        "round-progress-fixture",
    )
    .unwrap();
    let key = format!("fixture-continue-{ordinal}");
    state
        .change
        .authority
        .write_owned(&change.project_id, |repo| {
            repo.submit_ready_request(
                &change.project_id,
                &execution.id,
                &key,
                &worker.id,
                &turn.id,
                "test(work-round): 验证跨轮进展指纹\n",
                &WorkReport {
                    author_summary: "这是预置的continue结果，不是实际ready工具或正式Review。"
                        .into(),
                    verification: "真实Host结算此结果后开启新worker，探针回读SQLite。".into(),
                    unresolved_gaps: "未执行vendor模型、正式Review或Ready。".into(),
                },
                3,
            )?;
            repo.settle_ready_request(
                &change.project_id,
                &execution.id,
                &key,
                Ok(json!({"status":"continue","reason":"fixtureContinue"})),
                4,
            )
        })
        .unwrap();
}

pub(super) fn basis(app: &tauri::AppHandle, change: &ChangeRecord) -> String {
    crate::commands::capture_evidence::basis_for_change(&app.state::<RegistryState>(), change)
        .unwrap()
}

fn review_fixture(
    change: &ChangeRecord,
    worker: &AgentSession,
    material: &str,
    route: Route,
) -> EvidenceReview {
    EvidenceReview {
        session_id: format!("fixture-review:{}", worker.id.as_str()).into(),
        execution_id: format!("fixture-review-execution:{}", worker.id.as_str()).into(),
        ready_request_id: None,
        policy_digest: "fixture-not-formal-review".into(),
        input: ReviewInput {
            commit_message: Some("test(work-round): 预置Review结果\n".into()),
            human_review: None,
            project_id: change.project_id.clone(),
            change_id: change.id.clone(),
            attempt_id: change.attempt_id.clone().unwrap(),
            material_basis: material.into(),
            requirements: vec![],
            evidence: vec![],
            bindings: vec![],
            preview_context: None,
            frozen_definition_revision: None,
        },
        verdicts: None,
        result: Some(ReviewResult {
            codebase: CodebaseVerdict {
                summary: Some("预置的稳定Review结论，未运行正式reviewer。".into()),
                approved: matches!(route, Route::MechanicalGap),
                reason: "fixture result with the same failure semantics across rounds".into(),
            },
            verdicts: vec![],
        }),
        failure: None,
        failure_diagnostic: None,
    }
}

fn complete_round(
    app: &tauri::AppHandle,
    root: &Path,
    change: &ChangeRecord,
    worker: &(AgentSession, String),
    route: Route,
    ordinal: usize,
) {
    if matches!(route, Route::ReadyContinue) {
        attach_continue(app, change, &worker.0, ordinal);
    }
    if route.review() {
        playback(
            app,
            change,
            false,
            &format!("review-fixture-pause-{ordinal}"),
        );
    }
    fs::write(root.join("gates").join(&worker.1), b"end_turn\n").unwrap();
    assert!(
        app.state::<RegistryState>()
            .sessions
            .wait_for_sessions_inactive(std::slice::from_ref(&worker.0.id), Duration::from_secs(15))
            .unwrap(),
        "bounded WorkRound observation timed out"
    );
    if route.review() {
        settle(app);
        let state = app.state::<RegistryState>();
        assert!(
            turns(&state, change)
                .iter()
                .filter(|t| t.session_id == worker.0.id)
                .all(|t| t.outcome == Some(AgentTurnOutcome::Completed))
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
        let material = basis(app, change);
        let review = review_fixture(change, &worker.0, &material, route);
        tauri::async_runtime::block_on(async {
            match route {
                Route::ReviewRejected => crate::commands::work_round::after_review_rejected(
                    app, change.clone(), Some(&review), Some(material),
                ).await,
                Route::MechanicalGap => crate::commands::work_round::after_review_mechanical_gap(
                    app, change.clone(), Some(&review), Some(material),
                    json!({"kind":"fixtureMechanicalGap","message":"same worker-repairable predicate gap"}),
                ).await,
                _ => unreachable!(),
            }
        }).unwrap();
    }
}

fn run_case(app: &tauri::AppHandle, root: &Path, route: Route, progress: bool) {
    let state = app.state::<RegistryState>();
    let tag = format!(
        "{}-{}",
        route.label(),
        if progress {
            "material-progress"
        } else {
            "unchanged"
        }
    );
    let directory = root.join(&tag);
    fs::create_dir(&directory).unwrap();
    let fixture = Fixture::new(&state, &directory);
    let change = running_with_preparation(&state, &fixture, &tag, None, true);
    playback(app, &change, false, "fixture-initial-pause");
    let limit = if progress { 3 } else { 2 };
    let workers: Vec<_> = (0..limit)
        .map(|ordinal| bind_peer(app, &fixture, &change, ordinal))
        .collect();
    settle(app);
    let (empty, no_turns) = persisted(&fixture, &change);
    assert!(
        empty.is_empty() && no_turns.is_empty(),
        "prebinding creates no Turn or round"
    );
    let start_prompts = prompt_log(root).len();
    playback(app, &change, true, "fixture-initial-play");
    assert_admitted(app, root, &fixture, &change, &workers, 0);
    let original_basis = basis(app, &change);
    let events = std::sync::Arc::new((
        std::sync::Mutex::new(Vec::<Value>::new()),
        std::sync::Condvar::new(),
    ));
    let listener = app.listen("sdable-projection-invalidated", {
        let events = events.clone();
        let change_id = change.id.as_str().to_owned();
        move |event| {
            let payload: Value = serde_json::from_str(event.payload()).unwrap();
            if payload["resourceId"] == change_id {
                events.0.lock().unwrap().push(payload);
                events.1.notify_all();
            }
        }
    });
    complete_round(app, root, &change, &workers[0], route, 0);
    assert_admitted(app, root, &fixture, &change, &workers, 1);
    let (rotated, _) = persisted(&fixture, &change);
    let (observed, wait) = events
        .1
        .wait_timeout_while(
            events.0.lock().unwrap(),
            Duration::from_secs(15),
            |events| {
                !(events.iter().any(|event| {
                    event["workRoundHistory"]["roundIds"]
                        .as_array()
                        .is_some_and(|ids| ids.contains(&json!(rotated[0].round_id)))
                }) && events.iter().any(|event| {
                    event["workRoundHistory"]["boundSessionId"] == workers[1].0.id.as_str()
                        && event["workRoundHistory"]["roundIds"] == json!([rotated[1].round_id])
                }) && events.iter().any(|event| {
                    let summary = &event["workRoundSummary"]["summary"];
                    summary["round"]["roundId"] == rotated[1].round_id
                        && summary["round"]["role"] == "worker"
                        && summary["latestSessionId"] == workers[1].0.id.as_str()
                }))
            },
        )
        .unwrap();
    drop(observed);
    app.unlisten(listener);
    assert!(!wait.timed_out(), "bounded WorkRound observation timed out");
    assert!(control(&state, &change).unwrap().playing);
    let first_fingerprint = persisted(&fixture, &change).0[1]
        .progress_fingerprint
        .clone()
        .unwrap();
    assert_eq!(
        basis(app, &change),
        original_basis,
        "fixture and first handoff did not change material"
    );
    if progress {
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
        fs::write(
            workspace.join(".gitignore"),
            ".sdable/\n# round-progress material change\n",
        )
        .unwrap();
        let changed_basis = basis(app, &change);
        assert_ne!(original_basis, changed_basis);
        complete_round(app, root, &change, &workers[1], route, 1);
        assert_admitted(app, root, &fixture, &change, &workers, 2);
        let next = persisted(&fixture, &change).0;
        assert_ne!(
            next[2].progress_fingerprint.as_deref(),
            Some(first_fingerprint.as_str())
        );
        assert!(control(&state, &change).unwrap().playing);
        assert_eq!(basis(app, &change), changed_basis);
        print_record(
            "材料进展后真实换轮",
            json!({"case":tag,"before":original_basis,
            "after":changed_basis,"rounds":next,"turnCount":3}),
        );
    }
    let last = workers.len() - 1;
    complete_round(app, root, &change, &workers[last], route, last);
    wait_until(app, || control(&state, &change).is_some_and(|c| !c.playing));
    settle(app);
    let saved = control(&state, &change).unwrap();
    assert_eq!(saved.reason.as_deref(), Some("noProgress"));
    playback(app, &change, true, "repeat-play-after-no-progress");
    assert_eq!(
        control(&state, &change).unwrap().reason.as_deref(),
        Some("noProgress")
    );
    let (rounds, actual) = persisted(&fixture, &change);
    assert_eq!(rounds.len(), workers.len());
    assert_eq!(actual.len(), workers.len());
    assert_eq!(rounds[last].outcome, Some(WorkRoundOutcome::Blocked));
    assert_eq!(prompt_log(root).len() - start_prompts, workers.len());
    assert!(
        turns(&state, &change)
            .iter()
            .all(|t| t.outcome == Some(AgentTurnOutcome::Completed))
    );
    let store = state
        .change
        .authority
        .read_owned(&change.project_id, |repo| {
            repo.round_store(&change.project_id, &change.id)
        })
        .unwrap();
    for round in &rounds[..last] {
        assert_eq!(
            round.outcome,
            Some(if route.review() {
                WorkRoundOutcome::Rejected
            } else {
                WorkRoundOutcome::Incomplete
            })
        );
        let handoff = store
            .handoffs
            .values()
            .find(|handoff| handoff.round_id == round.round_id)
            .unwrap();
        assert_eq!(handoff.reason, route.label());
        if matches!(route, Route::MechanicalGap) {
            assert!(
                handoff
                    .failed_items
                    .iter()
                    .any(|item| item["kind"] == "fixtureMechanicalGap")
            );
        }
    }
    assert!(
        store
            .handoffs
            .values()
            .any(|handoff| handoff.round_id == rounds[last].round_id
                && handoff.reason == "noProgress")
    );
    print_record(
        "共同换轮边界无进展停止",
        json!({"case":tag,"control":saved,"rounds":rounds,
        "turns":actual,"handoffs":store.handoffs,"promptCount":workers.len(),
        "fixtureProviderBindings":true,"fixtureReadyContinue":matches!(route,Route::ReadyContinue),
        "fixtureReview":route.review(),"fixtureReviewControlRestoration":route.review(),
        "controlledAcpPeer":true,"vendorModel":false,"formalReviewExecuted":false,
        "fixtureOldTurn":false,"nativeWindow":false,"processRestart":false}),
    );
}

fn closed_history(app: &tauri::AppHandle, root: &Path) {
    let state = app.state::<RegistryState>();
    let directory = root.join("closed-history");
    fs::create_dir(&directory).unwrap();
    let fixture = Fixture::new(&state, &directory);
    let change = running_with_preparation(&state, &fixture, "closed-history", None, true);
    playback(app, &change, false, "closed-history-pause");
    let workers: Vec<_> = (0..3)
        .map(|n| bind_peer(app, &fixture, &change, n))
        .collect();
    for (ordinal, fingerprint) in ["older-failure", "latest-failure"].iter().enumerate() {
        state
            .change
            .authority
            .write_owned(&change.project_id, |repo| {
                let round = repo.ensure_work_round(
                    &change.project_id,
                    &change.id,
                    change.attempt_id.as_ref().unwrap(),
                    &workers[ordinal].0.id,
                    10,
                )?;
                repo.record_round_progress(
                    &change.project_id,
                    &change.id,
                    &round.round_id,
                    fingerprint,
                    11,
                )?;
                repo.close_work_round(
                    &change.project_id,
                    &change.id,
                    &round.round_id,
                    WorkRoundOutcome::Incomplete,
                    12,
                )?;
                Ok(())
            })
            .unwrap();
    }
    settle(app);
    assert!(
        turns(&state, &change).is_empty(),
        "history is a fixture, not executed Turns"
    );
    let before = prompt_log(root).len();
    playback(app, &change, true, "closed-history-play");
    wait_until(app, || {
        prompt_log(root)
            .iter()
            .any(|p| p["sessionId"] == workers[2].1)
    });
    let (rounds, actual) = persisted(&fixture, &change);
    assert_eq!(rounds.len(), 3);
    assert_eq!(rounds[2].worker_session_id, workers[2].0.id);
    assert_eq!(
        rounds[2].progress_fingerprint.as_deref(),
        Some("latest-failure")
    );
    assert_eq!(actual.len(), 1);
    assert_eq!(prompt_log(root).len() - before, 1);
    print_record(
        "无活动轮次继承最近已提交前驱",
        json!({"rounds":rounds,"turns":actual,
        "fixtureClosedHistory":true,"fixtureProviderBindings":true,"controlledAcpPeer":true}),
    );
    playback(app, &change, false, "closed-history-cleanup");
    fs::write(root.join("gates").join(&workers[2].1), b"end_turn\n").unwrap();
    settle(app);
}

#[path = "round_definition_revisions.rs"]
mod round_definition_revisions;
pub(super) use round_definition_revisions::run as run_definition_revisions;

#[path = "round_progress_browser.rs"]
mod browser;

#[path = "round_progress_reviewer.rs"]
mod reviewer;

#[path = "round_progress_detail.rs"]
mod detail;

#[path = "round_progress_unbound.rs"]
mod unbound;

pub(super) fn run(app: &tauri::AppHandle, root: &Path, node: &Path) {
    prepare(app, root, node);
    if let Some(repository) = std::env::var_os("SDABLE_ROUND_PROGRESS_UNBOUND_BROWSER_ROOT") {
        unbound::run(app, root, node, Path::new(&repository));
        return;
    }
    if let Some(repository) = std::env::var_os("SDABLE_ROUND_PROGRESS_BROWSER_ROOT") {
        browser::run(app, root, node, Path::new(&repository));
        return;
    }
    closed_history(app, root);
    for route in [
        Route::Completed,
        Route::ReadyContinue,
        Route::ReviewRejected,
        Route::MechanicalGap,
    ] {
        for progress in [false, true] {
            run_case(app, root, route, progress);
        }
    }
}
