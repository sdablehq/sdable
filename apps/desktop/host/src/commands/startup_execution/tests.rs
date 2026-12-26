#![cfg(test)]
use super::*;

pub(super) fn node(command: std::path::PathBuf) -> sdable_core::node_runtime::NodeRuntimeStatus {
    sdable_core::node_runtime::NodeRuntimeStatus {
        available: true,
        supported: true,
        command: Some(command.display().to_string()),
        version: Some("v24.15.0".into()),
        minimum_version: "20.19.0".into(),
        source: Some("test".into()),
        npm: None,
    }
}

#[allow(
    clippy::disallowed_methods,
    reason = "synchronous test root exercises the shared async startup owner"
)]
#[test]
fn empty_services_skip_foundations_and_check_failure_retains_identity() {
    let root = tempfile::tempdir().unwrap();
    let registry = crate::preview_bundle::PreviewBundleRegistry::from_configuration(
        root.path().join("bundles"),
        crate::application_configuration::test_preview_configuration(),
    );
    let service = crate::preview_provider::tests::service();
    tauri::async_runtime::block_on(async {
        let empty = inspect_components(&registry, Vec::new(), async {
            panic!("empty Service graph must not inspect foundations")
        })
        .await
        .unwrap();
        assert!(empty.is_none());
        let failure = sdable_core::error::ErrorScope::named("previewIntegrationProtocol")
            .message("foundation check failed");
        let result = inspect_components(&registry, vec![service], async {
            (Err(failure.clone().into()), Ok(node("node".into())))
        })
        .await
        .unwrap_err();
        assert_eq!(result.0.code, failure.code);
        assert_eq!(result.0.error_id(), failure.error_id());
        let checks = &result.0.context["startupChecks"];
        assert!(checks.as_array().unwrap().iter().any(|check| {
            check["id"] == "node" && check["state"]["conclusion"]["kind"] == "passed"
        }));
        let tilt = checks
            .as_array()
            .unwrap()
            .iter()
            .find(|check| check["id"] == "tilt")
            .unwrap();
        assert_eq!(tilt["state"]["conclusion"]["kind"], "failed");
        assert_eq!(
            tilt["state"]["conclusion"]["error"]["data"]["errorId"],
            failure.error_id().unwrap()
        );
    });
}

#[allow(
    clippy::disallowed_methods,
    reason = "synchronous test root exercises real Bundle facts through async startup checks"
)]
#[test]
fn bundle_startup_checks_use_current_installation_and_keep_prerequisite_reasons() {
    let root = tempfile::tempdir().unwrap();
    let (installed, command, _, service) = crate::service_bundle::tests::fixture(root.path());
    let missing = crate::preview_bundle::PreviewBundleRegistry::from_configuration(
        root.path().join("missing-bundles"),
        crate::application_configuration::test_preview_configuration(),
    );
    let tilt = crate::base_component::ManagedComponent::tilt_from_configuration(
        root.path().join("tilt"),
        crate::application_configuration::test_preview_configuration(),
    )
    .unwrap();
    tauri::async_runtime::block_on(async {
        let mut tilt = tilt.report_status(false, false).await.unwrap();
        tilt.ready = true;
        let ready_node = node(command);
        let absent = inspect_components(&missing, vec![service.clone()], async {
            (Ok((tilt.clone(), None)), Ok(ready_node.clone()))
        })
        .await
        .unwrap()
        .unwrap();
        assert_eq!(absent.components[0].reason, "missing");
        let mut historical = service.clone();
        historical.bundle.version = "1.0.0".into();
        historical.bundle.digest = "b".repeat(64);
        let ready = inspect_components(&installed, vec![historical], async {
            (Ok((tilt.clone(), None)), Ok(ready_node.clone()))
        })
        .await
        .unwrap();
        assert!(ready.is_none());
    });
}

fn replay_action(
    id: &str,
    kind: sdable_core::action::ActionKey,
    change: &sdable_core::authority::ChangeId,
) -> sdable_core::action::ActionExecution {
    let definition = sdable_core::action::ActionDefinition::registered(kind);
    sdable_core::action::ActionExecution {
        id: sdable_core::action::ActionExecutionId::from(id.to_string()),
        project_id: ProjectId::from("p".to_string()),
        change_id: Some(change.clone()),
        attempt_id: Some(sdable_core::authority::AttemptId::from(
            "attempt".to_string(),
        )),
        session_id: None,
        kind,
        domain: definition.domain,
        actor: sdable_core::action::ActionActor::Human,
        title: "Commit test".into(),
        presentation: definition.presentation,
        status: sdable_core::action::ActionStatus::Completed,
        started_at_ms: 1,
        updated_at_ms: 1,
        deadline_at_ms: 100,
        objective: None,
        trigger: None,
        supersedes_execution_id: None,
        material_basis: Some("material".into()),
        configuration_basis: Some("configuration".into()),
        result_reason: None,
        result_source_turn_id: None,
        source_command_id: None,
        confirmation_basis: None,
        steps: definition
            .steps
            .iter()
            .map(|key| sdable_core::action::ActionStep {
                key: (*key).into(),
                status: sdable_core::action::ActionStepStatus::Completed,
                detail: None,
                ..Default::default()
            })
            .collect(),
        outputs: vec![],
        blocker: None,
        next_action: None,
        error_code: None,
        recoverable: false,
        result_summary: None,
        projection_revision: None,
        revision: 0,
    }
}

#[test]
fn startup_replay_requires_exact_ownership_input_and_confirmed_result() {
    use sdable_core::action::{ActionKey, ActionStatus};
    let project = ProjectId::from("p".to_string());
    let change = sdable_core::authority::ChangeId::from("change".to_string());
    for kind in [ActionKey::ApproveAndRun, ActionKey::ResumeChange] {
        let request = serde_json::json!({"expectedRevision": 3});
        let mut action = replay_action("original", kind, &change);
        action.source_command_id = Some("request".into());
        action.result_summary = Some(
            serde_json::json!({"startupRequest": request, "startupResult": {"sessionId": "original-session"}}),
        );
        let read =
            |actions, project: &ProjectId, change: &str, kind, request: &serde_json::Value| {
                replay_completed::<serde_json::Value>(actions, project, change, kind, request)
            };
        assert_eq!(
            read(
                vec![action.clone()],
                &project,
                change.as_str(),
                kind,
                &request
            )
            .unwrap(),
            Some(serde_json::json!({"sessionId":"original-session"}))
        );
        assert!(
            read(
                vec![action.clone()],
                &ProjectId::from("other".to_string()),
                change.as_str(),
                kind,
                &request
            )
            .is_err()
        );
        assert!(read(vec![action.clone()], &project, "other", kind, &request).is_err());
        assert!(
            read(
                vec![action.clone()],
                &project,
                change.as_str(),
                ActionKey::StopPreview,
                &request
            )
            .is_err()
        );
        assert!(
            read(
                vec![action.clone()],
                &project,
                change.as_str(),
                kind,
                &serde_json::json!({"expectedRevision": 4})
            )
            .is_err()
        );
        action.status = ActionStatus::Active;
        assert!(
            read(
                vec![action.clone()],
                &project,
                change.as_str(),
                kind,
                &request
            )
            .is_err()
        );
        let primary = sdable_core::error::ErrorScope::named("changeStartupFailed")
            .message("original startup failed");
        let mut diagnostic = serde_json::json!(crate::response::AppResponse::failure(
            sdable_core::session_context::OutputLocale::EnUs,
            primary.clone()
        ));
        diagnostic["startupRequest"] = request.clone();
        action.status = ActionStatus::Failed;
        action.result_summary = Some(diagnostic);
        let error = read(vec![action], &project, change.as_str(), kind, &request).unwrap_err();
        let returned = StartupFailure::from(error);
        assert_eq!(returned.0.error_id(), primary.error_id());
        assert_eq!(returned.0.context["actionExecutionId"], "original");
    }
}

#[test]
fn unfinished_startup_refuses_new_admission_with_original_identity() {
    use sdable_core::action::{ActionKey, ActionStatus, ActionStepStatus};
    let project = ProjectId::from("p".to_string());
    let change = sdable_core::authority::ChangeId::from("change".to_string());
    let mut action = replay_action("original-action", ActionKey::ApproveAndRun, &change);
    action.source_command_id = Some("original-command".into());
    action.status = ActionStatus::Failed;
    action.steps = sdable_core::action::startup::plan(&[]).unwrap();
    action.steps[0].status = ActionStepStatus::Completed;
    action.steps[1].status = ActionStepStatus::Failed;
    let error = require_no_unfinished(&[action], &project, &change).unwrap_err();
    assert_eq!(error.0.context["actionExecutionId"], "original-action");
    assert_eq!(error.0.context["sourceCommandId"], "original-command");
    assert!(require_no_unfinished(&[], &project, &change).is_ok());
}

#[test]
fn persisted_resume_owner_continues_while_a_second_start_does_not_take_effect() {
    use sdable_core::{
        action::{ActionKey, ActionStatus, ActionStepStatus},
        authority::{AttemptId, CommandId, CreateChangeInput},
        authority_storage::AuthorityRepository,
        change_runtime::ChangeRuntime,
        session::SessionStore,
    };
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("project.sqlite3");
    let project = ProjectId::from("p".to_string());
    let mut repo = AuthorityRepository::create_project(&path, &project).unwrap();
    let draft = repo
        .create_change(
            &project,
            CommandId::from("create".to_string()),
            CreateChangeInput {
                title: "Resume".into(),
                description: "Resume test".into(),
                destination_ref: Some("main".into()),
                ..Default::default()
            },
        )
        .unwrap();
    let running = repo
        .begin_running_with_basis(
            &project,
            &draft.id,
            CommandId::from("approve".to_string()),
            draft.revision,
            AttemptId::from("attempt".to_string()),
            draft.workspace.id.clone().unwrap(),
            "main".into(),
            "head".into(),
            "basis".into(),
            vec![],
        )
        .unwrap();
    let stopped = repo
        .stop_change(
            &project,
            &draft.id,
            CommandId::from("stop".to_string()),
            running.revision,
        )
        .unwrap();
    let (authority, work) = repo.read_change_fixture(&project, &draft.id).unwrap();
    let before_runtime = ChangeRuntime::build(
        stopped.clone(),
        &authority,
        &SessionStore::default(),
        &work.actions,
        &work.evidence,
        &work.candidates,
        &work.gates,
    );
    super::super::require_change_capability("Resume", before_runtime.capabilities.resume).unwrap();
    let mut action = replay_action("resume-action", ActionKey::ResumeChange, &draft.id);
    action.status = ActionStatus::Active;
    action.source_command_id = Some("resume-command".into());
    action.steps = sdable_core::action::startup::plan(&[]).unwrap();
    action.steps[0].status = ActionStepStatus::Active;
    repo.put_action(action.clone()).unwrap();
    let (authority, work) = repo.read_change_fixture(&project, &draft.id).unwrap();
    let runtime = ChangeRuntime::build(
        stopped.clone(),
        &authority,
        &SessionStore::default(),
        &work.actions,
        &work.evidence,
        &work.candidates,
        &work.gates,
    );
    assert!(
        super::super::require_change_capability("Resume", runtime.capabilities.resume).is_err()
    );
    let mut second = action.clone();
    second.id = "second-action".to_string().into();
    second.source_command_id = Some("second-command".into());
    assert!(work.actions.clone().put(second).is_err());
    let resumed = repo
        .resume_change(
            &project,
            &draft.id,
            CommandId::from("resume-command:resume".to_string()),
            stopped.revision,
        )
        .unwrap();
    assert_eq!(
        resumed.execution_state,
        sdable_core::authority::ExecutionState::Active
    );
    let repeated = repo
        .resume_change(
            &project,
            &draft.id,
            CommandId::from("second".to_string()),
            stopped.revision,
        )
        .unwrap();
    assert_eq!(
        repeated.execution_state,
        sdable_core::authority::ExecutionState::Active
    );
    assert_eq!(repeated, resumed);
    let reopened = AuthorityRepository::open_project(&path, &project)
        .unwrap()
        .action_receipts(&project, &action.id)
        .unwrap();
    assert_eq!(
        reopened
            .execution(&action.id)
            .unwrap()
            .source_command_id
            .as_deref(),
        Some("resume-command")
    );
}

#[test]
fn replay_response_projects_preview_without_rewriting_receipt_or_startup_identity() {
    use sdable_core::{
        authority::{AuthorityStore, CommandId},
        runtime::RuntimeStore,
    };
    let root = tempfile::tempdir().unwrap();
    let binding = crate::preview_provider::tests::binding(root.path(), "replayed");
    let project = binding.project_id.clone();
    let change = AuthorityStore::default()
        .create_change(
            &project,
            CommandId::from("create".to_string()),
            "Replay".into(),
        )
        .unwrap();
    let request = serde_json::json!({"expectedRevision": 3});
    let mut action = replay_action("original", ActionKey::ApproveAndRun, &change.id);
    action.project_id = project.clone();
    action.result_summary = Some(serde_json::json!({
        "startupRequest": request,
        "startupResult": {"change": change, "services": [binding], "sessionId": "original-session"}
    }));
    let original_receipt = action.result_summary.clone();
    let mut runtime = RuntimeStore::default();
    runtime.put_binding(binding.clone());
    let raw = replay_completed::<CompletedStartup>(
        vec![action.clone()],
        &project,
        change.id.as_str(),
        ActionKey::ApproveAndRun,
        &request,
    )
    .unwrap()
    .unwrap();
    let result = raw.project_services(&runtime);
    assert_eq!(result.change.id, change.id);
    assert_eq!(result.session_id.as_str(), "original-session");
    let mut projected = binding.clone();
    projected.preview = None;
    assert_eq!(result.services, vec![projected]);
    assert_eq!(action.result_summary, original_receipt);
    assert_eq!(
        runtime
            .binding(&binding.attempt_id, &binding.service_id)
            .unwrap(),
        binding
    );
    let raw = replay_completed::<CompletedStartup>(
        vec![action],
        &project,
        change.id.as_str(),
        ActionKey::ApproveAndRun,
        &request,
    )
    .unwrap()
    .unwrap();
    assert_eq!(raw.services, vec![binding]);
}
