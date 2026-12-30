#![cfg(test)]

use super::*;

fn identity(version: &str) -> AgentRuntimeIdentity {
    AgentRuntimeIdentity {
        executable_path: "/fixture/codex".into(),
        version: version.into(),
        version_major: version_major(version),
    }
}

fn configured() -> AgentMetadataCache {
    let mut metadata = AgentMetadataCache::default();
    metadata
        .record_initialized_runtime("codex", &AgentConfiguration::default(), identity("0.155.0"))
        .unwrap();
    metadata
}

fn catalog() -> Vec<AgentModelOption> {
    vec![AgentModelOption {
        provider_id: None,
        id: "current-model".into(),
        name: "Current model".into(),
        description: None,
        is_default: true,
        input_modalities: vec!["text".into()],
        image_input: Default::default(),
        default_reasoning_effort: None,
        supported_reasoning_efforts: vec![],
        default_service_tier: None,
        supported_service_tiers: vec![],
    }]
}

#[test]
fn authentication_and_models_do_not_qualify_an_incomplete_conversation_contract() {
    use crate::agents::intents::{
        IntentSelection, IntentSelectionStatus, selection_status, validate_selection,
    };

    let mut metadata = configured();
    let discovery = metadata.ensure_model_discovery("codex").unwrap().unwrap();
    assert!(metadata.finish_model_discovery("codex", discovery, Ok(catalog())));
    let selection = IntentSelection {
        agent: "codex".into(),
        model: "current-model".into(),
        reasoning_effort: None,
        service_tier: None,
        managed_execution_permission: None,
        runtime_fingerprint: metadata.entries["codex"].runtime_fingerprint.clone(),
    };
    assert!(matches!(
        selection_status(&selection, &metadata),
        IntentSelectionStatus::Qualified
    ));

    let probe = &mut metadata.entries.get_mut("codex").unwrap().probe;
    probe.account_signed_in = true;
    probe.account_authentication_checked = true;
    probe.authenticated = true;
    probe.chat_capable = false;
    assert_eq!(probe.state, AgentProbeState::Ready);
    assert_eq!(
        metadata.model_discovery["codex"].state,
        ModelDiscoveryState::Ready
    );
    assert_eq!(
        metadata.initialization_state("codex"),
        AgentInitializationState::Unconfigured
    );
    let refusal = validate_selection(&selection, &metadata).unwrap_err();
    assert!(refusal.is_rejection());
    assert!(
        refusal
            .as_error()
            .to_string()
            .contains("verified conversational configuration")
    );
    assert!(matches!(
        selection_status(&selection, &metadata),
        IntentSelectionStatus::Unavailable { .. }
    ));
}

#[test]
fn startup_catalog_finishes_before_connection_and_stays_ready() {
    let mut metadata = configured();
    let startup = metadata.ensure_model_discovery("codex").unwrap().unwrap();
    assert!(metadata.finish_model_discovery("codex", startup, Ok(catalog())));

    metadata
        .record_initialized_runtime("codex", &AgentConfiguration::default(), identity("0.155.0"))
        .unwrap();
    assert_eq!(metadata.ensure_model_discovery("codex").unwrap(), None);
    assert_eq!(
        metadata.initialization_state("codex"),
        AgentInitializationState::Ready
    );
    assert_eq!(
        metadata.usable_entry("codex").unwrap().models[0].id,
        "current-model"
    );

    let refresh = metadata.begin_model_discovery("codex").unwrap().unwrap();
    assert!(metadata.usable_entry("codex").is_err());
    assert!(metadata.finish_model_discovery("codex", refresh, Ok(catalog())));
}

#[test]
fn connection_finishes_before_startup_discovery_and_both_share_loading() {
    let mut metadata = configured();
    let startup = metadata.ensure_model_discovery("codex").unwrap().unwrap();
    metadata
        .record_initialized_runtime("codex", &AgentConfiguration::default(), identity("0.155.0"))
        .unwrap();
    assert_eq!(metadata.ensure_model_discovery("codex").unwrap(), None);
    assert_eq!(metadata.begin_model_discovery("codex").unwrap(), None);
    assert_eq!(
        metadata.initialization_state("codex"),
        AgentInitializationState::Initializing
    );
    assert!(metadata.finish_model_discovery("codex", startup, Ok(catalog())));
    assert!(metadata.usable_entry("codex").is_ok());
}

#[test]
fn connection_does_not_retry_failed_discovery_but_explicit_refresh_recovers() {
    let mut metadata = configured();
    let startup = metadata.ensure_model_discovery("codex").unwrap().unwrap();
    assert!(metadata.finish_model_discovery("codex", startup, Err("provider unavailable".into())));
    metadata
        .record_initialized_runtime("codex", &AgentConfiguration::default(), identity("0.155.0"))
        .unwrap();
    assert_eq!(metadata.ensure_model_discovery("codex").unwrap(), None);
    assert_eq!(
        metadata.initialization_state("codex"),
        AgentInitializationState::Failed
    );
    assert_eq!(
        metadata
            .usable_entry("codex")
            .unwrap_err()
            .as_error()
            .to_string(),
        "provider unavailable"
    );

    let retry = metadata.begin_model_discovery("codex").unwrap().unwrap();
    assert!(metadata.finish_model_discovery("codex", retry, Ok(catalog())));
    assert_eq!(
        metadata.initialization_state("codex"),
        AgentInitializationState::Ready
    );
}

#[test]
fn runtime_identity_change_invalidates_ready_and_rejects_old_success_or_failure() {
    let mut metadata = configured();
    let first = metadata.ensure_model_discovery("codex").unwrap().unwrap();
    metadata.finish_model_discovery("codex", first, Ok(catalog()));
    metadata
        .record_initialized_runtime("codex", &AgentConfiguration::default(), identity("0.156.0"))
        .unwrap();
    assert!(metadata.usable_entry("codex").is_err());
    let stale = metadata.ensure_model_discovery("codex").unwrap().unwrap();
    metadata
        .record_initialized_runtime("codex", &AgentConfiguration::default(), identity("0.157.0"))
        .unwrap();
    let current = metadata.ensure_model_discovery("codex").unwrap().unwrap();
    assert!(!metadata.finish_model_discovery("codex", stale, Ok(catalog())));
    assert!(!metadata.finish_model_discovery("codex", stale, Err("old failure".into())));
    assert!(metadata.finish_model_discovery("codex", current, Ok(catalog())));
    assert_eq!(metadata.usable_entry("codex").unwrap().version, "0.157.0");
}

#[test]
fn configuration_invalidation_requires_initialization_and_rejects_stale_results() {
    let mut metadata = configured();
    let stale = metadata.ensure_model_discovery("codex").unwrap().unwrap();
    metadata.invalidate_configuration("codex").unwrap();
    assert!(metadata.ensure_model_discovery("codex").is_err());
    assert!(metadata.begin_model_discovery("codex").is_err());
    metadata
        .record_initialized_runtime("codex", &AgentConfiguration::default(), identity("0.155.0"))
        .unwrap();
    let current = metadata.ensure_model_discovery("codex").unwrap().unwrap();
    assert!(!metadata.finish_model_discovery("codex", stale, Err("old credentials".into())));
    assert!(metadata.finish_model_discovery("codex", current, Err("current failure".into())));
    assert_eq!(metadata.ensure_model_discovery("codex").unwrap(), None);
    metadata.invalidate_configuration("codex").unwrap();
    assert!(metadata.ensure_model_discovery("codex").is_err());
    metadata
        .record_initialized_runtime("codex", &AgentConfiguration::default(), identity("0.155.0"))
        .unwrap();
    let next = metadata.ensure_model_discovery("codex").unwrap().unwrap();
    assert!(metadata.finish_model_discovery("codex", next, Ok(catalog())));
    assert!(metadata.usable_entry("codex").is_ok());
}

#[test]
fn custom_program_configuration_change_requires_initialization_of_the_selected_program() {
    let mut configuration = AgentConfiguration::default();
    configuration.custom_agents.push(CustomAgentDefinition {
        id: "custom".into(),
        name: "Custom Agent".into(),
        program: "/fixture/custom-a".into(),
        args: vec![],
        env: BTreeMap::new(),
    });
    let mut metadata = AgentMetadataCache::default();
    let mut runtime = identity("1.0.0");
    runtime.executable_path = configuration.custom_agents[0].program.clone();
    metadata
        .record_initialized_runtime("custom", &configuration, runtime)
        .unwrap();
    let old = metadata.begin_model_discovery("custom").unwrap().unwrap();
    configuration.custom_agents[0].program = "/fixture/custom-b".into();
    metadata.invalidate_configuration("custom").unwrap();
    assert!(metadata.configured_entry("custom").is_err());
    assert!(metadata.ensure_model_discovery("custom").is_err());
    assert!(metadata.begin_model_discovery("custom").is_err());

    let mut runtime = identity("1.0.0");
    runtime.executable_path = configuration.custom_agents[0].program.clone();
    metadata
        .record_initialized_runtime("custom", &configuration, runtime)
        .unwrap();
    let current = metadata.ensure_model_discovery("custom").unwrap().unwrap();
    assert!(!metadata.finish_model_discovery("custom", old, Ok(catalog())));
    assert!(!metadata.finish_model_discovery("custom", old, Err("old custom failure".into())));
    assert!(metadata.finish_model_discovery("custom", current, Ok(catalog())));
    assert_eq!(
        metadata.usable_entry("custom").unwrap().executable_path,
        configuration.custom_agents[0].program
    );

    configuration.custom_agents.clear();
    metadata.invalidate_configuration("custom").unwrap();
    assert!(metadata.configured_entry("custom").is_err());
    metadata
        .invalidate_configuration("new-uninitialized-custom")
        .unwrap();
    assert!(
        metadata
            .ensure_model_discovery("new-uninitialized-custom")
            .is_err()
    );
}

#[test]
fn authentication_requirement_settles_only_current_generation_and_blocks_use() {
    let mut metadata = configured();
    let stale = metadata.begin_model_discovery("codex").unwrap().unwrap();
    metadata.invalidate_models("codex");
    let current = metadata.begin_model_discovery("codex").unwrap().unwrap();
    let auth = || crate::agents::authentication_required(ErrorInput::message("login required"));
    assert!(!metadata.finish_model_discovery("codex", stale, Err(auth())));
    assert!(metadata.finish_model_discovery("codex", current, Err(auth())));
    assert_eq!(
        metadata.initialization_state("codex"),
        AgentInitializationState::AuthenticationRequired
    );
    assert!(metadata.usable_entry("codex").is_err());
    let retry = metadata.begin_model_discovery("codex").unwrap().unwrap();
    assert!(metadata.finish_model_discovery("codex", retry, Ok(catalog())));
    assert_eq!(
        metadata.initialization_state("codex"),
        AgentInitializationState::Ready
    );
}

#[test]
fn authentication_with_handling_failure_remains_failed() {
    let mut metadata = configured();
    let generation = metadata.begin_model_discovery("codex").unwrap().unwrap();
    let primary = crate::agents::authentication_required(ErrorInput::message("login required"));
    let mut scoped = sdable_core::error::ErrorScope::named("refresh_agent_models").capture(primary);
    scoped.handling_failed(
        sdable_core::error::ErrorScope::named("refresh_agent_models").message("cleanup failed"),
    );
    assert!(metadata.finish_model_discovery("codex", generation, Err(scoped.into())));
    assert_eq!(
        metadata.initialization_state("codex"),
        AgentInitializationState::Failed
    );
    assert!(metadata.model_discovery["codex"].diagnostic.is_some());
}

#[test]
fn custom_inventory_uses_current_definition_without_fabricating_account() {
    let mut configuration = AgentConfiguration::default();
    configuration.custom_agents.push(CustomAgentDefinition {
        id: "custom".into(),
        name: "Custom".into(),
        program: "/fixture/custom".into(),
        args: vec![],
        env: BTreeMap::new(),
    });
    let mut metadata = AgentMetadataCache::default();
    metadata.definitions = integration_definitions_for(&configuration);
    let inventory = metadata.authentication_inventory("custom").unwrap();
    assert_eq!(inventory.len(), 1);
    assert_eq!(inventory[0].authentication_id, "provider");
    assert_eq!(
        inventory[0].state,
        AgentAuthenticationPreparationState::Unchecked
    );
}

#[test]
fn authentication_observation_closes_ready_catalog_and_recovery_requires_discovery() {
    let mut metadata = configured();
    let generation = metadata.begin_model_discovery("codex").unwrap().unwrap();
    assert!(metadata.finish_model_discovery("codex", generation, Ok(catalog())));
    let status = |state, diagnostic| AgentAuthenticationOptionStatus {
        authentication_id: "account".into(),
        state,
        account: None,
        detail: None,
        diagnostic,
    };
    metadata.settle_authentication(
        "codex",
        status(AgentAuthenticationPreparationState::Missing, None),
    );
    assert_eq!(
        metadata.initialization_state("codex"),
        AgentInitializationState::AuthenticationRequired
    );
    assert!(metadata.usable_entry("codex").is_err());
    metadata.settle_authentication(
        "codex",
        status(AgentAuthenticationPreparationState::Ready, None),
    );
    assert_eq!(
        metadata.initialization_state("codex"),
        AgentInitializationState::Initializing
    );
    let generation = metadata.begin_model_discovery("codex").unwrap().unwrap();
    assert!(metadata.finish_model_discovery("codex", generation, Ok(catalog())));
    assert!(metadata.usable_entry("codex").is_ok());
    metadata.settle_authentication(
        "codex",
        status(
            AgentAuthenticationPreparationState::Error,
            Some(ErrorInput::message("probe failed")),
        ),
    );
    assert_eq!(
        metadata.initialization_state("codex"),
        AgentInitializationState::AuthenticationRequired
    );
    assert!(metadata.usable_entry("codex").is_err());
    assert!(metadata.model_discovery["codex"].diagnostic.is_none());
    assert_eq!(
        metadata.authentication_inventory("codex").unwrap()[0]
            .diagnostic
            .as_ref()
            .unwrap()
            .as_error()
            .to_string(),
        "probe failed"
    );
    assert!(metadata.begin_model_discovery("codex").unwrap().is_some());
}

#[test]
fn unconfirmed_authentication_does_not_claim_success_or_report_failure() {
    let mut metadata = configured();
    metadata.invalidate_models("codex");
    metadata.settle_authentication(
        "codex",
        AgentAuthenticationOptionStatus {
            authentication_id: "account".into(),
            state: AgentAuthenticationPreparationState::Unchecked,
            account: None,
            detail: None,
            diagnostic: None,
        },
    );
    assert_eq!(
        metadata.initialization_state("codex"),
        AgentInitializationState::AuthenticationRequired
    );
    assert_eq!(
        metadata.authentication_observations["codex"]["account"].state,
        AgentAuthenticationPreparationState::Unchecked
    );
    assert!(metadata.model_discovery["codex"].diagnostic.is_none());
    assert!(metadata.begin_model_discovery("codex").unwrap().is_some());
}

#[test]
fn changing_program_drops_the_old_account_but_keeps_keychain_presence() {
    let mut metadata = configured();
    for (id, state) in [
        ("account", AgentAuthenticationPreparationState::Error),
        ("api-key", AgentAuthenticationPreparationState::Ready),
    ] {
        metadata.record_authentication(
            "codex",
            AgentAuthenticationOptionStatus {
                authentication_id: id.into(),
                state,
                account: None,
                detail: None,
                diagnostic: None,
            },
        );
    }
    let entry = metadata.entries.get_mut("codex").unwrap();
    entry.probe.account_authentication_checked = true;
    entry.probe.account_signed_in = true;
    metadata.invalidate_configuration("codex").unwrap();
    metadata.invalidate_runtime_account("codex");
    let statuses = metadata.authentication_inventory("codex").unwrap();
    assert_eq!(
        statuses
            .iter()
            .find(|s| s.authentication_id == "account")
            .unwrap()
            .state,
        AgentAuthenticationPreparationState::Unchecked
    );
    assert_eq!(
        metadata.authentication_observations["codex"]["api-key"].state,
        AgentAuthenticationPreparationState::Ready
    );
}
