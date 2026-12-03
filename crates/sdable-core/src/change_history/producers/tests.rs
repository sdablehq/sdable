#![cfg(test)]
use super::*;
use crate::action::ActionKey;
use serde_json::json;
#[test]
fn existing_action_records_type_without_recreating_historical_start_or_actor() {
    let mut before = crate::action::test_support::sample_execution();
    before.id = "existing".to_string().into();
    before.project_id = "p".to_string().into();
    before.change_id = Some("c".to_string().into());
    before.session_id = None;
    before.started_at_ms = 1;
    before.updated_at_ms = 2;
    before.deadline_at_ms = 100;
    before.revision = 1;
    before.steps = vec![crate::action::ActionStep {
        key: "prepare".into(),
        status: ActionStepStatus::Active,
        ..Default::default()
    }];
    let mut after = before.clone();
    after.steps[0].status = ActionStepStatus::Completed;
    after.steps[0].finished_at_ms = Some(3);
    after.updated_at_ms = 3;
    after.revision += 1;
    let facts = action_facts(Some(&before), &after);
    assert_eq!(facts.len(), 1);
    assert!(matches!(
        facts[0].data,
        HistoryData::ActionStepRecorded {
            action_key: ActionKey::DefineChange,
            ..
        }
    ));
    let mut value = serde_json::to_value(&facts[0].data).unwrap();
    value.as_object_mut().unwrap().remove("actionKey");
    assert!(serde_json::from_value::<HistoryData>(value.clone()).is_err());
    value["actionKey"] = json!("unknownAction");
    assert!(serde_json::from_value::<HistoryData>(value).is_err());
}

#[test]
fn definition_recovery_preserves_the_exact_prior_observation() {
    let mut before = crate::action::test_support::sample_execution();
    before.change_id = Some("c".to_owned().into());
    before.steps = crate::action::definition_plan::LEGACY_ROOTS
        .iter()
        .map(|key| crate::action::ActionStep {
            key: (*key).into(),
            ..Default::default()
        })
        .collect();
    before.steps[1].status = ActionStepStatus::Completed;
    before.steps[1].started_at_ms = Some(11);
    before.steps[1].finished_at_ms = Some(17);
    before.steps[1].detail = Some("Original workspace was prepared".into());
    before.steps[1].diagnostic = Some(json!({"errorId":"original-diagnostic"}));
    before.status = crate::action::ActionStatus::Failed;
    before.error_code = Some(crate::action::ErrorCode::DEFINE_CHANGE_FAILED);
    let mut after = before.clone();
    after.status = crate::action::ActionStatus::Active;
    after.error_code = None;
    after.revision += 1;
    after.steps[1] = crate::action::ActionStep {
        key: "prepareWorkspace".into(),
        ..Default::default()
    };
    let observations = action_facts(Some(&before), &after);
    let original = observations
        .iter()
        .map(|fact| serde_json::to_value(&fact.data).unwrap())
        .find(|data| data["kind"] == "actionObservationPreserved")
        .expect("recovery must retain the complete prior result before replacing it");
    assert_eq!(original["execution"], serde_json::to_value(before).unwrap());
}
