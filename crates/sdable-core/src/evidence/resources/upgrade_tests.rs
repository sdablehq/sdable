#![cfg(test)]
use super::*;
#[test]
fn prepared_upgrade_recovers_after_partial_publication_and_preserves_originals() {
    let root = tempfile::tempdir().unwrap();
    let resources = root.path().join("evidence.resources");
    let paths = vec![
        root.path().join("evidence.json"),
        root.path().join("actions.json"),
    ];
    let original = serde_json::json!({"kind":"image", "id":"observation", "content":"data:image/png;base64,AQID", "contentHash":hash("data:image/png;base64,AQID"), "admission":"agentProposed"});
    let mut upgraded = original.clone();
    upgrade_value(&mut upgraded, &resources).unwrap();
    let stage = resources.join("inline-upgrade-v1");
    fs::create_dir_all(&stage).unwrap();
    for (index, path) in paths.iter().enumerate() {
        fs::write(
            stage.join(format!("{index}.original")),
            original.to_string(),
        )
        .unwrap();
        fs::write(stage.join(format!("{index}.next")), upgraded.to_string()).unwrap();
        fs::write(
            path,
            if index == 0 {
                upgraded.to_string()
            } else {
                original.to_string()
            },
        )
        .unwrap();
    }
    fs::write(
        stage.join("prepared.json"),
        serde_json::to_vec(&paths).unwrap(),
    )
    .unwrap();
    assert_eq!(
        serde_json::from_slice::<Value>(&fs::read(stage.join("0.original")).unwrap()).unwrap(),
        original
    );
    upgrade_ledgers(&paths, &resources).unwrap();
    for path in &paths {
        assert_eq!(
            serde_json::from_slice::<Value>(&fs::read(path).unwrap()).unwrap(),
            upgraded
        );
    }
    assert!(!stage.exists());
    assert_eq!(upgraded["contentHash"], original["contentHash"]);
    assert_eq!(
        read_from(&resources, upgraded["content"].as_str().unwrap()).unwrap(),
        "data:image/png;base64,AQID"
    );
    let other = root.path().join("other");
    fs::create_dir(&other).unwrap();
    assert!(read_from(&other, upgraded["content"].as_str().unwrap()).is_err());
    upgrade_ledgers(&paths, &resources).unwrap();
}
#[test]
fn malformed_ledger_does_not_publish_any_upgraded_ledger() {
    let root = tempfile::tempdir().unwrap();
    let paths = vec![
        root.path().join("evidence.json"),
        root.path().join("actions.json"),
    ];
    let original = r#"{"kind":"image","content":"data:image/png;base64,AQID"}"#;
    fs::write(&paths[0], original).unwrap();
    fs::write(&paths[1], "invalid").unwrap();
    assert!(upgrade_ledgers(&paths, &root.path().join("evidence.resources")).is_err());
    assert_eq!(fs::read_to_string(&paths[0]).unwrap(), original);
}
#[test]
fn pending_admission_keeps_exact_commit_and_receipt_after_explicit_upgrade() {
    use crate::evidence::*;
    let root = tempfile::tempdir().unwrap();
    let before = EvidenceStore::default();
    let mut after = before.clone();
    let receipt = after
        .submit_evidence(
            &crate::ProjectId::from("p".to_string()),
            &crate::authority::ChangeId::from("c".to_string()),
            &crate::authority::AttemptId::from("a".to_string()),
            None,
            EvidenceInput {
                summary: "Evidence observation".into(),
                kind: EvidenceKind::Image,
                content: "data:image/png;base64,AQID".into(),
            },
            vec![EvidenceBindingInput {
                requirement_key: "r".into(),
                applicability_rationale: "observed".into(),
                limitations: vec![],
            }],
            "basis".into(),
            EvidenceProvenance {
                source: EvidenceSource::AgentReport,
                source_action_execution: None,
            },
            "submission".into(),
        )
        .unwrap();
    let mut value = serde_json::to_value(&after).unwrap();
    upgrade_value(&mut value, root.path()).unwrap();
    let restored: EvidenceStore = serde_json::from_value(value).unwrap();
    let upgraded = restored.submission_receipt("submission").unwrap();
    assert_eq!(upgraded.evidence.id, receipt.evidence.id);
    assert_eq!(
        upgraded.evidence.content_hash,
        receipt.evidence.content_hash
    );
    assert_eq!(upgraded.bindings, receipt.bindings);
    assert_eq!(
        read_from(root.path(), &upgraded.evidence.content).unwrap(),
        receipt.evidence.content
    );
}
