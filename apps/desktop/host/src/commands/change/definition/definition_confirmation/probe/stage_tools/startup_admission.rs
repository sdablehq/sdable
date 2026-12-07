use super::*;
use sdable_core::action::{ActionKey, ActionStepStatus};

#[path = "startup_admission/recovery_probe.rs"]
mod recovery_probe;

fn draft(state: &RegistryState, fixture: &Fixture, tag: &str) -> ChangeRecord {
    state
        .change
        .authority
        .write_owned(&fixture.project.id, |authority| {
            authority
                .create_change(
                    &fixture.project.id,
                    format!("{tag}:create").into(),
                    CreateChangeInput {
                        title: tag.into(),
                        description: "Isolated startup admission probe".into(),
                        destination_ref: Some("main".into()),
                        ..Default::default()
                    },
                )
                .map_err(sdable_core::error::ErrorInput::from)
        })
        .unwrap()
}

fn action(
    state: &RegistryState,
    fixture: &Fixture,
    change: &ChangeRecord,
    kind: ActionKey,
) -> sdable_core::action::ActionExecution {
    state
        .change
        .persisted_action_snapshot(&fixture.project.id, &crate::control_plane::change::ActionReadScope::Change(change.id.clone()))
        .unwrap()
        .executions_for_project(&fixture.project.id)
        .into_iter()
        .find(|action| action.change_id.as_ref() == Some(&change.id) && action.kind == kind)
        .unwrap()
}

fn count(state: &RegistryState, fixture: &Fixture, change: &ChangeRecord) -> usize {
    state
        .change
        .persisted_action_snapshot(&fixture.project.id, &crate::control_plane::change::ActionReadScope::Change(change.id.clone()))
        .unwrap()
        .executions_for_project(&fixture.project.id)
        .into_iter()
        .filter(|action| {
            action.change_id.as_ref() == Some(&change.id)
                && matches!(
                    action.kind,
                    ActionKey::ApproveAndRun | ActionKey::ResumeChange
                )
        })
        .count()
}

fn assert_preparation_completed(action: &sdable_core::action::ActionExecution) {
    for key in [
        "preflight",
        "managedTools",
        "workspacePreparation",
        "runtimeRecovery",
    ] {
        assert_eq!(
            action
                .steps
                .iter()
                .find(|step| step.key == key)
                .unwrap()
                .status,
            ActionStepStatus::Completed,
            "{key}"
        );
    }
}

fn stopped_change(state: &RegistryState, fixture: &Fixture, tag: &str) -> ChangeRecord {
    let resume_draft = draft(state, fixture, tag);
    let workspace = state
        .git
        .execute_sync(|git| {
            git.ensure_workspace_at_commit(
                &fixture.project.source_path,
                resume_draft.workspace.id.as_ref().unwrap().as_str(),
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
    {
        state
            .change
            .authority
            .write_owned(&fixture.project.id, |authority| {
                let running = authority
                    .begin_running_with_basis(
                        &fixture.project.id,
                        &resume_draft.id,
                        format!("{tag}:run").into(),
                        resume_draft.revision,
                        format!("attempt:{tag}").into(),
                        resume_draft.workspace.id.clone().unwrap(),
                        "main".into(),
                        fixture.commit.clone(),
                        fingerprint,
                        vec![],
                    )
                    .map_err(sdable_core::error::ErrorInput::from)?;
                authority
                    .stop_change(
                        &fixture.project.id,
                        &running.id,
                        format!("{tag}:stop").into(),
                        running.revision,
                    )
                    .map_err(sdable_core::error::ErrorInput::from)
            })
            .unwrap()
    }
}

pub(super) fn run(app: &tauri::AppHandle, fixture: &Fixture) {
    let state = app.state::<RegistryState>();
    {
        let fingerprint = state
            .agent_metadata
            .lock()
            .unwrap()
            .entries
            .get(ADAPTER)
            .unwrap()
            .runtime_fingerprint
            .clone();
        let mut current = state.agent_intents.lock().unwrap();
        let mut next = current.clone();
        next.default_selections = vec![agents::intents::IntentSelection {
            agent: ADAPTER.into(),
            model: "isolated-model".into(),
            reasoning_effort: None,
            service_tier: None,
            managed_execution_permission: Some(agents::AgentPermissionMode::RequestApproval),
            runtime_fingerprint: fingerprint,
        }];
        current.commit(next).unwrap();
    }
    recovery_probe::draft_recovery(app, fixture);
    recovery_probe::resume_without_effects(app, fixture);
    recovery_probe::running_recovery(app, fixture);
    let guarded = stopped_change(&state, fixture, "startup-guard");
    tauri::async_runtime::block_on(async {
        let input = match crate::commands::startup_execution::capture(
            &state,
            &fixture.project.id,
            guarded.id.as_str(),
        )
        .await
        .unwrap()
        {
            crate::commands::startup_execution::StartupOutcome::Started(input) => input,
            _ => panic!("isolated empty-Service startup unexpectedly unready"),
        };
        let request = json!({"expectedRevision": guarded.revision, "outputLocale":"en-US"});
        let execution = crate::commands::startup_execution::begin(
            &state,
            &fixture.project.id,
            guarded.id.as_str(),
            ActionKey::ResumeChange,
            &input,
            "startup-guard-original",
            request.clone(),
        )
        .await
        .unwrap();
        let external = crate::commands::execution_and_acceptance::resume_change_inner(
            &state,
            &fixture.project.id,
            &guarded.id,
            guarded.revision,
            "startup-guard-external".into(),
        );
        assert!(
            external.is_err(),
            "independent Resume must still check capability"
        );
        let second = crate::commands::startup_execution::begin(
            &state,
            &fixture.project.id,
            guarded.id.as_str(),
            ActionKey::ResumeChange,
            &input,
            "startup-guard-second",
            request,
        )
        .await;
        assert!(second.is_err());
        assert_eq!(count(&state, fixture, &guarded), 1);
        let result: Result<(), _> = execution
            .execute_async(
                |_| {
                    Box::pin(async {
                        Err(sdable_core::error::ErrorScope::named("changeStartupFailed")
                            .message("isolated guard probe stopped"))
                    })
                },
                |_| (None, None),
            )
            .await;
        assert!(result.is_err());
        print_record(
            "startup_independent_guard",
            json!({"externalResumeRejected":true,"secondAdmissionRejected":true}),
        );
    });
    let approve = draft(&state, fixture, "startup-approve");
    let future = crate::commands::change_execution::approve_and_run_change_result(
        app.clone(),
        fixture.project.id.as_str().to_owned(),
        approve.id.as_str().to_owned(),
        approve.revision,
        fixture.commit.clone(),
        OutputLocale::EnUs,
        "startup-approve-command".into(),
    );
    let result = tauri::async_runtime::block_on(future);
    let crate::commands::startup_execution::StartupOutcome::Unready { unready } = result.unwrap()
    else {
        panic!("a Draft without a current Definition must not start");
    };
    let unready = serde_json::to_value(&unready).unwrap();
    assert_eq!(
        unready["checks"][0]["id"],
        sdable_core::action::startup::DRAFT_OPENSPEC_CHECK
    );
    assert_eq!(
        unready["checks"][0]["state"]["conclusion"]["reason"]["code"],
        "noApplicableDefinition"
    );
    let retained = state
        .change
        .authority
        .read_owned(&fixture.project.id, |authority| {
            authority
                .change(&fixture.project.id, &approve.id)
                .map_err(sdable_core::error::ErrorInput::from)
        })
        .unwrap();
    assert_eq!(retained.stage, sdable_core::authority::Stage::Draft);
    assert!(retained.attempt_id.is_none());
    print_record(
        "startup_approve_without_definition",
        json!({"refused": unready}),
    );

    let stopped = stopped_change(&state, fixture, "startup-resume");
    let future = crate::commands::execution_and_acceptance::resume_change_execution_result(
        app.clone(),
        fixture.project.id.as_str().to_owned(),
        stopped.id.as_str().to_owned(),
        stopped.revision,
        OutputLocale::EnUs,
        "startup-resume-command".into(),
    );
    let result = tauri::async_runtime::block_on(future);
    let observed = action(&state, fixture, &stopped, ActionKey::ResumeChange);
    print_record(
        "startup_resume",
        json!({"succeeded": result.is_ok(), "action": observed}),
    );
    assert_preparation_completed(&observed);
    assert_eq!(
        observed.source_command_id.as_deref(),
        Some("startup-resume-command"),
        "the external request must key the startup receipt"
    );
    let exact_matches = state
        .change
        .persisted_action_snapshot(&fixture.project.id, &crate::control_plane::change::ActionReadScope::Change(stopped.id.clone()))
        .unwrap()
        .executions_for_project(&fixture.project.id)
        .into_iter()
        .filter(|action| {
            action.change_id.as_ref() == Some(&stopped.id)
                && action.kind == ActionKey::ResumeChange
                && action.source_command_id.as_deref() == Some("startup-resume-command")
        })
        .count();
    assert_eq!(
        exact_matches, 1,
        "the original request must resolve exactly one startup record"
    );
    print_record(
        "startup_resume_identity",
        json!({"sourceCommandId": "startup-resume-command", "exactMatches": exact_matches}),
    );
    let second = tauri::async_runtime::block_on(
        crate::commands::execution_and_acceptance::resume_change_execution_result(
            app.clone(),
            fixture.project.id.as_str().to_owned(),
            stopped.id.as_str().to_owned(),
            stopped.revision,
            OutputLocale::EnUs,
            "startup-resume-second".into(),
        ),
    );
    assert!(second.is_err());
    assert_eq!(
        action(&state, fixture, &stopped, ActionKey::ResumeChange).id,
        observed.id
    );
    assert_eq!(count(&state, fixture, &stopped), 1);
}
