#![cfg(test)]
use super::*;

#[test]
fn a_visible_provider_notice_upgrades_a_control_update() {
    assert_eq!(
        project_provider_effect(
            AcpSessionUpdateEffect::ControlOnly,
            ProviderObservationChange::Visible,
        ),
        AcpSessionUpdateEffect::VisibleChanged
    );
    assert_eq!(
        project_provider_effect(
            AcpSessionUpdateEffect::ControlOnly,
            ProviderObservationChange::Control,
        ),
        AcpSessionUpdateEffect::ControlOnly,
        "a retry wait remains a transient control hint"
    );
    assert_eq!(
        project_provider_effect(
            AcpSessionUpdateEffect::TextAppended {
                index: 1,
                from: 2
            },
            ProviderObservationChange::Visible,
        ),
        AcpSessionUpdateEffect::VisibleChanged,
        "a notice part cannot be sent as a partial text append"
    );
}
