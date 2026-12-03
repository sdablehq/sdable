#![cfg(test)]
use super::*;

#[test]
fn preview_progress_persists_dependency_steps_and_terminal_result() {
    let mut execution = test_support::sample_execution();
    execution.kind = ActionKey::StopPreview;
    execution.domain = ActionDomain::Preview;
    execution.presentation = ActionPresentation::Inline;
    execution.steps = vec![
        ActionStep {
            key: "stop:web".into(),
            ..Default::default()
        },
        ActionStep {
            key: "stop:db".into(),
            depends_on: Some(vec!["stop:web".into()]),
            ..Default::default()
        },
    ];
    execution.validate().unwrap();
    assert!(
        startup::transition(
            &mut execution.steps,
            "stop:db",
            ActionStepStatus::Active,
            2,
            None
        )
        .is_err()
    );
    startup::transition(
        &mut execution.steps,
        "stop:web",
        ActionStepStatus::Active,
        2,
        None,
    )
    .unwrap();
    startup::transition(
        &mut execution.steps,
        "stop:web",
        ActionStepStatus::Completed,
        3,
        None,
    )
    .unwrap();
    startup::transition(
        &mut execution.steps,
        "stop:db",
        ActionStepStatus::Active,
        4,
        None,
    )
    .unwrap();
    startup::transition(
        &mut execution.steps,
        "stop:db",
        ActionStepStatus::Failed,
        5,
        Some("cleanup failed".into()),
    )
    .unwrap();
    execution.validate().unwrap();
    let restored: ActionExecution =
        serde_json::from_value(serde_json::to_value(&execution).unwrap()).unwrap();
    assert_eq!(restored.steps[1].detail.as_deref(), Some("cleanup failed"));
    assert_eq!(restored.steps[0].status, ActionStepStatus::Completed);
}
