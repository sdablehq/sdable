#![cfg(test)]
use super::*;

fn published_entry(root: &Path) -> (PathBuf, ArtifactRecord) {
    let relative = "node_modules/@agentclientprotocol/codex-acp/dist/index.js";
    let entry = root.join(relative);
    fs::create_dir_all(entry.parent().unwrap()).unwrap();
    fs::write(&entry, "// published connector fixture").unwrap();
    let record = ArtifactRecord {
        package: "@agentclientprotocol/codex-acp".into(),
        version: "1.12.0-sdable.4".into(),
        entry: relative.into(),
        sha256: artifact_digest(&entry).unwrap(),
    };
    fs::write(
        artifact_record_path(root),
        serde_json::to_vec(&record).unwrap(),
    )
    .unwrap();
    (entry, record)
}

#[test]
fn launch_identity_survives_missing_history_without_manufacturing_evidence() {
    let root = tempfile::tempdir().unwrap();
    let (entry, _) = published_entry(root.path());
    let material = launch_material(&entry, "codex").unwrap().unwrap();
    assert_eq!(material.package, "@agentclientprotocol/codex-acp");
    assert_eq!(material.version, "1.12.0-sdable.4");
    assert!(material.support.is_none());
    assert!(!root.path().join("support.json").exists());
    assert!(launch_material(&entry, "claude").is_err());
}

#[test]
fn launch_reads_support_for_the_recorded_material_identity() {
    let root = tempfile::tempdir().unwrap();
    let (entry, record) = published_entry(root.path());
    let mut support = ConnectorCandidate {
        adapter: "codex".into(),
        package: record.package.clone(),
        version: record.version.clone(),
        source: "fixture:installed".into(),
        catalog_sha256: "historical-directory".into(),
        integrity: "fixture:archive-integrity".into(),
        upstream_version: None,
        selected_client: None,
        verified_against: None,
    };
    publish_installed_support(root.path(), &support).unwrap();
    assert_eq!(
        launch_material(&entry, "codex").unwrap().unwrap().support,
        Some(support.clone())
    );
    support.version = "1.12.0-sdable.3".into();
    fs::write(
        root.path().join("support.json"),
        serde_json::to_vec(&InstalledSupport {
            schema_version: 1,
            candidate: support,
        })
        .unwrap(),
    )
    .unwrap();
    assert!(launch_material(&entry, "codex").is_err());
}
