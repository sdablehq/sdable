#![cfg(test)]
use super::*;

#[test]
fn built_in_steering_integration_is_explicit() {
    let definitions = integration_definitions();
    let conversational = definitions
        .iter()
        .filter(|item| item.mode == AgentIntegrationMode::Conversational)
        .filter(|item| item.adapter != "sdk-contract")
        .map(|item| (item.adapter.as_str(), item.steering))
        .collect::<Vec<_>>();
    assert_eq!(
        conversational,
        vec![
            ("claude", AgentSteeringIntegration::NativeBoundary),
            ("codex", AgentSteeringIntegration::NativeBoundary),
            ("opencode", AgentSteeringIntegration::NativeBoundary),
            ("cursor", AgentSteeringIntegration::NativeBoundary),
        ]
    );
}

#[test]
fn runtime_shape_is_owned_by_each_agent_definition() {
    let definitions = integration_definitions();
    let codex = definitions
        .iter()
        .find(|item| item.adapter == "codex")
        .unwrap();
    assert_eq!(codex.runtime_options.len(), 2);
    assert!(
        codex
            .runtime_options
            .iter()
            .all(|option| option.runtime_contract == "codex-app-server-acp")
    );
    let cursor = definitions
        .iter()
        .find(|item| item.adapter == "cursor")
        .unwrap();
    assert_eq!(
        cursor
            .runtime_options
            .iter()
            .map(|item| item.id.as_str())
            .collect::<Vec<_>>(),
        vec!["cursor-sdk"]
    );
    assert_eq!(
        cursor.connection_protocol.as_ref().map(|value| value.kind),
        Some(AgentConnectionProtocolKind::OfficialSdk)
    );
}

#[test]
fn capability_definition_separates_auth_inventory_from_protocol_delivery() {
    let definitions = integration_definitions();
    let codex = definitions
        .iter()
        .find(|item| item.adapter == "codex")
        .unwrap();
    assert_eq!(codex.authentication_options.len(), 2);
    assert_eq!(
        codex.authentication_options[0].credential_kind,
        AgentCredentialKind::Account
    );
    assert_eq!(
        codex.authentication_options[1].credential_kind,
        AgentCredentialKind::ApiKey
    );
    assert_eq!(
        codex
            .connection_protocol
            .as_ref()
            .map(|value| value.delivery),
        Some(AgentConnectionProtocolDelivery::Managed)
    );

    let cursor = definitions
        .iter()
        .find(|item| item.adapter == "cursor")
        .unwrap();
    assert_eq!(cursor.authentication_options.len(), 1);
    assert_eq!(
        cursor
            .connection_protocol
            .as_ref()
            .map(|value| value.delivery),
        Some(AgentConnectionProtocolDelivery::Native)
    );

    let deepseek = definitions
        .iter()
        .find(|item| item.adapter == "deepseek")
        .unwrap();
    assert!(deepseek.connection_protocol.is_none());
}

#[test]
fn authentication_selection_accepts_an_unprepared_supported_option() {
    let mut configuration = AgentConfiguration::default();
    set_authentication_selection(&mut configuration, "codex", "api-key").unwrap();
    assert_eq!(
        configuration
            .authentication_selections
            .get("codex")
            .map(String::as_str),
        Some("api-key")
    );
}

fn custom(id: &str, program: &str) -> crate::agents::CustomAgentDefinition {
    crate::agents::CustomAgentDefinition {
        id: id.into(),
        name: "My Agent".into(),
        program: std::path::PathBuf::from(program),
        args: vec!["--acp".into()],
        env: std::collections::BTreeMap::new(),
    }
}

#[test]
fn custom_agent_validation_rejects_reserved_ids_relative_programs_and_duplicates() {
    assert!(crate::agents::validate_custom_agents(&[custom("codex", "/opt/agent")]).is_err());
    assert!(crate::agents::validate_custom_agents(&[custom("my-agent", "agent")]).is_err());
    assert!(
        crate::agents::validate_custom_agents(&[
            custom("my-agent", "/opt/agent"),
            custom("my-agent", "/opt/other"),
        ])
        .is_err()
    );
    let mut blank = custom("my-agent", "/opt/agent");
    blank.name = "  ".into();
    assert!(crate::agents::validate_custom_agents(&[blank]).is_err());
    assert!(crate::agents::validate_custom_agents(&[custom("my-agent", "/opt/agent")]).is_ok());
}

#[test]
fn custom_agents_join_the_agent_list_without_provider_extensions() {
    let mut configuration = AgentConfiguration::default();
    assert!(
        integration_definitions_for(&configuration)
            .iter()
            .all(|definition| definition.adapter != "my-agent")
    );

    configuration.custom_agents = vec![custom("my-agent", "/opt/agent")];
    let definitions = integration_definitions_for(&configuration);
    let custom_definition = definitions
        .iter()
        .find(|definition| definition.adapter == "my-agent")
        .expect("custom Agent joins the list");
    assert_eq!(custom_definition.mode, AgentIntegrationMode::Conversational);
    assert_eq!(
        custom_definition
            .connection_protocol
            .as_ref()
            .map(|protocol| protocol.delivery),
        Some(AgentConnectionProtocolDelivery::Native)
    );
    assert_eq!(custom_definition.authentication_options.len(), 1);
}

#[test]
fn login_failure_refresh_is_declared_by_the_authentication_owner() {
    let definitions = integration_definitions();
    assert!(definition("cursor").unwrap().refresh_after_login_failure);
    assert!(
        definitions
            .iter()
            .filter(|item| item.adapter != "cursor")
            .all(|item| !item.refresh_after_login_failure)
    );
    assert!(
        !custom_integration_definition(&CustomAgentDefinition {
            id: "custom".into(),
            name: "Custom".into(),
            program: "custom".into(),
            args: vec![],
            env: Default::default(),
        })
        .refresh_after_login_failure
    );
}
