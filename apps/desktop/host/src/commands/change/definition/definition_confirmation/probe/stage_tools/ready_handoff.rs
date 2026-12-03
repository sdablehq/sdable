#[path = "ready_handoff/result_registration.rs"]
mod result_registration;
#[path = "ready_handoff/session_reuse.rs"]
mod session_reuse;

use super::*;
use sdable_core::{
    error::ErrorInput,
    session::{
        AgentTrigger, DelegatedFactKind, SessionAnchorKind, SessionId, SessionMessageSource,
        SessionReadScope, initial_delegated_turn_id,
    },
    work_round::SubmissionStatus,
};
use tauri::Listener;

#[derive(Serialize, serde::Deserialize)]
struct Handoff {
    change: ChangeId,
    worker: SessionId,
    worker_turn: TurnId,
    request: String,
    reviewer: SessionId,
    review_turn: TurnId,
}

fn evidence(
    state: &RegistryState,
    project: &ProjectId,
    change: &ChangeId,
) -> sdable_core::evidence::EvidenceStore {
    state.change.evidence_for_change(project, change).unwrap()
}

fn prompt_count(root: &Path) -> usize {
    match fs::read_to_string(root.join("review-prompts")) {
        Ok(log) => log.lines().count(),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => 0,
        Err(error) => panic!("read reviewer prompt observations: {error}"),
    }
}

fn drain(app: &tauri::AppHandle) {
    let owner = crate::control_plane::task_supervisor::supervisor(app).unwrap();
    assert!(
        tauri::async_runtime::block_on(
            owner.wait_settled(Instant::now() + Duration::from_secs(15), false,)
        )
        .unwrap()
    );
}

fn settle_worker(
    state: &RegistryState,
    worker: &AgentSession,
    turn: &TurnId,
) -> sdable_core::session::AgentTurn {
    state
        .sessions
        .with_session_owned(&worker.id, |sessions| {
            let mut next = sessions.clone();
            let terminal = next.finish_turn(
                turn,
                AgentTurnStatus::Completed,
                None,
                None,
                crate::control_plane::now_ms()?,
            )?;
            sessions.persist(next)?;
            Ok(terminal)
        })
        .unwrap()
}

fn seed_pending_results(
    state: &RegistryState,
    workspace: &Path,
    worker: &AgentSession,
    worker_turn: &TurnId,
    count: usize,
) -> Vec<(TurnId, String)> {
    state
        .sessions
        .with_family_owned(&worker.id, |store| {
            let mut next = store.clone();
            next.admit_human_anchor(
                &worker.id,
                worker_turn,
                &format!("user:{}", worker_turn.as_str()),
                SessionAnchorKind::UserMessage,
                SessionMessageSource::Composer,
                "Run the isolated Ready handoff observation.",
            )?;
            let mut results = Vec::new();
            for index in 1..=count {
                let content = format!("Ready handoff fixture child result {index}");
                let child = next
                    .admit_delegated_session(
                        &worker.id,
                        worker_turn,
                        &format!("{}:child:{index}", worker_turn.as_str()),
                        &content,
                        ADAPTER,
                        "isolated-model",
                        None,
                        None,
                    )?
                    .session;
                next.bind_delegated_workspace(&child.id, workspace.to_string_lossy().into_owned())?;
                let child_turn = initial_delegated_turn_id(&child.id);
                next.begin_turn(
                    child_turn.clone(),
                    &child.id,
                    "isolated-model".into(),
                    None,
                    None,
                    Some("requestApproval".into()),
                    format!("input:{}", child_turn.as_str()),
                    format!("assistant:{}", child_turn.as_str()),
                    crate::control_plane::now_ms()?,
                )?;
                next.mark_turn_running(&child_turn)?;
                next.finish_turn(
                    &child_turn,
                    AgentTurnStatus::Completed,
                    None,
                    None,
                    crate::control_plane::now_ms()?,
                )?;
                next.record_delegated_result(
                    &worker.id,
                    worker_turn,
                    &child.id,
                    &child_turn,
                    &content,
                )?;
                results.push((child_turn, content));
            }
            store.persist(next)?;
            Ok(results)
        })
        .unwrap()
}

fn observe_released_results(
    app: &tauri::AppHandle,
    state: &RegistryState,
    worker: &AgentSession,
    worker_turn: &TurnId,
    results: &[(TurnId, String)],
) {
    let owner = crate::control_plane::task_supervisor::supervisor(app).unwrap();
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        let report = tauri::async_runtime::block_on(
            owner.settlement_report(Instant::now() + Duration::from_millis(100), false),
        );
        assert!(report.failures.is_empty(), "Host task settlement failed");
        if !report
            .pending
            .iter()
            .any(|task| task.contains("subagent_parent_continuation"))
        {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "parent continuation did not settle"
        );
    }
    let store = state.sessions.read_family(&worker.id).unwrap();
    let turns = store.turns_for_session(&worker.id);
    let receipts = state
        .change
        .authority
        .read_owned(&worker.project_id, |repo| {
            Ok(repo.actions_for_session(&worker.project_id, &worker.id)?)
        })
        .unwrap()
        .executions_for_project(&worker.project_id);
    let errors = receipts
        .iter()
        .filter_map(|receipt| receipt.error_code.map(|code| code.get()))
        .collect::<Vec<_>>();
    let diagnostics = crate::runtime_log::host_diagnostics::read(None);
    assert!(!diagnostics.has_more && !diagnostics.discontinuity && diagnostics.error.is_none());
    let host_30003 = diagnostics
        .content
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).unwrap())
        .filter(|line| line["code"] == 30003)
        .collect::<Vec<_>>();
    let mut observations = Vec::new();
    for (child_turn, content) in results {
        let id = TurnId::from(format!("subagent-result:{}", child_turn.as_str()));
        let delivery = store.parent_delivery(&id);
        let fact = store.delegated_fact(&format!("delegation-result:{}", child_turn.as_str()));
        observations.push(json!({"expectedContent":content,"fact":fact,"delivery":delivery,"continuation":store.turn(&id)}));
    }
    print_record(
        "ready_handoff_child_results",
        json!({
            "worker":worker.id, "requesterTurn":worker_turn, "workerTurns":turns,
            "results":observations, "workerReceiptErrorCodes":errors, "host30003":host_30003,
            "codexReadyTool":std::env::var_os("SDABLE_READY_LIVE").is_some(),
            "limits":"Seeded child results, controlled reviewer, explicit Host post-release recheck."
        }),
    );
    assert_eq!(
        turns.len(),
        2,
        "only the historical and Ready-requesting worker Turns"
    );
    assert!(!errors.contains(&30003) && host_30003.is_empty());
    for ((child_turn, _), observation) in results.iter().zip(observations) {
        let fact = store
            .delegated_fact(&format!("delegation-result:{}", child_turn.as_str()))
            .unwrap();
        assert_eq!(fact.target_session_id, worker.id);
        assert!(matches!(
            fact.kind,
            DelegatedFactKind::Result { parent_turn_id, child_turn_id, status: Some(AgentTurnStatus::Completed), .. }
                if &parent_turn_id == worker_turn && &child_turn_id == child_turn
        ));
        assert_eq!(
            observation["delivery"]["content"],
            observation["expectedContent"]
        );
        assert!(observation["delivery"]["claimedByTurnId"].is_null());
        assert!(observation["continuation"].is_null());
    }
}

pub(in super::super) fn dispatch(app: &tauri::AppHandle, root: &Path, node: &Path) {
    prepare_peer(app, root, node, Some(&root.join("review-prompts")));
    let state = app.state::<RegistryState>();
    tauri::async_runtime::block_on(
        crate::commands::agent_model_discovery::refresh_agent_models(
            app.clone(),
            state.clone(),
            ADAPTER.into(),
        ),
    )
    .unwrap();
    let selection = agents::intents::IntentSelection {
        agent: ADAPTER.into(),
        model: "isolated-model".into(),
        reasoning_effort: None,
        service_tier: None,
        managed_execution_permission: Some(agents::AgentPermissionMode::RequestApproval),
        runtime_fingerprint: state
            .agent_metadata
            .lock()
            .unwrap()
            .usable_entry(ADAPTER)
            .unwrap()
            .runtime_fingerprint
            .clone(),
    };
    state
        .agent_intents
        .verified()
        .unwrap()
        .commit(agents::intents::AgentIntentConfiguration {
            content_revision: 1,
            default_selections: vec![selection],
            ..Default::default()
        })
        .unwrap();

    let fixture = Fixture::new(&state, root);
    let project = &fixture.project.id;
    let running = state
        .change
        .authority
        .write_owned(project, |repo| {
            let draft = repo.create_change(
                project,
                CommandId::from("ready-handoff:create".to_owned()),
                CreateChangeInput {
                    title: "Isolated Ready handoff".into(),
                    description: "Exercise the production reviewer dispatch.".into(),
                    destination_ref: Some("main".into()),
                    ..Default::default()
                },
            )?;
            repo.begin_running_with_basis(
                project,
                &draft.id,
                CommandId::from("ready-handoff:start".to_owned()),
                draft.revision,
                AttemptId::from("attempt:ready-handoff".to_owned()),
                draft.workspace.id.unwrap(),
                "main".into(),
                fixture.commit.clone(),
                "contract-only".into(),
                vec![],
            )
        })
        .unwrap();
    let change = &running.id;
    let workspace = state
        .git
        .execute_sync(|git| {
            git.ensure_workspace_at_commit(
                &fixture.project.source_path,
                running.workspace.id.as_ref().unwrap().as_str(),
                &fixture.commit,
                None,
            )
            .map_err(sdable_core::error::ErrorInput::source)
        })
        .unwrap()
        .path
        .canonicalize()
        .unwrap();
    crate::managed_tools::prepare(&state.resource_dir, &workspace).unwrap();
    tauri::async_runtime::block_on(
        crate::commands::workspace_preparation::prepare_attempt_workspace_with_command(
            &state,
            project,
            running.attempt_id.as_ref().unwrap(),
            Some(String::new()),
        ),
    )
    .unwrap();
    let live = std::env::var_os("SDABLE_READY_LIVE").is_some();
    let worker = open_session(&state, &running, "ready-handoff:worker");
    let worker = state
        .sessions
        .with_session_owned(&worker.id, |store| {
            let mut next = store.clone();
            let worker = next
                .bind_intent(&worker.id, AgentTrigger::Run)
                .map_err(ErrorInput::message)?;
            store.persist(next)?;
            Ok(worker)
        })
        .unwrap();
    let historical = start_turn(&state, &worker, "ready-handoff:older-turn");
    let historical_id = historical.turn_id().clone();
    let mut historical = historical;
    settle_worker(&state, &worker, &historical_id);
    historical.mark_terminal_persisted_for_test();
    drop(historical);
    drain(app);

    let mut turn = start_turn(&state, &worker, "ready-handoff:worker-turn");
    let worker_turn = turn.turn_id().clone();
    turn.bind_workspace(&workspace).unwrap();
    crate::commands::work_round::ensure_round_for_session(&state, &running, &worker).unwrap();
    if !live {
        state
            .sessions
            .with_session_owned(&worker.id, |store| {
                let mut next = store.clone();
                next.record_provider_session(
                    &worker.id,
                    "stage-discovery".into(),
                    workspace.to_string_lossy().into_owned(),
                )?;
                store.persist(next)?;
                Ok(())
            })
            .unwrap();
    }
    let results = seed_pending_results(&state, &workspace, &worker, &worker_turn, 2);
    let source = state
        .sessions
        .read_session(&worker.id)
        .unwrap()
        .turn(&worker_turn)
        .unwrap();
    let prepared = crate::commands::work_round::worker_result::WorkerResultSource::for_parent(
        &worker, &source,
    )
    .unwrap();
    assert!(!prepared.handed_off(&state, &worker).unwrap());
    let (_, tools) = assemble(app, &worker, &mut turn);
    let ready = tools
        .tools
        .iter()
        .find(|tool| tool.name.as_str() == agents::SdableTool::SubmitReadyRequest.as_str())
        .unwrap();
    let arguments = json!({
        "requestKey": "ready-handoff",
        "commitMessage": "fix: exercise Ready handoff",
        "workReport": {
            "authorSummary": "Isolated fixture is ready for independent review.",
            "verification": "The Host fixture prepared the material for this transport observation.",
            "unresolvedGaps": "Controlled reviewer; no vendor review verdict."
        }
    });
    let receipt = if live {
        super::live::request_ready(
            &state,
            node,
            &workspace,
            &worker,
            &worker_turn,
            ready,
            arguments,
        )
    } else {
        let result = agents::with_tool_invocation(
            Some(probe_invocation(&worker, "ready-handoff:submit")),
            || (ready.handler)(arguments),
        )
        .unwrap();
        assert!(!result.is_error, "{}", result.message);
        result.data.unwrap()
    };
    assert_eq!(receipt["status"], "working");
    assert_eq!(receipt["requesterTurnId"], worker_turn.as_str());
    let request = receipt["requestId"].as_str().unwrap();
    let objective = receipt["executionId"].as_str().unwrap();
    let count_reviews = || {
        evidence(&state, project, change)
            .reviews_for_change(project, change)
            .len()
    };
    let wake = || {
        crate::commands::observe_work_round_release(
            app.clone(),
            worker.id.clone(),
            worker_turn.clone(),
        )
    };
    wake();
    drain(app);
    assert_eq!(count_reviews(), 0, "reviewer while worker Turn was running");

    let terminal = settle_worker(&state, &worker, &worker_turn);
    turn.mark_terminal_persisted_for_test();
    let goal = crate::commands::work_round::own_goal_settlement(app, worker_turn.clone()).unwrap();
    assert!(state.sessions.has_active_turn(worker.id.as_str()));
    let scoped = state
        .change
        .authority
        .read_owned(project, |repo| {
            repo.read_session_scope(
                project,
                &SessionReadScope::ReviewAdmission {
                    command: format!("{request}:evidence-review"),
                    requester: worker.id.clone(),
                    turn: worker_turn.clone(),
                },
            )
        })
        .unwrap();
    assert_eq!(scoped.turn(&worker_turn).as_ref(), Some(&terminal));
    assert!(scoped.turn(&historical_id).is_none());
    assert_eq!(scoped.row_counts().turns, 1);
    wake();
    drain(app);
    assert_eq!(count_reviews(), 0, "reviewer before Host release");
    assert_eq!(prompt_count(root), 0);

    let events = std::sync::Arc::new((
        std::sync::Mutex::new(Vec::<Value>::new()),
        std::sync::Condvar::new(),
    ));
    let listener = app.listen("sdable-projection-invalidated", {
        let events = events.clone();
        let change = change.clone();
        move |event| {
            let payload: Value = serde_json::from_str(event.payload()).unwrap();
            if payload["resourceId"] == change.as_str() {
                events.0.lock().unwrap().push(payload);
                events.1.notify_all();
            }
        }
    });
    drop(turn);
    {
        let family = state.sessions.read_family(&worker.id).unwrap();
        for (child_turn, _) in &results {
            let id = TurnId::from(format!("subagent-result:{}", child_turn.as_str()));
            let source = family
                .delegated_parent_continuation(&worker.id, &id)
                .expect("the child result must reach the Host WorkRound eligibility check");
            assert_eq!(source.id, worker_turn);
        }
        result_registration::after_ready(
            app,
            &state,
            &worker,
            &source,
            &TurnId::from(format!("subagent-result:{}", results[0].0.as_str())),
            prepared,
        );
        crate::commands::subagents::resume_pending_parent_deliveries(
            app,
            &worker.id,
            OutputLocale::EnUs,
        )
        .unwrap();
    }
    let deadline = Instant::now() + Duration::from_secs(20);
    while prompt_count(root) == 0 {
        let request = state
            .change
            .authority
            .read_owned(project, |repo| {
                Ok(repo.ready_request_for_change(project, change, request)?)
            })
            .unwrap()
            .unwrap();
        assert_eq!(request.status, SubmissionStatus::Working, "{request:?}");
        assert!(
            Instant::now() < deadline,
            "Host did not dispatch the reviewer"
        );
        std::thread::sleep(Duration::from_millis(25));
    }
    let original = state
        .change
        .action_receipts(project, &objective.to_owned().into())
        .unwrap();
    assert_eq!(
        original
            .execution(&objective.to_owned().into())
            .unwrap()
            .status,
        sdable_core::action::ActionStatus::Active,
        "Review must not wait for the audit receipt"
    );
    let settled = state
        .change
        .settle_implementation_turn(objective, &terminal)
        .unwrap();
    assert_eq!(settled.status, sdable_core::action::ActionStatus::Completed);
    goal.finish(app.clone(), worker.id.clone());
    for _ in 0..2 {
        wake();
        assert!(
            tauri::async_runtime::block_on(crate::commands::work_round::playback::play(
                app,
                project.clone(),
                change.clone(),
            ))
            .unwrap()
            .playing
        );
    }
    let reviewed = evidence(&state, project, change);
    let reviewer = reviewed
        .review_for_ready_request(request)
        .unwrap()
        .session_id
        .clone();
    assert_eq!(count_reviews(), 1);
    assert_eq!(prompt_count(root), 1);
    {
        crate::commands::subagents::resume_pending_parent_deliveries(
            app,
            &worker.id,
            OutputLocale::EnUs,
        )
        .unwrap();
        observe_released_results(app, &state, &worker, &worker_turn, &results);
        assert_eq!(count_reviews(), 1);
        assert_eq!(prompt_count(root), 1);
    }
    let round = state
        .change
        .authority
        .read_owned(project, |repo| repo.current_work_round(project, change))
        .unwrap()
        .unwrap();
    let owner = crate::control_plane::task_supervisor::supervisor(app).unwrap();
    let (observed, wait) = events
        .1
        .wait_timeout_while(events.0.lock().unwrap(), Duration::from_secs(5), |events| {
            !(events.iter().any(|event| {
                event["workRoundHistory"]["boundSessionId"] == reviewer.as_str()
                    && event["workRoundHistory"]["roundIds"] == json!([round.round_id])
            }) && events.iter().any(|event| {
                let summary = &event["workRoundSummary"]["summary"];
                summary["round"]["roundId"] == round.round_id
                    && summary["round"]["role"] == "reviewer"
                    && summary["latestSessionId"] == reviewer.as_str()
            }))
        })
        .unwrap();
    drop(observed);
    assert!(!wait.timed_out(), "missing reviewer binding projections");
    owner.poll();
    app.unlisten(listener);
    let review_turn = TurnId::from(format!("{request}:evidence-review:turn"));
    let sessions = state.sessions.read_session(&reviewer).unwrap();
    assert_eq!(sessions.turns_for_session(&reviewer).len(), 1);
    assert!(!sessions.turn(&review_turn).unwrap().status.is_terminal());
    let checkpoint = Handoff {
        change: change.clone(),
        worker: worker.id,
        worker_turn,
        request: request.into(),
        reviewer,
        review_turn,
    };
    fs::write(
        root.join("handoff.json"),
        serde_json::to_vec(&checkpoint).unwrap(),
    )
    .unwrap();
    print_record(
        "ready_handoff_release",
        json!({"promptsBeforeRelease":0,"promptsAfterRelease":1,"exactWorkerTurnRows":1,"interruptedWhileReviewInFlight":true,"reviewBeforeReceiptSettlement":true}),
    );
    std::process::exit(0);
}

pub(in super::super) fn reopen(app: &tauri::AppHandle, root: &Path, _node: &Path) {
    crate::control_plane::task_supervisor::install(app);
    let state = app.state::<RegistryState>();
    let handoff: Handoff =
        serde_json::from_slice(&fs::read(root.join("handoff.json")).unwrap()).unwrap();
    let project = state.registry.lock().unwrap().projects()[0].clone();
    let lifecycle = crate::control_plane::project_handle::ProjectLifecycle::preparing();
    lifecycle.set("Activating");
    let opened = crate::project_data::open(&project).unwrap();
    crate::project_data::activate_after_preparation(&state, &project, &lifecycle, opened).unwrap();
    lifecycle.set("Active");
    let control = state
        .change
        .authority
        .read_owned(&project.id, |repo| {
            repo.read_workflow_control(&project.id, &handoff.change)
        })
        .unwrap()
        .unwrap();
    assert!(!control.playing);
    assert_eq!(control.reason.as_deref(), Some("hostRestart"));
    for _ in 0..2 {
        crate::commands::observe_work_round_release(
            app.clone(),
            handoff.worker.clone(),
            handoff.worker_turn.clone(),
        );
    }
    drain(app);
    let request = state
        .change
        .authority
        .read_owned(&project.id, |repo| {
            Ok(repo.ready_request_for_change(&project.id, &handoff.change, &handoff.request)?)
        })
        .unwrap()
        .unwrap();
    assert_eq!(request.status, SubmissionStatus::Working);
    let reviews = evidence(&state, &project.id, &handoff.change)
        .reviews_for_change(&project.id, &handoff.change);
    assert_eq!(reviews.len(), 1);
    assert_eq!(reviews[0].session_id, handoff.reviewer);
    let sessions = state.sessions.read_session(&handoff.reviewer).unwrap();
    assert_eq!(sessions.turns_for_session(&handoff.reviewer).len(), 1);
    assert!(
        sessions
            .turn(&handoff.review_turn)
            .unwrap()
            .status
            .is_terminal()
    );
    assert_eq!(prompt_count(root), 1);
    print_record(
        "ready_handoff_restart",
        json!({"hostRestartPaused":true,"originalRequestPreserved":true,"originalReviewerPreserved":true,"reviewerTurns":1,"totalPrompts":1}),
    );
    if std::env::var_os("SDABLE_READY_LIVE").is_none() {
        session_reuse::observe(app, root, &state, &handoff);
    }
}
