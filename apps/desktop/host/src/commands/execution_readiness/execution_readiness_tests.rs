#![cfg(test)]
use super::*;

fn supported_runtime() -> sdable_core::openspec::OpenSpecRuntimeStatus {
    let node = sdable_core::node_runtime::NodeRuntimeStatus {
        available: true,
        supported: true,
        command: Some("/managed/node".into()),
        version: Some("v24.0.0".into()),
        minimum_version: "20.19.0".into(),
        source: Some("test".into()),
        npm: None,
    };
    sdable_core::openspec::OpenSpecRuntimeStatus {
        node: node.clone(),
        execution_basis: Some(sdable_core::node_runtime::NodeExecutionBasis {
            command: "/managed/node".into(),
            version: "v24.0.0".into(),
            digest: "sha256:test".into(),
        }),
        node_candidates: vec![node],
        node_selection: "selected".into(),
        cli_available: true,
        cli_path: Some("/managed/openspec.js".into()),
        cli_version: Some("1.0.0".into()),
    }
}

#[test]
fn one_environment_observation_projects_every_requested_change() {
    let project_id = ProjectId::from("project:test".to_string());
    let change_ids = vec![
        sdable_core::authority::ChangeId::from("change:a".to_string()),
        sdable_core::authority::ChangeId::from("change:b".to_string()),
    ];
    let readiness = execution_readiness_batch_from_observation(
        &project_id,
        &change_ids,
        &supported_runtime(),
        &Default::default(),
        &sdable_core::runtime::RuntimeStore::default(),
    )
    .unwrap();

    assert_eq!(readiness.len(), 2);
    assert!(
        readiness
            .values()
            .all(|item| item.eligible && item.blockers.is_empty())
    );
}
