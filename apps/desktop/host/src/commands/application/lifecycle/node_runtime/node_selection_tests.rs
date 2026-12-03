#![cfg(test)]
use super::*;
use sdable_core::node_runtime::NodeRuntimeConfiguration;

#[test]
fn configured_selection_reuses_input_without_probing_or_a_version() {
    let root = tempfile::tempdir().unwrap();
    let command = root.path().join("missing-node");
    let mut configuration = NodeRuntimeConfiguration::default();
    configuration.select(Some(command.clone()));
    let runtime =
        reuse_confirmed_node_selection(root.path(), &configuration, Some(&command)).unwrap();
    let report = serde_json::to_value(runtime).unwrap();
    assert_eq!(report["node"]["command"].as_str(), command.to_str());
    assert!(report["node"]["version"].is_null());
}
