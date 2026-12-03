#![cfg(test)]
use super::*;
use crate::{
    action::{self, ActionStatus, ActionStep, ActionStepStatus},
    change_history::{HistoryData, HistoryQuery},
    error::ErrorInput,
    work_storage::FixtureSelection,
};

#[test]
fn definition_observation_and_recovery_projection_commit_atomically_and_reopen() {
    let (directory, mut repository, change) = repo();
    let mut execution = action::test_support::sample_execution();
    execution.project_id = p();
    execution.change_id = Some(change.id.clone());
    execution.steps = action::definition_plan::LEGACY_ROOTS
        .iter()
        .map(|key| ActionStep {
            key: (*key).into(),
            ..Default::default()
        })
        .collect();
    execution.steps[1].status = ActionStepStatus::Completed;
    execution.steps[1].detail = Some("Original completed material".into());
    execution.steps[1].diagnostic =
        Some(serde_json::json!({"errorId":"original-owner-diagnostic"}));
    execution.steps[1].started_at_ms = Some(10);
    execution.steps[1].finished_at_ms = Some(20);
    execution.steps[2].status = ActionStepStatus::Failed;
    execution.steps[2].started_at_ms = Some(21);
    execution.steps[2].finished_at_ms = Some(22);
    execution.status = ActionStatus::Failed;
    execution.error_code = Some(action::ErrorCode::DEFINE_CHANGE_FAILED);
    execution.result_reason = Some("Original initialization failure".into());
    let scope = FixtureSelection::Action(execution.id.clone());
    let execution = repository
        .seed_domains_for_test(&p(), &scope, |work| {
            work.actions.put(execution).map_err(ErrorInput::from)
        })
        .unwrap();
    let original = serde_json::to_value(&execution).unwrap();
    let before = repository
        .change_history(&p(), &change.id, &HistoryQuery::default())
        .unwrap();
    repository.configure_test_writer("CREATE TEMP TRIGGER reject_observation BEFORE INSERT ON change_history_events WHEN NEW.kind='actionObservationPreserved' BEGIN SELECT RAISE(ABORT,'observation write failed'); END;").unwrap();
    let restart = |work: &mut crate::work_storage::FixtureDomains| {
        work.actions
            .update(
                &execution.id,
                execution.revision,
                execution.updated_at_ms + 1,
                action::definition_plan::restart_materialization,
            )
            .map_err(ErrorInput::from)
    };
    assert!(
        repository
            .seed_domains_for_test(&p(), &scope, restart)
            .is_err()
    );
    assert_eq!(
        serde_json::to_value(
            repository
                .read_fixture_domains(&p(), &scope)
                .unwrap()
                .actions
                .execution(&execution.id)
        )
        .unwrap(),
        original
    );
    assert_eq!(
        repository
            .change_history(&p(), &change.id, &HistoryQuery::default())
            .unwrap()
            .observed_last_sequence,
        before.observed_last_sequence
    );
    repository
        .configure_test_writer("DROP TRIGGER reject_observation")
        .unwrap();
    let current = repository
        .seed_domains_for_test(&p(), &scope, restart)
        .unwrap();
    assert_eq!(current.id, execution.id);
    assert!(action::definition_plan::is_legacy(&current.steps));
    assert_eq!(current.steps[1].status, ActionStepStatus::Pending);
    drop(repository);
    let repository =
        AuthorityRepository::open(&directory.path().join("authority.sqlite3")).unwrap();
    let history = repository
        .change_history(&p(), &change.id, &HistoryQuery::default())
        .unwrap();
    let retained = history
        .items
        .iter()
        .find(|event| event.kind == "actionObservationPreserved")
        .unwrap();
    let detail = repository
        .change_history_detail(
            &p(),
            &change.id,
            &retained.event_id,
            history.history_version,
        )
        .unwrap();
    let HistoryData::ActionObservationPreserved { execution: saved } = detail.data else {
        panic!("wrong observation");
    };
    assert_eq!(serde_json::to_value(saved).unwrap(), original);
    assert_eq!(
        repository
            .read_fixture_domains(&p(), &scope)
            .unwrap()
            .actions
            .executions_for_project(&p())
            .len(),
        1
    );
}
