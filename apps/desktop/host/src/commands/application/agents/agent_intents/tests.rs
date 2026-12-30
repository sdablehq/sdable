#![cfg(test)]
use super::*;
use sdable_core::session::AgentTrigger;

#[test]
fn unregistered_selection_can_only_be_preserved_in_its_original_intent() {
    let approved = Some(agents::AgentPermissionMode::RequestApproval);
    let saved = |agent: &str, permission| IntentSelection {
        agent: agent.into(),
        model: "fixture".into(),
        reasoning_effort: None,
        service_tier: None,
        managed_execution_permission: permission,
        runtime_fingerprint: agents::AgentRuntimeFingerprint {
            agent: agent.into(),
            runtime: "fixture".into(),
        },
    };
    let mut current = AgentIntentConfiguration::default();
    current.default_selections.push(saved("codex", approved));
    current.default_selections.push(saved("removed", approved));
    for (intent, permission) in [
        (AgentIntent::Discuss, None),
        (AgentIntent::Execute, approved),
    ] {
        current.intents.insert(
            intent,
            IntentSettings {
                selection: Some(saved("removed", permission)),
                ..Default::default()
            },
        );
    }
    let connection = agents::AgentConfiguration::default();
    let metadata = agents::AgentMetadataCache::default();
    let resolve = |intent, revalidate, add_default, execute_permission| {
        let row = |agent: &str, permission| SelectionInput {
            agent: agent.into(),
            model: "fixture".into(),
            reasoning_effort: None,
            service_tier: None,
            managed_execution_permission: permission,
            revalidate: false,
        };
        let mut default_selections = vec![row("codex", approved), row("removed", approved)];
        if add_default {
            default_selections.push(row("removed", approved));
        }
        let settings = SettingsInput {
            selection: Some(SelectionInput {
                revalidate,
                ..row("removed", None)
            }),
            prompt: Some("updated".into()),
            prefer_subagents: false,
            reuse_worker: None,
            observation: None,
        };
        let execute = SettingsInput {
            selection: Some(row("removed", execute_permission)),
            prompt: None,
            prefer_subagents: false,
            reuse_worker: None,
            observation: None,
        };
        resolve_settings(
            ConfigurationInput {
                default_selections,
                intents: BTreeMap::from([(intent, settings), (AgentIntent::Execute, execute)]),
                subagent_model_preference: None,
            },
            &current,
            &connection,
            &metadata,
        )
    };
    let kept = resolve(AgentIntent::Discuss, false, false, approved).unwrap();
    assert_eq!(kept.prompt(AgentIntent::Discuss), "updated");
    assert_eq!(kept.default_selections, current.default_selections);
    assert_eq!(
        kept.intents[&AgentIntent::Execute].selection,
        current.intents[&AgentIntent::Execute].selection
    );
    assert!(
        kept.resolve(
            AgentIntent::Execute,
            &metadata,
            Some(&connection),
            |_, _| Ok(())
        )
        .selection
        .is_none()
    );
    assert_eq!(
        kept.intents[&AgentIntent::Discuss].selection,
        current.intents[&AgentIntent::Discuss].selection
    );
    for result in [
        resolve(AgentIntent::Draft, false, false, approved),
        resolve(AgentIntent::Discuss, true, false, approved),
        resolve(AgentIntent::Discuss, false, true, approved),
        resolve(
            AgentIntent::Discuss,
            false,
            false,
            Some(agents::AgentPermissionMode::FullAccess),
        ),
    ] {
        assert!(
            result
                .unwrap_err()
                .as_error()
                .to_string()
                .contains("no longer registered")
        );
    }
}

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
        decode(
            serde_json::json!({"selection":null,"prompt":null,"preferSubagents":false,"reuseWorker":false})
        ),
        Some(false)
    );
    assert_eq!(
        decode(
            serde_json::json!({"selection":null,"prompt":null,"preferSubagents":false,"reuseWorker":true})
        ),
        Some(true)
    );
}
