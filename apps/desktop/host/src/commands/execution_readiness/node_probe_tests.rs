#![cfg(test)]
use super::*;
use sdable_core::node_runtime::{NodeRuntimeConfiguration, NodeRuntimeStatus};
#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "Synchronous fixture root awaits the production async configured-input reader"
)]
fn configured_execution_basis_does_not_probe_a_missing_program() {
    let root = tempfile::tempdir().unwrap();
    let missing = root.path().join("node");
    let mut configuration = NodeRuntimeConfiguration::default();
    configuration.select(Some(missing.clone()));
    assert_eq!(configuration.execution_command().unwrap(), missing);
    assert!(node_execution_basis_for_configuration_blocking(&configuration).is_err());

    let command = std::env::current_exe().unwrap();
    configuration.select(Some(command.clone()));
    assert_eq!(
        node_execution_basis_for_configuration_blocking(&configuration)
            .unwrap()
            .version,
        ""
    );
    let node = NodeRuntimeStatus {
        available: true,
        supported: true,
        command: Some(command.to_string_lossy().into()),
        version: Some("v24.15.0".into()),
        minimum_version: "20.19.0".into(),
        source: Some("selected".into()),
        npm: None,
    };
    configuration.record_discovered(&node);
    let basis = tauri::async_runtime::block_on(node_execution_basis_for_configuration_async(
        configuration.clone(),
    ))
    .unwrap();
    assert_eq!(basis.command, command);
    assert_eq!(basis.version, "v24.15.0");
}

#[test]
fn readiness_cd_empty_service_graph_does_not_create_an_environment_gate() {
    let runtime = sdable_core::runtime::RuntimeStore::default();
    let node = sdable_core::openspec::read_runtime(
        std::path::Path::new("/missing-resources"),
        &sdable_core::node_runtime::NodeRuntimeConfiguration::default(),
    );
    let readiness = execution_readiness_from_observation(
        &ProjectId::from("empty".to_string()),
        &sdable_core::authority::ChangeId::from("empty".to_string()),
        &node,
        &Default::default(),
        &runtime,
    )
    .unwrap();
    assert!(readiness.eligible);
    assert!(readiness.checks.is_empty());
}
