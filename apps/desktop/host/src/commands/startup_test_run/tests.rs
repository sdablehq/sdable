#![cfg(test)]
use super::*;
#[test]
fn quick_setup_failure_and_cleanup_preserve_source_stage() {
    assert_eq!(
        failed_phase(
            "SDABLE_SERVICE_SETUP_FAILED:2",
            Some("cleanup"),
            SetupTestPhase::Start
        ),
        SetupTestPhase::Setup
    );
    assert_eq!(
        failed_phase("unavailable", Some("readiness"), SetupTestPhase::Start),
        SetupTestPhase::Readiness
    );
    assert_eq!(
        failed_phase("timeout", Some("cleanup"), SetupTestPhase::Readiness),
        SetupTestPhase::Readiness
    );
}
