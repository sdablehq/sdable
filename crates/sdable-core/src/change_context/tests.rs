#![cfg(test)]
use super::*;

#[test]
fn context_phase_is_monotonic() {
    let mut context = ChangeContext::<RunAction>::new(
        "run:1".to_string(),
        RunInput {
            mode: RunMode::Resume,
            expected_revision: 2,
        },
        ChangeScope {
            project_id: ProjectId::from("project:1".to_string()),
            change_id: ChangeId::from("change:1".to_string()),
        },
    );

    context.advance(ChangeContextPhase::Loaded).unwrap();
    assert!(context.advance(ChangeContextPhase::Received).is_err());
    assert_eq!(context.meta.phase, ChangeContextPhase::Loaded);
}

#[test]
fn effects_must_be_planned_before_they_settle() {
    let mut context = ChangeContext::<RunAction>::new(
        "run:2".to_string(),
        RunInput {
            mode: RunMode::ApproveAndRun,
            expected_revision: 0,
        },
        ChangeScope {
            project_id: ProjectId::from("project:2".to_string()),
            change_id: ChangeId::from("change:2".to_string()),
        },
    );
    assert!(
        context
            .settle_effect("runtime", EffectState::Applied, None)
            .is_err()
    );
    context.plan_effect("runtime");
    context
        .settle_effect("runtime", EffectState::Applied, None)
        .unwrap();
    assert_eq!(context.effects[0].state, EffectState::Applied);
}
