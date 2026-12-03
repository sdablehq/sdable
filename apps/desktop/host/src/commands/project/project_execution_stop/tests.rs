#![cfg(test)]
use super::*;

#[test]
fn stop_all_plan_follows_durable_change_turn_then_resource_ownership() {
    let plan = stop_all_execution_plan();
    assert_eq!(
        plan.iter()
            .map(|step| step.key.as_str())
            .collect::<Vec<_>>(),
        ["settleChanges", "stopTurns", "stopRuntimes"]
    );
    assert!(plan[0].dependencies().is_empty());
    assert_eq!(plan[1].dependencies(), ["settleChanges"]);
    assert_eq!(plan[2].dependencies(), ["stopTurns"]);
    assert!(
        plan.iter()
            .all(|step| step.status == sdable_core::action::ActionStepStatus::Pending)
    );
}
