#![cfg(test)]
use super::*;
use crate::control_plane::behavior::BehaviorController;
use sdable_core::{
    action::{ActionActor, ActionDefinition, ActionStep},
    authority::{CommandId, CreateChangeInput},
    authority_storage::AuthorityRepository,
};

fn fixture() -> (tempfile::TempDir, ChangeController, ActionExecution) {
    let directory = tempfile::tempdir().unwrap();
    let project = ProjectId::from("definition-owner".to_owned());
    let mut repository =
        AuthorityRepository::create_project(&directory.path().join("project.sqlite3"), &project)
            .unwrap();
    let change = repository
        .create_change(
            &project,
            CommandId::from("create".to_owned()),
            CreateChangeInput {
                title: "Definition execution".into(),
                ..Default::default()
            },
        )
        .unwrap();
    let principles = directory.path().join("principles.json");
    let controller = ChangeController::new(BehaviorController::new(
        crate::config_store::principle_fixture(&principles),
        principles,
        None,
    ));
    let resources = directory.path().join("resources");
    std::fs::create_dir(&resources).unwrap();
    controller
        .register(project.clone(), repository, resources)
        .unwrap();
    let definition = ActionDefinition::registered(ActionKey::DefineChange);
    let action = controller
        .fixture_put_action(ActionExecution {
            id: ActionExecutionId::from("definition:original".to_owned()),
            project_id: project,
            change_id: Some(change.id),
            attempt_id: None,
            session_id: None,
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
    (directory, controller, action)
}

fn action_continuation(
    controller: &ChangeController,
    action: &ActionExecution,
) -> crate::control_plane::project_handle::ProjectContinuation {
    controller
        .authority
        .writer(&action.project_id)
        .unwrap()
        .write_admitted(|_| Ok(()))
        .unwrap()
        .1
}

fn read(controller: &ChangeController, action: &ActionExecution) -> ActionExecution {
    controller
        .action_snapshot(
            &action.project_id,
            &ActionReadScope::Execution(action.id.clone()),
        )
        .unwrap()
        .execution(&action.id)
        .cloned()
        .unwrap()
}

#[test]
fn failed_implementation_turn_does_not_become_normal_completion() {
    let (_directory, controller, mut action) = fixture();
    let mut sessions = sdable_core::session::SessionStore::default();
    let session = sessions
        .open_global_session(
            &action.project_id,
            sdable_core::session::SessionSpace::Changes,
            "codex".into(),
            "worker".into(),
        )
        .unwrap();
    let definition = ActionDefinition::registered(ActionKey::ImplementChange);
    action.id = "implementation:failed".to_string().into();
    action.kind = definition.key;
    action.domain = definition.domain;
    action.presentation = definition.presentation;
    action.title = definition.title.into();
    action.steps = definition
        .steps
        .iter()
        .map(|key| ActionStep {
            key: (*key).into(),
            ..Default::default()
        })
        .collect();
    action.session_id = Some(session.id.clone());
    let action = controller.fixture_put_action(action).unwrap();
    let turn_id = TurnId::from("turn:failed".to_string());
    sessions
        .begin_turn(
            turn_id.clone(),
            &session.id,
            "model".into(),
            None,
            None,
            None,
            "fingerprint".into(),
            "assistant".into(),
            1,
        )
        .unwrap();
    sessions.mark_turn_running(&turn_id).unwrap();
    let turn = sessions
        .finish_turn(
            &turn_id,
            sdable_core::session::AgentTurnStatus::Failed,
            None,
            Some("provider failed".into()),
            2,
        )
        .unwrap();
    let settled = controller
        .settle_implementation_turn(action.id.as_str(), &turn)
        .unwrap();
    assert_eq!(settled.status, ActionStatus::Failed);
    assert_eq!(settled.result_reason.as_deref(), Some("provider failed"));
}

#[test]
fn definition_step_begins_at_execution_and_does_not_preannounce_the_next_step() {
    let (_directory, controller, action) = fixture();
    let key = action.steps[0].key.clone();
    let next = action.steps[1].key.clone();
    let value = controller
        .run_definition_step(
            action.id.as_str(),
            &key,
            || {
                let current = read(&controller, &action);
                assert_eq!(current.steps[0].status, ActionStepStatus::Active);
                assert_eq!(current.steps[1].status, ActionStepStatus::Pending);
                Ok("actual result")
            },
            |_| {},
        )
        .unwrap();
    assert_eq!(value, "actual result");
    let current = read(&controller, &action);
    assert_eq!(current.steps[0].status, ActionStepStatus::Completed);
    assert_eq!(
        current
            .steps
            .iter()
            .find(|step| step.key == next)
            .unwrap()
            .status,
        ActionStepStatus::Pending
    );
    assert_eq!(
        current.status,
        ActionStatus::Active,
        "a step is not Definition confirmation or completion"
    );
}

#[test]
fn definition_failure_and_explicit_reactivation_keep_committed_steps_and_prior_observation() {
    let (_directory, controller, action) = fixture();
    controller
        .run_definition_step(action.id.as_str(), &action.steps[0].key, || Ok(()), |_| {})
        .unwrap();
    let primary = ErrorScope::named("defineChangeFailed").message("actual document write failed");
    let result = controller.run_definition_step(
        action.id.as_str(),
        &action.steps[1].key,
        || Err::<(), _>(primary.clone().into()),
        |_| {},
    );
    assert!(result.is_err());
    let failed = controller
        .fail_owned_definition_execution(
            &action.project_id,
            action.id.as_str(),
            &action_continuation(&controller, &action),
            false,
            &primary,
        )
        .unwrap();
    assert_eq!(failed.status, ActionStatus::Failed);
    assert_eq!(failed.steps[0].status, ActionStepStatus::Completed);
    assert_eq!(failed.steps[1].status, ActionStepStatus::Failed);
    assert_eq!(failed.error_code, Some(primary.code));
    let resumed = controller
        .reactivate_owned_definition_execution(
            &action.project_id,
            action.id.as_str(),
            &action_continuation(&controller, &action),
        )
        .unwrap();
    assert_eq!(resumed.status, ActionStatus::Active);
    assert_eq!(resumed.steps[0].status, ActionStepStatus::Completed);
    assert_eq!(resumed.steps[1].status, ActionStepStatus::Pending);
    assert_eq!(resumed.id, failed.id);
    let change = action.change_id.as_ref().unwrap();
    let (_history, detail) = controller
        .authority
        .read_owned(&action.project_id, |repository| {
            let history = repository
                .change_history(&action.project_id, change, &Default::default())
                .unwrap();
            let event = history
                .items
                .iter()
                .find(|event| event.kind == "actionObservationPreserved")
                .unwrap();
            let detail = repository
                .change_history_detail(
                    &action.project_id,
                    change,
                    &event.event_id,
                    history.history_version,
                )
                .unwrap();
            Ok((history, detail))
        })
        .unwrap();
    let sdable_core::change_history::HistoryData::ActionObservationPreserved { execution } =
        detail.data
    else {
        panic!("missing recovery observation");
    };
    assert_eq!(*execution, failed);
    assert!(execution.steps[1].started_at_ms.is_some());
    assert!(execution.steps[1].finished_at_ms.is_some());
    assert!(execution.steps[1].diagnostic.is_some());
    controller
        .run_definition_step(
            action.id.as_str(),
            &action.steps[1].key,
            || {
                assert_eq!(
                    read(&controller, &action).steps[1].status,
                    ActionStepStatus::Active
                );
                Ok(())
            },
            |_| {},
        )
        .unwrap();
}

#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "Test-only historical completed receipt fixture verifies that the production owner refuses to replay effects"
)]
fn completed_definition_does_not_reexecute_a_step() {
    let (_directory, controller, action) = fixture();
    let completed = controller
        .fixture_update_actions(
            &action.project_id,
            &ActionReadScope::Execution(action.id.clone()),
            |store| {
                let mut current = store.execution(&action.id).cloned().unwrap();
                current.complete();
                store.put(current).map_err(ErrorInput::source)
            },
        )
        .unwrap();
    let executed = std::cell::Cell::new(false);
    assert!(
        controller
            .run_definition_step(
                action.id.as_str(),
                &action.steps[0].key,
                || {
                    executed.set(true);
                    Ok(())
                },
                |_| {}
            )
            .is_err()
    );
    assert!(!executed.get());
    assert_eq!(read(&controller, &action), completed);
}

#[test]
fn late_step_result_does_not_overwrite_the_owner_failure_or_authorize_another_execution() {
    let (_directory, controller, action) = fixture();
    let primary = ErrorScope::named("defineChangeFailed").message("current execution failed");
    let outcome = controller.run_definition_step(
        action.id.as_str(),
        &action.steps[0].key,
        || {
            controller.fail_owned_definition_execution(
                &action.project_id,
                action.id.as_str(),
                &action_continuation(&controller, &action),
                false,
                &primary,
            )?;
            Ok(())
        },
        |_| {},
    );
    assert!(outcome.is_err());
    let failed = read(&controller, &action);
    assert_eq!(failed.status, ActionStatus::Failed);
    assert_eq!(failed.steps[0].status, ActionStepStatus::Failed);
    assert_eq!(failed.error_code, Some(primary.code));
    let executed = std::cell::Cell::new(false);
    assert!(
        controller
            .run_definition_step(
                action.id.as_str(),
                &action.steps[0].key,
                || {
                    executed.set(true);
                    Ok(())
                },
                |_| {}
            )
            .is_err()
    );
    assert!(!executed.get());
    let late = ErrorScope::named("defineChangeFailed").message("late result handling failed");
    assert_eq!(
        controller
            .fail_owned_definition_execution(
                &action.project_id,
                action.id.as_str(),
                &action_continuation(&controller, &action),
                false,
                &late,
            )
            .unwrap(),
        failed
    );
    assert_eq!(read(&controller, &action), failed);
}

mod progress;
