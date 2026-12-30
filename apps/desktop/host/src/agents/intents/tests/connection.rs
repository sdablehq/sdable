#![cfg(test)]

use super::*;

#[test]
fn authentication_loss_explains_fallback_without_rebinding_an_admitted_selection() {
    let mut configuration = configuration();
    let mut catalog = catalog();
    let admitted = configuration
        .resolve(AgentIntent::Discuss, &catalog, None, |_, _| Ok(()))
        .selection
        .unwrap();
    catalog.require_authentication("first");
    let fallback = configuration.resolve(AgentIntent::Discuss, &catalog, None, |_, _| Ok(()));
    assert_eq!(fallback.selection.unwrap().agent, "second");
    assert_eq!(fallback.rejections[0].agent, "first");
    assert_eq!(
        fallback.rejections[0].reason,
        RejectionReason::Authentication
    );
    configuration.intents.insert(
        AgentIntent::Discuss,
        IntentSettings {
            selection: Some(selection("first")),
            ..Default::default()
        },
    );
    let blocked = configuration.resolve(AgentIntent::Discuss, &catalog, None, |_, _| Ok(()));
    assert!(blocked.selection.is_none());
    assert_eq!(blocked.rejections.len(), 1);
    assert_eq!(
        blocked.rejections[0].reason,
        RejectionReason::Authentication
    );
    assert_eq!(admitted.agent, "first");
}

#[test]
fn persisted_missing_account_only_blocks_the_selected_credential() {
    use crate::agents::{
        AgentAuthenticationOptionStatus, AgentAuthenticationPreparationState, AgentConfiguration,
    };
    let mut metadata = AgentMetadataCache::default();
    metadata.record_authentication(
        "codex",
        AgentAuthenticationOptionStatus {
            authentication_id: "account".into(),
            state: AgentAuthenticationPreparationState::Missing,
            account: None,
            detail: None,
            diagnostic: None,
        },
    );
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("metadata.json");
    metadata.persist(&path).unwrap();
    let mut metadata = AgentMetadataCache::load(&path).unwrap();
    let mut connection = AgentConfiguration::default();
    connection
        .authentication_selections
        .insert("codex".into(), "account".into());
    assert_eq!(
        connection_issue("codex", &metadata, Some(&connection)),
        Some(RejectionReason::Authentication)
    );
    metadata
        .authentication_observations
        .get_mut("codex")
        .unwrap()
        .get_mut("account")
        .unwrap()
        .state = AgentAuthenticationPreparationState::Error;
    assert_eq!(
        connection_issue("codex", &metadata, Some(&connection)),
        Some(RejectionReason::AuthenticationCheck)
    );
    connection
        .authentication_selections
        .insert("codex".into(), "api-key".into());
    assert_eq!(
        connection_issue("codex", &metadata, Some(&connection)),
        None
    );
}

#[test]
fn failed_connection_overrides_an_otherwise_usable_catalog_until_repaired() {
    let mut metadata = catalog();
    let config = configuration();
    metadata.connection_warnings.insert(
        "first".into(),
        sdable_core::error::ErrorScope::named("prepare_agent_target")
            .capture(ErrorInput::message("lost connection")),
    );
    let resolve = |cache: &AgentMetadataCache| {
        config.resolve(AgentIntent::Discuss, cache, None, |_, _| Ok(()))
    };
    assert_eq!(resolve(&metadata).selection.unwrap().agent, "second");
    assert_eq!(
        resolve(&metadata).rejections[0].reason,
        RejectionReason::Connection
    );
    metadata.connection_warnings.clear();
    assert_eq!(resolve(&metadata).selection.unwrap().agent, "first");
}
