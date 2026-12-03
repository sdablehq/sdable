#![cfg(test)]
use super::*;

#[test]
fn authentication_recovery_does_not_invalidate_newer_generation() {
    let controller = SessionController::new();
    let old = controller.preparation_generation("codex").unwrap();
    controller.invalidate("codex");
    let current = controller.preparation_generation("codex").unwrap();
    assert!(
        !controller
            .invalidate_if_generation("codex", old, || Ok(()))
            .unwrap()
    );
    assert_eq!(controller.preparation_generation("codex").unwrap(), current);
    assert!(
        controller
            .invalidate_if_generation("codex", current, || Ok(()))
            .unwrap()
    );
    assert_eq!(
        controller.preparation_generation("codex").unwrap(),
        current + 1
    );
}
