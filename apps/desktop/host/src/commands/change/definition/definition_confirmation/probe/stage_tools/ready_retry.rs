use super::*;
use sdable_core::work_round::{WorkReport, WorkflowControl};

const MESSAGE: &str =
    "fix(ready): 保留轮次归属\n\n核对原始回执。\n\nBREAKING CHANGE: 不允许 worker 自行换轮。\n";

pub(super) fn run(app: &tauri::AppHandle, root: &Path) {
    for mode in [
        "failed",
        "reviewContinue",
        "pausedReviewContinue",
        "working",
        "syncContinue",
    ] {
        run_case(app, root, mode);
    }
}

fn run_case(app: &tauri::AppHandle, root: &Path, mode: &str) {
    let state = app.state::<RegistryState>();
    let directory = root.join(mode);
    fs::create_dir(&directory).unwrap();
    let fixture = Fixture::new(&state, &directory);
    let change = super::super::work_round_start::running_with_preparation(
        &state, &fixture, mode, None, true,
    );
    let workspace = state
        .git
        .execute_sync(|git| {
            git.ensure_workspace_at_commit(
                &fixture.project.source_path,
                change.workspace.id.as_ref().unwrap().as_str(),
                &fixture.commit,
                None,
            )
            .map_err(sdable_core::error::ErrorInput::source)
        })
        .unwrap()
        .path;
    let worker = open_session(&state, &change, &format!("{mode}:session"));
    let turn = start_turn(&state, &worker, &format!("{mode}:turn"));
    turn.bind_workspace(&workspace).unwrap();
    crate::commands::work_round::ensure_round_for_session(&state, &change, &worker).unwrap();
    let execution = crate::commands::implement_change_execution::ensure_implementation_receipt(
        app,
        &worker,
        "Ready retry boundary probe",
    )
    .unwrap();
    let report = WorkReport {
        author_summary: "观察真实 Ready handler 的新键与原轮次边界。".into(),
        verification: "活动 Turn、真实 Repository、原回执和轮次回读。".into(),
        unresolved_gaps: "起始 Review/失败为夹具，无真实模型、原生窗口或进程重启。".into(),
    };
    state
        .change
        .authority
        .write_owned(&change.project_id, |repo| {
            repo.save_workflow_control(
                &change.project_id,
                &if mode == "pausedReviewContinue" {
                    WorkflowControl::paused(change.id.clone(), "humanPaused", 5)
                } else {
                    WorkflowControl::playing(change.id.clone(), 5)
                },
            )?;
            if mode != "syncContinue" {
                repo.submit_ready_request(
                    &change.project_id,
                    &execution.id,
                    "original",
                    &worker.id,
                    turn.turn_id(),
                    MESSAGE,
                    &report,
                    6,
                )?;
                if mode != "working" {
                    repo.settle_ready_request(
                        &change.project_id,
                        &execution.id,
                        "original",
                        if mode == "failed" {
                            Err(sdable_core::error::ErrorScope::named("agentToolFailed")
                                .message("fixture transport failure")
                                .into())
                        } else {
                            Ok(json!({"status":"continue","reason":"codebaseReview"}))
                        },
                        7,
                    )?;
                }
            }
            Ok(())
        })
        .unwrap();
    fs::write(
        fixture.project.source_path.join("destination.txt"),
        "advanced\n",
    )
    .unwrap();
    git(&fixture.project.source_path, &["add", "destination.txt"]);
    git(
        &fixture.project.source_path,
        &["commit", "-m", "test: advance destination"],
    );
    fs::write(workspace.join("untracked-proof.txt"), "保留现场\n").unwrap();
    let call = |operation: &str, key: &str| {
        let arguments = if operation == "status" {
            json!({"operation":operation,"requestKey":key,"objectiveExecutionId":execution.id})
        } else {
            json!({"operation":operation,"requestKey":key,"commitMessage":MESSAGE,"workReport":report})
        };
        agents::with_tool_invocation(
            Some(probe_invocation(
                &worker,
                &format!("{mode}:{operation}:{key}"),
            )),
            || {
                crate::commands::ready_request::handle(
                    app,
                    &worker,
                    turn.turn_id(),
                    Some(execution.id.as_str()),
                    OutputLocale::ZhCn,
                    operation,
                    arguments,
                )
            },
        )
    };
    let read =
        || {
            state.change.authority.read_owned(&change.project_id, |repo| {
        let rounds = repo.rounds_for_change(&change.project_id, &change.id)?;
        let actions = repo.actions_for_change(&change.project_id, &change.id)?;
        Ok(json!({"rounds":rounds,"submissions":actions.submissions_for_change(&change.id),
            "control":repo.read_workflow_control(&change.project_id, &change.id)?}))
    }).unwrap()
        };
    let pause_fixture = || {
        state
            .change
            .authority
            .write_owned(&change.project_id, |repo| {
                repo.save_workflow_control(
                    &change.project_id,
                    &WorkflowControl::paused(change.id.clone(), "humanPaused", 11),
                )
            })
            .unwrap();
    };
    let before_sync = read();
    if mode == "syncContinue" {
        let result = call("submit", "original").unwrap();
        assert_eq!(result["reason"], "workspaceDirty");
        assert_eq!(result["status"], "continue");
        let after_sync = read();
        assert_eq!(
            before_sync, after_sync,
            "preflight continue must not admit a submission or change its round"
        );
        let retry = call("submit", "new-key").unwrap();
        assert_eq!(retry["reason"], "workspaceDirty");
        assert_eq!(retry["status"], "continue");
        assert_eq!(before_sync, read());
        print_record(
            "同步准备continue不受理轮次",
            json!({"before":before_sync,"after":after_sync,"response":result,"newKeyResponse":retry,
            "realGit":true,"submissionAdmitted":false,"realAgent":false}),
        );
        pause_fixture();
        return;
    }

    let before = read();
    let old = call("status", "original").unwrap();
    assert_eq!(call("submit", "original").unwrap(), old);
    let next = call("submit", "new-key");
    let after = read();
    print_record(
        "Ready新键不得换轮",
        json!({"mode":mode,"before":before,"after":after,
        "newKey":next.as_ref().map_err(|e| format!("{e:?}")),"original":old,
        "realHostHandler":true,"activeRegisteredTurn":true,"fixturePriorResult":mode!="syncContinue",
        "realAgent":false,"formalReviewer":false,"nativeWindow":false,"processRestart":false}),
    );
    assert!(
        next.is_err(),
        "new key must be rejected while the accepted round owns its submission"
    );
    assert_eq!(
        before, after,
        "rejected key must not mutate rounds, submissions or control"
    );
    assert_eq!(call("status", "original").unwrap(), old);
    assert_eq!(
        git(&workspace, &["status", "--porcelain"]),
        "?? untracked-proof.txt"
    );
    if mode != "working" {
        state
            .change
            .authority
            .write_owned(&change.project_id, |repo| {
                let round = repo
                    .round_store(&change.project_id, &change.id)?
                    .active_round(&change.id, change.attempt_id.as_ref().unwrap())
                    .unwrap()
                    .clone();
                repo.close_work_round(
                    &change.project_id,
                    &change.id,
                    &round.round_id,
                    sdable_core::work_round::WorkRoundOutcome::Failed,
                    10,
                )?;
                Ok(())
            })
            .unwrap();
        let closed = read();
        assert_eq!(call("submit", "original").unwrap(), old);
        assert!(call("submit", "after-close").is_err());
        assert_eq!(closed, read());
        print_record(
            "历史原键只读回执",
            json!({"mode":mode,"closed":closed,"response":old,
            "ownerClosureFixture":true,"realAgent":false,"coordinatorHandoffExecuted":false}),
        );
    }
    pause_fixture();
}
