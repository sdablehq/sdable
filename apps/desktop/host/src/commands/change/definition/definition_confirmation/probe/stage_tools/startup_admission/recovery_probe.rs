use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};

static AGENT_ADMISSIONS: AtomicUsize = AtomicUsize::new(0);

pub(super) fn resume_without_effects(app: &tauri::AppHandle, fixture: &Fixture) {
    let state = app.state::<RegistryState>();
    let change = stopped_change(&state, fixture, "resume-no-effects");
    tauri::async_runtime::block_on(async {
        let input = match crate::commands::startup_execution::capture(
            &state,
            &fixture.project.id,
            change.id.as_str(),
        )
        .await
        .unwrap()
        {
            crate::commands::startup_execution::StartupOutcome::Started(input) => input,
            _ => panic!("unexpected missing component"),
        };
        let owner = crate::commands::startup_execution::begin(
            &state,
            &fixture.project.id,
            change.id.as_str(),
            ActionKey::ResumeChange,
            &input,
            "resume-no-effects",
            json!({"expectedRevision":change.revision,"outputLocale":"en-US"}),
        )
        .await
        .unwrap();
        let failed: Result<(), _> = owner
            .execute_async(
                |owner| {
                    Box::pin(async move {
                        owner
                            .step_async("preflight", async {
                                Err(sdable_core::error::ErrorScope::named("changeStartupFailed")
                                    .message("qualification failed before effects"))
                            })
                            .await
                    })
                },
                |_| (None, None),
            )
            .await;
        assert!(failed.is_err());
        let original = action(&state, fixture, &change, ActionKey::ResumeChange);
        let unknown = state
            .change
            .authority
            .write_owned(&fixture.project.id, |authority| {
                authority
                    .update_action(
                        &fixture.project.id,
                        &original.id,
                        Some(original.revision),
                        crate::control_plane::now_ms().unwrap(),
                        |action| {
                            let step = action
                                .steps
                                .iter_mut()
                                .find(|step| step.key == "managedTools")
                                .unwrap();
                            step.status = ActionStepStatus::Failed;
                            step.started_at_ms = Some(1);
                            Ok(())
                        },
                    )
                    .map_err(sdable_core::error::ErrorInput::from)
            })
            .unwrap();
        assert!(
            crate::commands::startup_execution::settle_for_probe(
                app,
                &fixture.project.id,
                &change.id,
                agent_stub
            )
            .await
            .is_err()
        );
        assert_eq!(
            action(&state, fixture, &change, ActionKey::ResumeChange),
            unknown
        );
        {
            state
                .change
                .authority
                .write_owned(&fixture.project.id, |authority| {
                    authority
                        .update_action(
                            &fixture.project.id,
                            &unknown.id,
                            Some(unknown.revision),
                            crate::control_plane::now_ms().unwrap(),
                            |action| {
                                *action
                                    .steps
                                    .iter_mut()
                                    .find(|step| step.key == "managedTools")
                                    .unwrap() = original
                                    .steps
                                    .iter()
                                    .find(|step| step.key == "managedTools")
                                    .unwrap()
                                    .clone();
                                Ok(())
                            },
                        )
                        .map_err(sdable_core::error::ErrorInput::from)
                })
                .unwrap();
        }
        let original = action(&state, fixture, &change, ActionKey::ResumeChange);
        assert!(
            crate::commands::startup_execution::settle_for_probe(
                app,
                &fixture.project.id,
                &change.id,
                agent_stub
            )
            .await
            .is_err()
        );
        let settled = action(&state, fixture, &change, ActionKey::ResumeChange);
        assert_eq!(settled.id, original.id);
        assert_eq!(settled.status, sdable_core::action::ActionStatus::Cancelled);
        assert_eq!(settled.steps[0], original.steps[0]);
        assert!(
            sdable_core::action::startup::unfinished_plan(
                &[settled],
                &fixture.project.id,
                &change.id
            )
            .unwrap()
            .is_none()
        );
        println!(
            "{{\"observation\":\"resume_no_effects_recovery\",\"value\":{{\"unknownRetained\":true,\"originalSafelySettled\":true}}}}"
        );
    });
}

fn agent_stub<'a>(
    app: &'a tauri::AppHandle,
    context: &'a mut sdable_core::change_context::ChangeContext<
        sdable_core::change_context::RunAction,
    >,
    running: &'a ChangeRecord,
    _locale: OutputLocale,
    scene: &'a str,
    _startup_owner: &'a std::sync::Arc<crate::commands::command_support::ProjectExecutionStartGuard>,
) -> std::pin::Pin<
    Box<
        dyn std::future::Future<
                Output = Result<
                    crate::control_plane::managed_execution::StepResult<
                        sdable_core::session::SessionId,
                    >,
                    sdable_core::error::ErrorInput,
                >,
            > + Send
            + 'a,
    >,
> {
    Box::pin(async move {
        AGENT_ADMISSIONS.fetch_add(1, Ordering::SeqCst);
        let state = app.state::<RegistryState>();
        let command = context.meta.command_id.clone();
        let session =
            super::super::open_session(&state, running, &format!("{command}:open-session"));
        crate::commands::implement_change_execution::begin_implement_change_execution(
            app, running, &session, scene,
        )?;
        let mut sessions = state.sessions.lock(&running.project_id)?;
        let mut next = sessions.clone();
        next.begin_turn(
            format!("turn:{command}:session-turn").into(),
            &session.id,
            "isolated-model".into(),
            None,
            None,
            Some("requestApproval".into()),
            format!("input:{command}"),
            format!("assistant:{command}"),
            1,
        )?;
        sessions.persist(next)?;
        Ok(crate::control_plane::managed_execution::StepResult::Completed(session.id))
    })
}

pub(super) fn running_recovery(app: &tauri::AppHandle, fixture: &Fixture) {
    let state = app.state::<RegistryState>();
    let draft = draft(&state, fixture, "startup-recovery-running");
    let command = "startup-recovery-original";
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
    let fingerprint = sdable_core::principle::basis_fingerprint(
        &sdable_core::openspec::OpenSpecCatalog::read_baseline(&workspace.path)
            .unwrap()
            .physical_fingerprint(),
        &[],
    );
    let running = state
        .change
        .authority
        .write_owned(&fixture.project.id, |authority| {
            authority
                .begin_running_with_basis(
                    &fixture.project.id,
                    &draft.id,
                    format!("{command}:start").into(),
                    draft.revision,
                    format!("attempt:{command}").into(),
                    draft.workspace.id.clone().unwrap(),
                    "main".into(),
                    fixture.commit.clone(),
                    fingerprint,
                    vec![],
                )
                .map_err(sdable_core::error::ErrorInput::from)
        })
        .unwrap();
    crate::managed_tools::prepare(&state.resource_dir, &workspace.path).unwrap();
    tauri::async_runtime::block_on(async {
        let input = match crate::commands::startup_execution::capture(
            &state,
            &fixture.project.id,
            running.id.as_str(),
        )
        .await
        .unwrap()
        {
            crate::commands::startup_execution::StartupOutcome::Started(input) => input,
            _ => panic!("empty graph unexpectedly unready"),
        };
        let owner = crate::commands::startup_execution::begin(
            &state, &fixture.project.id, running.id.as_str(), ActionKey::ApproveAndRun, &input, command,
            json!({"expectedRevision":draft.revision,"expectedCommit":fixture.commit,"outputLocale":"en-US"}),
        ).await.unwrap();
        let attempt = running.attempt_id.clone().unwrap();
        let work_state = &*state;
        let interrupted: Result<(), _> = owner.execute_async(|owner| Box::pin(async move {
            owner.step_async("preflight", async { Ok(()) }).await?;
            owner.step_async("managedTools", async { Ok(()) }).await?;
            owner.step_async("workspacePreparation", async {
                crate::commands::workspace_preparation::prepare_attempt_workspace_with_command(work_state, &fixture.project.id, &attempt, Some(String::new())).await
                    .map_err(|error| sdable_core::error::ErrorScope::named("changeStartupFailed").capture(error))
            }).await?;
            Err(sdable_core::error::ErrorScope::named("changeStartupFailed").message("isolated interruption before runtime"))
        }), |_| (None, None)).await;
        assert!(interrupted.is_err());
        let changed_spec = workspace.path.join("openspec/specs/recovery-fixture");
        std::fs::create_dir_all(&changed_spec).unwrap();
        std::fs::write(changed_spec.join("spec.md"), "# Changed after admission\n").unwrap();
        let previous_command = state
            .runtime
            .snapshot(&fixture.project.id)
            .unwrap()
            .workspace_command(&fixture.project.id);
        state
            .runtime
            .update_store(&fixture.project.id, |store| {
                store
                    .set_workspace_command(fixture.project.id.clone(), "exit 91".into())
                    .map_err(sdable_core::error::ErrorInput::message)
            })
            .unwrap();
        let original = action(&state, fixture, &running, ActionKey::ApproveAndRun);
        assert_eq!(
            original
                .steps
                .iter()
                .find(|step| step.key == "runtimeRecovery")
                .unwrap()
                .status,
            ActionStepStatus::Pending
        );
        let prior = AGENT_ADMISSIONS.load(Ordering::SeqCst);
        crate::commands::startup_execution::settle_for_probe(
            app,
            &fixture.project.id,
            &running.id,
            agent_stub,
        )
        .await
        .unwrap();
        assert_eq!(AGENT_ADMISSIONS.load(Ordering::SeqCst), prior + 1);
        let saved = action(&state, fixture, &running, ActionKey::ApproveAndRun);
        assert_eq!(saved.id, original.id);
        assert_eq!(saved.source_command_id.as_deref(), Some(command));
        assert_eq!(saved.status, sdable_core::action::ActionStatus::Completed);
        assert_eq!(count(&state, fixture, &running), 1);
        let turn = state
            .sessions
            .lock(&fixture.project.id)
            .unwrap()
            .turn(&format!("turn:{command}:session-turn").into())
            .unwrap();
        assert_eq!(
            saved.result_summary.as_ref().unwrap()["startupResult"]["sessionId"],
            turn.session_id.as_str()
        );
        state
            .change
            .authority
            .write_owned(&fixture.project.id, |authority| {
                authority
                    .update_action(
                        &fixture.project.id,
                        &saved.id,
                        Some(saved.revision),
                        crate::control_plane::now_ms().unwrap(),
                        |action| {
                            action.status = sdable_core::action::ActionStatus::Failed;
                            action.error_code = original.error_code;
                            action.result_summary = original.result_summary.clone();
                            let step = action
                                .steps
                                .iter_mut()
                                .find(|step| step.key == "agentStartup")
                                .unwrap();
                            step.status = ActionStepStatus::Failed;
                            Ok(())
                        },
                    )
                    .map_err(sdable_core::error::ErrorInput::from)
            })
            .unwrap();
        crate::commands::startup_execution::settle_for_probe(
            app,
            &fixture.project.id,
            &running.id,
            agent_stub,
        )
        .await
        .unwrap();
        assert_eq!(AGENT_ADMISSIONS.load(Ordering::SeqCst), prior + 1);
        assert_eq!(count(&state, fixture, &running), 1);
        assert_eq!(
            action(&state, fixture, &running, ActionKey::ApproveAndRun).status,
            sdable_core::action::ActionStatus::Completed
        );
        let mut sessions = state.sessions.lock(&fixture.project.id).unwrap();
        let mut next = sessions.clone();
        next.finish_turn_unknown(&turn.id, "isolated unknown outcome".into(), 2)
            .unwrap();
        sessions.persist(next).unwrap();
        drop(sessions);
        let latest = action(&state, fixture, &running, ActionKey::ApproveAndRun);
        state
            .change
            .authority
            .write_owned(&fixture.project.id, |authority| {
                authority
                    .update_action(
                        &fixture.project.id,
                        &latest.id,
                        Some(latest.revision),
                        crate::control_plane::now_ms().unwrap(),
                        |action| {
                            action.status = sdable_core::action::ActionStatus::Failed;
                            action.error_code = original.error_code;
                            action.result_summary = original.result_summary.clone();
                            action
                                .steps
                                .iter_mut()
                                .find(|step| step.key == "agentStartup")
                                .unwrap()
                                .status = ActionStepStatus::Failed;
                            Ok(())
                        },
                    )
                    .map_err(sdable_core::error::ErrorInput::from)
            })
            .unwrap();
        assert!(
            crate::commands::startup_execution::settle_for_probe(
                app,
                &fixture.project.id,
                &running.id,
                agent_stub
            )
            .await
            .is_err()
        );
        assert_eq!(AGENT_ADMISSIONS.load(Ordering::SeqCst), prior + 1);
        let unknown = action(&state, fixture, &running, ActionKey::ApproveAndRun);
        assert_eq!(unknown.status, sdable_core::action::ActionStatus::Failed);
        assert_eq!(unknown.id, original.id);
        state
            .runtime
            .update_store(&fixture.project.id, |store| {
                store
                    .set_workspace_command(fixture.project.id.clone(), previous_command)
                    .map_err(sdable_core::error::ErrorInput::message)
            })
            .unwrap();
        print_record(
            "startup_running_recovery",
            json!({"originalActionReused":true,"emptyGraphReadBack":true,"admissionMaterialNotRechecked":true,"originalWorkspaceReceiptReused":true,"originalTurnRetained":true,"unknownNotReplayed":true,"dispatches":1,"limitations":"Agent admission was controlled; no live Provider or native UI"}),
        );
    });
}

pub(super) fn draft_recovery(app: &tauri::AppHandle, fixture: &Fixture) {
    let state = app.state::<RegistryState>();
    let change = draft(&state, fixture, "startup-safe-draft");
    tauri::async_runtime::block_on(async {
        let startup = match crate::commands::startup_execution::capture(
            &state,
            &fixture.project.id,
            change.id.as_str(),
        )
        .await
        .unwrap()
        {
            crate::commands::startup_execution::StartupOutcome::Started(input) => input,
            _ => panic!("isolated empty startup is unready"),
        };
        let request = json!({"expectedRevision": change.revision, "expectedCommit": fixture.commit, "outputLocale": "en-US"});
        let execution = crate::commands::startup_execution::begin(
            &state,
            &fixture.project.id,
            change.id.as_str(),
            ActionKey::ApproveAndRun,
            &startup,
            "safe-draft-original",
            request.clone(),
        )
        .await
        .unwrap();
        let failed: Result<(), _> = execution
            .execute_async(
                |owner| {
                    Box::pin(async move {
                        owner
                            .step_async("preflight", async {
                                Err::<(), _>(
                                    sdable_core::error::ErrorScope::named("changeStartupFailed")
                                        .message("isolated original failure"),
                                )
                            })
                            .await
                    })
                },
                |_| (None, None),
            )
            .await;
        assert!(failed.is_err());
        let original = action(&state, fixture, &change, ActionKey::ApproveAndRun);
        let guard = crate::commands::command_support::begin_scoped_execution_start(
            &state,
            &fixture.project.id,
            Some(&change.id),
        )
        .await
        .unwrap();
        assert!(
            crate::commands::startup_execution::recover_original_startup(
                app,
                &fixture.project.id,
                &change.id,
                None,
            )
            .await
            .is_err()
        );
        assert_eq!(
            action(&state, fixture, &change, ActionKey::ApproveAndRun),
            original
        );
        drop(guard);
        assert!(
            crate::commands::startup_execution::recover_original_startup(
                app,
                &fixture.project.id,
                &change.id,
                Some("other-original-command"),
            )
            .await
            .is_err()
        );
        assert_eq!(
            action(&state, fixture, &change, ActionKey::ApproveAndRun),
            original
        );
        let result = crate::commands::startup_execution::recover_original_startup(
            app,
            &fixture.project.id,
            &change.id,
            original.source_command_id.as_deref(),
        )
        .await;
        assert!(result.is_err());
        let settled = action(&state, fixture, &change, ActionKey::ApproveAndRun);
        assert_eq!(settled.status, sdable_core::action::ActionStatus::Cancelled);
        assert_eq!(settled.result_summary, original.result_summary);
        let runtime = crate::commands::command_support::load_change_runtime(
            &state,
            &fixture.project.id,
            &change.id,
        )
        .unwrap();
        crate::commands::command_support::require_change_capability(
            "Approve & Run",
            runtime.capabilities.approve_and_run,
        )
        .unwrap();
        let next = crate::commands::startup_execution::begin(
            &state,
            &fixture.project.id,
            change.id.as_str(),
            ActionKey::ApproveAndRun,
            &startup,
            "safe-draft-new",
            request,
        )
        .await
        .unwrap();
        let stopped: Result<(), _> = next
            .execute_async(
                |_| {
                    Box::pin(async {
                        Err(sdable_core::error::ErrorScope::named("changeStartupFailed")
                            .message("isolated new admission stopped"))
                    })
                },
                |_| (None, None),
            )
            .await;
        assert!(stopped.is_err());
        assert_eq!(count(&state, fixture, &change), 2);
        print_record(
            "startup_draft_recovery",
            json!({"originalRetained": true, "activeGuardRejected": true, "freshAdmissionAllowed": true}),
        );
    });
}
