#![cfg(test)]
use super::*;
fn response(path: &str, before: Option<&str>) -> PreviewIntegrationResponse {
    PreviewIntegrationResponse {
        protocol_version: 1,
        plan: PreviewIntegrationPlan {
            status: "changesRequired".into(),
            revision: "review:1".into(),
            additions: vec![],
            changes: vec![PreviewIntegrationChange {
                path: path.into(),
                operation: if before.is_some() { "modify" } else { "create" }.into(),
                patch: "review".into(),
            }],
            reason: None,
        },
        mutations: vec![PreviewIntegrationMutation {
            path: path.into(),
            before: before.map(str::to_string),
            after: "new".into(),
        }],
    }
}
#[test]
fn bundle_writes_require_current_material_and_selected_scope() {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("file"), "old").unwrap();
    let request = PreviewIntegrationRequest {
        protocol_version: 1,
        project_root: root.path().into(),
        working_directory: ".".into(),
    };
    assert!(validate(&request, &response("file", Some("old"))).is_ok());
    assert!(validate(&request, &response("file", Some("stale"))).is_err());
    assert!(validate(&request, &response("../outside", None)).is_err());
    let mut hidden = response("file", Some("old"));
    hidden.plan.changes.clear();
    assert!(validate(&request, &hidden).is_err());
    assert_eq!(
        std::fs::read_to_string(root.path().join("file")).unwrap(),
        "old"
    );
}
#[test]
fn source_scenarios_preserve_files_and_explicit_retry_recovers() {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("file"), "old").unwrap();
    let request = PreviewIntegrationRequest {
        protocol_version: 1,
        project_root: root.path().into(),
        working_directory: ".".into(),
    };
    let mut invalid = response("file", Some("old"));
    invalid.protocol_version = 9;
    let protocol = validate(&request, &invalid).unwrap_err();
    let stale = validate(&request, &response("file", Some("stale"))).unwrap_err();
    let outside = validate(&request, &response("../outside", None)).unwrap_err();
    assert_eq!(
        protocol.diagnostic_data()["scenario"],
        "integration.protocol"
    );
    assert_eq!(
        stale.diagnostic_data()["scenario"],
        "integration.staleMaterial"
    );
    assert_eq!(
        outside.diagnostic_data()["scenario"],
        "integration.unsafePath"
    );
    assert_ne!(protocol.code, stale.code);
    assert_ne!(stale.code, outside.code);
    assert_eq!(
        std::fs::read_to_string(root.path().join("file")).unwrap(),
        "old"
    );
    let repaired = validate(&request, &response("file", Some("old"))).unwrap();
    assert_eq!(repaired.len(), 1);
    assert_eq!(
        std::fs::read_to_string(root.path().join("file")).unwrap(),
        "old"
    );
}

#[cfg(unix)]
#[test]
fn dangling_symlink_cannot_create_an_external_file() {
    let root = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    std::os::unix::fs::symlink(outside.path().join("missing"), root.path().join("link")).unwrap();
    let request = PreviewIntegrationRequest {
        protocol_version: 1,
        project_root: root.path().into(),
        working_directory: ".".into(),
    };
    assert!(validate(&request, &response("link", None)).is_err());
    assert!(!outside.path().join("missing").exists());
}
