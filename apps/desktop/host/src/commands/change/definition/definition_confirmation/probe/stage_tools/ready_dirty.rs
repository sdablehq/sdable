use super::super::*;
use super::{assemble, open_session, probe_invocation, start_turn};
use sdable_core::authority::{AttemptId, CommandId, CreateChangeInput, Stage};

pub(super) fn run(app: &tauri::AppHandle, root: &Path) {
    let state = app.state::<RegistryState>();
    let root = root.join("ready-dirty");
    fs::create_dir_all(&root).unwrap();
    let fixture = Fixture::new(&state, &root);
    let draft = state
        .change
        .authority
        .write_owned(&fixture.project.id, |authority| {
            authority
                .create_change(
                    &fixture.project.id,
                    CommandId::from("ready-dirty:create".to_owned()),
                    CreateChangeInput {
                        title: "Ready dirty workspace".into(),
                        description:
                            "Observe the production Ready tool on untracked workspace content."
                                .into(),
                        destination_ref: Some("main".into()),
                        ..Default::default()
                    },
                )
                .map_err(sdable_core::error::ErrorInput::from)
        })
        .unwrap();
    let running = state
        .change
        .authority
        .write_owned(&fixture.project.id, |authority| {
            authority.begin_running_with_basis(
                &fixture.project.id,
                &draft.id,
                CommandId::from("ready-dirty:running".to_owned()),
                draft.revision,
                AttemptId::from("attempt:ready-dirty".to_owned()),
                draft.workspace.id.clone().unwrap(),
                "main".into(),
                fixture.commit.clone(),
                "contract-only".into(),
                vec![],
            )
        })
        .unwrap();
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
    let session = open_session(&state, &running, "ready-dirty-session");
    let mut turn = start_turn(&state, &session, "ready-dirty-turn");
    turn.bind_workspace(&workspace).unwrap();
    crate::commands::work_round::ensure_round_for_session(&state, &running, &session).unwrap();
    let (stage, tools) = assemble(app, &session, &mut turn);
    assert_eq!(stage, Some(Stage::Running));

    fs::write(
        fixture.project.source_path.join("destination-advanced.txt"),
        "advanced\n",
    )
    .unwrap();
    git(&fixture.project.source_path, &["add", "."]);
    git(
        &fixture.project.source_path,
        &["commit", "-m", "advance destination"],
    );
    for index in 0..6 {
        let directory = workspace.join(format!("openspec/changes/repro-dirty-{index}"));
        fs::create_dir_all(&directory).unwrap();
        fs::write(
            directory.join("proposal.md"),
            format!("# repro dirty {index}\n"),
        )
        .unwrap();
    }
    let head_before = git(&workspace, &["rev-parse", "HEAD"]);
    let status_before = git(
        &workspace,
        &["status", "--porcelain=v1", "--untracked-files=all"],
    );
    assert_eq!(status_before.lines().count(), 6);

    let submit_request = tools
        .tools
        .iter()
        .find(|tool| tool.name.as_str() == agents::SdableTool::SubmitReadyRequest.as_str())
        .expect("Ready submission tool");
    let read_receipt = tools
        .tools
        .iter()
        .find(|tool| tool.name.as_str() == agents::SdableTool::ReadReadyReceipt.as_str())
        .expect("Ready receipt tool");
    let report = json!({
        "authorSummary": "Observe Ready synchronization with untracked workspace material.",
        "verification": "Run the production Ready tool handler against a real Git workspace.",
        "unresolvedGaps": "Controlled Git fixture without a live Provider or native window.",
    });
    let submit = |key: &str, message: &str| {
        agents::with_tool_invocation(
            Some(probe_invocation(&session, "ready-dirty-submit")),
            || {
                (submit_request.handler)(json!({
                    "requestKey": key,
                    "commitMessage": message, "workReport": report,
                }))
            },
        )
        .unwrap()
    };
    let query = |key: &str, objective: &str| {
        agents::with_tool_invocation(
            Some(probe_invocation(&session, "ready-dirty-status")),
            || {
                (read_receipt.handler)(json!({
                    "requestKey": key, "objectiveExecutionId": objective,
                }))
            },
        )
        .unwrap()
    };
    let key = "ready-dirty-1";
    let message =
        "feat(ready): observe dirty workspace\n\n- Keep the actual workspace material untouched.\n";
    let submitted = submit(key, message);
    assert!(!submitted.is_error, "{}", submitted.message);
    let result = submitted.data.as_ref().expect("preparation result data");
    assert_eq!(result["status"], "continue");
    assert_eq!(result["reason"], "workspaceDirty");
    assert_eq!(result["kind"], "workspaceDirty");
    assert_eq!(result["untrackedCount"], 6);
    assert_eq!(
        result["workspace"].as_str().unwrap(),
        workspace.to_string_lossy().as_ref()
    );
    assert!(result.get("failure").is_none());
    assert!(result.get("errorId").is_none());
    let instruction = result["instruction"].as_str().unwrap();
    assert!(instruction.contains("did not commit, stage, clean or reset"));
    let objective = crate::commands::implement_change_execution::ensure_implementation_receipt(
        app,
        &session,
        "Read fixture objective",
    )
    .unwrap()
    .id;
    assert!(query(key, objective.as_str()).is_error);

    assert_eq!(git(&workspace, &["rev-parse", "HEAD"]), head_before);
    assert_eq!(
        git(
            &workspace,
            &["status", "--porcelain=v1", "--untracked-files=all"],
        ),
        status_before
    );
    for index in 0..6 {
        assert!(
            workspace
                .join(format!("openspec/changes/repro-dirty-{index}/proposal.md"))
                .is_file()
        );
    }
    for index in 0..6 {
        fs::remove_dir_all(workspace.join(format!("openspec/changes/repro-dirty-{index}")))
            .unwrap();
    }
    let synchronized = submit(key, message);
    assert!(!synchronized.is_error, "{}", synchronized.message);
    assert_eq!(synchronized.data.as_ref().unwrap()["status"], "continue");
    assert!(query(key, objective.as_str()).is_error);

    let admitted = submit(key, message);
    assert!(!admitted.is_error, "{}", admitted.message);
    let receipt = admitted.data.as_ref().unwrap();
    assert_eq!(receipt["status"], "working");
    assert_eq!(submit(key, message).data.as_ref(), Some(receipt));
    assert!(submit("different-key", message).is_error);
    assert!(submit(key, "fix: changed payload").is_error);
    assert_eq!(query(key, objective.as_str()).data.as_ref(), Some(receipt));
    let round =
        crate::commands::work_round::current_worker(&state, &fixture.project.id, &running.id)
            .unwrap()
            .unwrap();
    assert!(round.submission_id.is_some());
    assert!(round.review_session_id.is_none());
    assert!(state.sessions.has_active_turn(session.id.as_str()));
    use sdable_core::work_round::{WorkRoundOutcome, WorkflowControl};

    crate::control_plane::task_supervisor::install(app);
    state
        .change
        .authority
        .write_owned(&fixture.project.id, |repository| {
            repository.save_workflow_control(
                &fixture.project.id,
                &WorkflowControl::paused(running.id.clone(), "humanPaused", 1),
            )
        })
        .unwrap();
    let persisted = || {
        state
            .change
            .action_snapshot(
                &fixture.project.id,
                &crate::control_plane::change::ActionReadScope::Change(running.id.clone()),
            )
            .unwrap()
            .submission(&objective, key)
            .unwrap()
    };
    let worker_turn = turn.turn_id().clone();
    turn.mark_unknown("controlled lost worker transport".into())
        .unwrap();
    assert!(
        !state
            .sessions
            .preview_turn_settled(&fixture.project.id, &session.id, &worker_turn)
            .unwrap()
    );
    assert_eq!(
        persisted().status,
        sdable_core::work_round::SubmissionStatus::Working
    );
    drop(turn);
    assert!(
        state
            .sessions
            .preview_turn_settled(&fixture.project.id, &session.id, &worker_turn)
            .unwrap()
    );
    crate::commands::observe_work_round_release(app.clone(), session.id.clone(), worker_turn);
    assert_eq!(
        persisted().status,
        sdable_core::work_round::SubmissionStatus::Working
    );

    fs::rename(&workspace, root.join("unavailable-workspace")).unwrap();
    tauri::async_runtime::block_on(
        crate::commands::work_round::playback::set_work_round_control(
            app.clone(),
            fixture.project.id.as_str().into(),
            running.id.as_str().into(),
            true,
            "ready-dirty:play-next-worker".into(),
        ),
    )
    .unwrap();
    let wait_until = std::time::Instant::now() + std::time::Duration::from_secs(15);
    loop {
        let (rounds, failure) = state
            .change
            .authority
            .read_owned(&fixture.project.id, |repository| {
                Ok((
                    repository.round_store(&fixture.project.id, &running.id)?,
                    repository.read_workflow_control(&fixture.project.id, &running.id)?,
                ))
            })
            .unwrap();
        if failure
            .as_ref()
            .and_then(|control| control.reason.as_deref())
            == Some("readyCommandFailed")
        {
            assert_eq!(rounds.rounds.len(), 1);
            assert_eq!(
                rounds.rounds.get(&round.round_id).unwrap().outcome,
                Some(WorkRoundOutcome::Failed)
            );
            break;
        }
        assert!(
            std::time::Instant::now() < wait_until,
            "Ready owner did not settle the failed Review preparation"
        );
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert_eq!(
        persisted().status,
        sdable_core::work_round::SubmissionStatus::Failed
    );
    print_record(
        "ready_dirty_submit_status",
        json!({
            "preflightStatus": result["status"],
            "reason": result["reason"],
            "kind": result["kind"],
            "untrackedCount": result["untrackedCount"],
            "workspace": result["workspace"],
            "observedAtMs": result["observedAtMs"],
            "observationBasis": result["observationBasis"],
            "instruction": instruction,
            "objectiveExecutionId": objective,
            "errorIdPresent": result.get("errorId").is_some(),
            "workspaceHeadUnchangedByDirtyPreflight": true,
            "untrackedMaterialsPreservedByDirtyPreflight": 6,
            "preflightPersistedReceipt": false,
            "receiptStatus": receipt["status"],
            "duplicateReceiptUnchanged": true,
            "reviewStartedWhileWorkerLive": false,
            "requestSurvivedUnknownWorkerAndPause": true,
            "failedReviewPreparationClosedOriginalRound": true,
            "limits": "Real Host tool handler and real Git linked worktree; no live Provider, MCP wire, native window or Human-visible Ready review.",
        }),
    );
}
