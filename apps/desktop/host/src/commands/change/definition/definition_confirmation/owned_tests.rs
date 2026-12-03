#![cfg(test)]
use super::*;
use sdable_core::{
    action::{
        ActionActor, ActionExecution, ActionExecutionId, ActionKey, ActionStatus,
        ActionStep, ActionStepStatus,
    },
    authority::{CommandId, CreateChangeInput},
    authority_storage::AuthorityRepository,
    session::{SessionSpace, SessionStore},
};

#[test]
fn definition_owner_continues_progress_and_failure_after_project_closes_admission() {
    let dir = tempfile::tempdir().unwrap();
    let project = ProjectId::from("definition-close-owner".to_owned());
    let path = dir.path().join("project.sqlite3");
    let mut repository = AuthorityRepository::create_project(&path, &project).unwrap();
    let change = repository
        .create_change(
            &project,
            CommandId::from("create".to_owned()),
            CreateChangeInput {
                title: "Owner".into(),
                ..Default::default()
            },
        )
        .unwrap();
    let mut store = SessionStore::default();
    let session = store
        .open_global_session(
            &project,
            SessionSpace::Changes,
            "codex".into(),
            "open".into(),
        )
        .unwrap();
    store
        .persist_project_delta(&path, &project, &SessionStore::default())
        .unwrap();
    let lifecycle = control_plane::project_handle::ProjectLifecycle::active_for_test();
    let sessions = agent_runtime::SessionController::new();
    sessions
        .register_with_lifecycle(&project, path.clone(), lifecycle.clone())
        .unwrap();
    let principles = dir.path().join("principles.json");
    let changes = control_plane::change::ChangeController::new(
        control_plane::behavior::BehaviorController::new(
            crate::config_store::principle_fixture(&principles),
            principles,
            None,
        ),
    );
    let resources = dir.path().join("resources");
    std::fs::create_dir(&resources).unwrap();
    changes
        .register_with_lifecycle(project.clone(), repository, resources, lifecycle.clone())
        .unwrap();
    let definition = sdable_core::action::ActionDefinition::registered(ActionKey::DefineChange);
    let id = ActionExecutionId::from("definition:owned".to_owned());
    changes
        .fixture_put_action(ActionExecution {
            id: id.clone(),
            project_id: project.clone(),
            change_id: Some(change.id.clone()),
            attempt_id: None,
            session_id: Some(session.id.clone()),
            kind: definition.key,
            domain: definition.domain,
            actor: ActionActor::Human,
            title: definition.title.into(),
            presentation: definition.presentation,
            status: ActionStatus::Active,
            started_at_ms: 1,
            updated_at_ms: 1,
            deadline_at_ms: 100,
            objective: None,
            trigger: None,
            supersedes_execution_id: None,
            material_basis: None,
            configuration_basis: None,
            result_reason: None,
            result_source_turn_id: None,
            source_command_id: None,
            confirmation_basis: None,
            steps: definition
                .steps
                .iter()
                .map(|key| ActionStep {
                    key: (*key).into(),
                    status: ActionStepStatus::Pending,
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
        })
        .unwrap();
    let registry = Arc::new(Mutex::new(ExecutionRegistry::default()));
    let owner = SaveOwner::acquire_owned(&registry, &sessions, &project, "save")
        .unwrap()
        .unwrap();
    let permit = owner.permit().unwrap().clone();
    registry
        .lock()
        .unwrap()
        .closing_projects
        .insert(project.clone());
    lifecycle.set("Quiescing");
    assert!(sessions.lock_session(&session.id).is_err());
    assert!(changes.authority.write_owned(&project, |_| Ok(())).is_err());
    let fence = super::super::definition_projection_fence::acquire_owned(
        &registry,
        &sessions,
        &project,
        &change.id,
        "save",
        owner.permit().unwrap(),
    )
    .unwrap();
    let context = control_plane::change::DefinitionProgressOwner {
        project: &project,
        permit: owner.permit().unwrap(),
    };
    let step = definition.steps[0];
    changes
        .run_definition_step_with_owner(id.as_str(), step, || Ok(()), |_| {}, Some(context))
        .unwrap();
    lifecycle.set("Closing");
    let error =
        sdable_core::error::ErrorScope::named("defineChangeFailed").message("actual failure");
    changes
        .fail_owned_definition_execution(
            &project,
            id.as_str(),
            owner.permit().unwrap(),
            false,
            &error,
        )
        .unwrap();
    drop(fence);
    lifecycle.set("Inactive");
    assert!(
        owner
            .with_session(&sessions, &session.id, |_| Ok::<(), ErrorInput>(()))
            .is_err()
    );
    assert!(
        changes
            .authority
            .write_owned_continuation(&project, owner.permit().unwrap(), |_| Ok(()))
            .is_err()
    );
    drop(owner);
    assert!(
        changes
            .authority
            .write_owned_continuation(&project, &permit, |_| Ok(()))
            .is_err()
    );
    let reopened = AuthorityRepository::open_project(&path, &project).unwrap();
    let actions = reopened.action_receipts(&project, &id).unwrap();
    let action = actions.execution(&id).unwrap();
    assert_eq!(action.status, ActionStatus::Failed);
    assert_eq!(action.steps[0].status, ActionStepStatus::Completed);
    assert!(
        action
            .result_reason
            .as_deref()
            .unwrap_or_default()
            .contains("actual failure")
    );
}
