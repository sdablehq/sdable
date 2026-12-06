#![cfg(test)]
#![cfg(unix)]

use super::tests::{connector, ready_node, runtime_option};
use super::*;
use crate::commands::agent_preparation::tests::{initialize, peer};
use std::path::Path;

fn project(
    metadata: &agents::AgentMetadataCache,
    controller: &crate::agent_runtime::SessionController,
) -> AgentConnectionLayers {
    let attempt = controller.connection_attempt_state("opencode");
    let detail = attempt.as_ref().and_then(|attempt| match attempt {
        crate::agent_runtime::AgentConnectionAttemptState::Failed(error) => {
            Some(error.as_error().to_string())
        }
        _ => None,
    });
    project_connection_layers(
        "opencode",
        false,
        connector("notRequired"),
        metadata.entries.get("opencode").map(|entry| &entry.probe),
        project_agent_connection_state(controller.is_connected("opencode"), attempt.as_ref()),
        detail,
        controller.advertised_auth_methods("opencode"),
        &ready_node(),
        vec![],
        vec![runtime_option("opencode-cli", true)],
        metadata.authentication_inventory("opencode").unwrap(),
        "provider",
        "opencode-cli",
    )
}

fn initialize_and_publish(
    metadata: &mut agents::AgentMetadataCache,
    controller: &crate::agent_runtime::SessionController,
    executable: &Path,
) -> Result<(), sdable_core::error::ErrorInput> {
    controller.begin_connection("opencode");
    let generation = controller.preparation_generation("opencode")?;
    let result = (|| {
        let identity = agents::runtime_identity_for_executable_blocking(
            "opencode",
            executable,
            Path::new("node"),
        )?;
        let prepared = initialize(controller, executable, generation)?;
        assert!(controller.preparation_is_live("opencode", &prepared));
        metadata.record_initialized_runtime(
            "opencode",
            &agents::AgentConfiguration::default(),
            identity,
        )?;
        Ok(())
    })();
    controller.finish_connection("opencode", &result);
    result
}

fn discover(metadata: &mut agents::AgentMetadataCache) {
    let generation = metadata
        .ensure_model_discovery("opencode")
        .unwrap()
        .unwrap();
    let entry = metadata.configured_entry("opencode").unwrap();
    let models = agents::discover_models_with_metadata(
        "opencode",
        &entry.executable_path,
        Some(Path::new("node")),
        Some(entry),
        None,
        agents::ModelDiscoveryBudget::default(),
    );
    assert!(metadata.finish_model_discovery("opencode", generation, models));
    assert!(metadata.usable_entry("opencode").is_ok());
}

#[test]
fn revoked_configuration_recovers_through_explicit_protocol_preparation() {
    let (root, executable) = peer();
    let source = std::fs::read_to_string(&executable).unwrap();
    std::fs::write(&executable, source.replace("v22.20.0", "1.0.0")).unwrap();
    let controller = crate::agent_runtime::SessionController::default();
    let mut metadata = agents::AgentMetadataCache::default();
    metadata.record_authentication(
        "opencode",
        agents::AgentAuthenticationOptionStatus {
            diagnostic: None,
            authentication_id: "provider".into(),
            state: agents::AgentAuthenticationPreparationState::Ready,
            account: None,
            detail: None,
        },
    );
    initialize_and_publish(&mut metadata, &controller, &executable).unwrap();
    discover(&mut metadata);
    let initial = project(&metadata, &controller);
    assert_eq!(initial.capability.state, "ready");
    assert_eq!(initial.next_action, AgentConnectionNextAction::None);

    controller.invalidate("opencode");
    metadata.invalidate_configuration("opencode").unwrap();
    let revoked = project(&metadata, &controller);
    assert_eq!(revoked.connection.state, "disconnected");
    assert_eq!(revoked.capability.state, "unknown");
    assert_eq!(revoked.next_action, AgentConnectionNextAction::Connect);
    assert!(metadata.ensure_model_discovery("opencode").is_err());
    assert!(metadata.begin_model_discovery("opencode").is_err());

    std::fs::write(root.path().join("fail"), "").unwrap();
    let failure = initialize_and_publish(&mut metadata, &controller, &executable).unwrap_err();
    let failed = project(&metadata, &controller);
    assert_eq!(failed.connection.state, "failed");
    assert_eq!(
        failed.connection.detail.as_deref(),
        Some(failure.as_error().to_string().as_str())
    );
    assert_eq!(failed.capability.state, "unknown");
    assert_eq!(failed.next_action, AgentConnectionNextAction::Connect);
    assert!(metadata.configured_entry("opencode").is_err());
    assert!(metadata.ensure_model_discovery("opencode").is_err());
    assert!(metadata.usable_entry("opencode").is_err());

    std::fs::remove_file(root.path().join("fail")).unwrap();
    initialize_and_publish(&mut metadata, &controller, &executable).unwrap();
    assert!(metadata.configured_entry("opencode").is_ok());
    assert!(metadata.usable_entry("opencode").is_err());
    discover(&mut metadata);
    let recovered = project(&metadata, &controller);
    assert_eq!(recovered.connection.state, "connected");
    assert_eq!(recovered.capability.state, "ready");
    assert_eq!(recovered.next_action, AgentConnectionNextAction::None);
    assert_eq!(
        std::fs::read_to_string(root.path().join("initializations"))
            .unwrap()
            .lines()
            .count(),
        3
    );
    controller.invalidate("opencode");
    controller
        .request_close_agent_connections(std::time::Duration::from_secs(2))
        .unwrap();
}
