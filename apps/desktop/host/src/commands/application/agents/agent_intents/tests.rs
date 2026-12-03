#![cfg(test)]
use super::*;
use sdable_core::session::AgentTrigger;

#[test]
fn ordinary_ipc_cannot_claim_governed_execution_or_review() {
    for trigger in [
        AgentTrigger::ApproveAndRun,
        AgentTrigger::Run,
        AgentTrigger::Rerun,
        AgentTrigger::EvidenceReview,
    ] {
        assert!(require_human_trigger(trigger).is_err());
    }
    for trigger in [
        AgentTrigger::ProjectAssistant,
        AgentTrigger::ChangesNewSession,
        AgentTrigger::ChangeNewSession,
        AgentTrigger::RefinePlan,
        AgentTrigger::DraftDefinition,
        AgentTrigger::SpecsNewSession,
        AgentTrigger::PrinciplesNewSession,
        AgentTrigger::GuideNewSession,
        AgentTrigger::SettingsNewSession,
    ] {
        assert!(require_human_trigger(trigger).is_ok());
    }
    assert!(execution_trigger("thinking").is_err());
    assert_eq!(execution_trigger("rerun").unwrap(), AgentTrigger::Rerun);
}

#[test]
fn settings_input_cannot_supply_runtime_authority() {
    let mut selection = serde_json::json!({"agent":"codex","model":"model","reasoningEffort":null,"serviceTier":null});
    assert!(
        !serde_json::from_value::<SelectionInput>(selection.clone())
            .unwrap()
            .revalidate
    );
    selection["revalidate"] = true.into();
    assert!(
        serde_json::from_value::<SelectionInput>(selection.clone())
            .unwrap()
            .revalidate
    );
    selection["runtimeFingerprint"] = serde_json::json!({"agent":"codex","runtime":"forged"});
    assert!(serde_json::from_value::<SelectionInput>(selection).is_err());

}

#[test]
fn settings_input_distinguishes_a_missing_worker_preference_from_an_explicit_choice() {
    let decode = |value: serde_json::Value| {
        serde_json::from_value::<SettingsInput>(value)
            .unwrap()
            .reuse_worker
    };
    assert_eq!(
        decode(serde_json::json!({"selection":null,"prompt":null,"preferSubagents":false})),
        None
    );
    assert_eq!(
        decode(serde_json::json!({"selection":null,"prompt":null,"preferSubagents":false,"reuseWorker":false})),
        Some(false)
    );
    assert_eq!(
        decode(serde_json::json!({"selection":null,"prompt":null,"preferSubagents":false,"reuseWorker":true})),
        Some(true)
    );
}
