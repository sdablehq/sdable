#![cfg(test)]
use super::*;
use crate::evidence::EvidenceStore;
const ORIGINAL: &str = "data:image/png;base64,AQID";

fn fixture(directory: &Path) -> (String, std::path::PathBuf) {
    let digest = hash(ORIGINAL);
    let digest = digest.strip_prefix("sha256:").unwrap();
    let path = directory.join(format!("{digest}.image"));
    fs::write(&path, ORIGINAL).unwrap();
    (format!("{PREFIX}{digest}:{}", path.display()), path)
}

#[test]
fn reference_ledger_reopens_without_rehashing_or_rewriting() {
    let root = tempfile::tempdir().unwrap();
    let (reference, _) = fixture(root.path());
    let path = root.path().join("evidence.json");
    let value = serde_json::json!({"evidence":{"image:one":{
        "id":"image:one", "projectId":"project:test", "changeId":"change:test",
        "attemptId":"attempt:test", "kind":"image", "summary":null, "contentHash":hash(ORIGINAL), "content":reference
    }}});
    fs::write(&path, serde_json::to_vec(&value).unwrap()).unwrap();
    let before = fs::read(&path).unwrap();
    for _ in 0..2 {
        let store = EvidenceStore::load(&path).unwrap();
        assert_eq!(store.evidence.values().next().unwrap().content, reference);
        assert_eq!(fs::read(&path).unwrap(), before);
    }
    let mut bad = value;
    bad["evidence"]["image:one"]["contentHash"] = serde_json::json!(hash("wrong"));
    fs::write(&path, serde_json::to_vec(&bad).unwrap()).unwrap();
    assert!(
        EvidenceStore::load(&path)
            .unwrap_err()
            .to_string()
            .contains("hash mismatch")
    );
}

#[test]
fn originals_validate_content_directory_and_availability() {
    let root = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    let (reference, path) = fixture(root.path());
    assert_eq!(read_from(root.path(), &reference).unwrap(), ORIGINAL);
    assert!(read_from(root.path(), ORIGINAL).is_err());
    assert!(
        read_from(outside.path(), &reference)
            .unwrap_err()
            .as_error()
            .to_string()
            .contains("authorized")
    );
    fs::write(&path, "corrupted").unwrap();
    assert!(
        read_from(root.path(), &reference)
            .unwrap_err()
            .as_error()
            .to_string()
            .contains("digest mismatch")
    );
    fs::remove_file(path).unwrap();
    let unavailable = read_from(root.path(), &reference).unwrap_err();
    assert!(unavailable.as_error().to_string().contains("unavailable"));
    assert_eq!(
        unavailable.find_source::<std::io::Error>().unwrap().kind(),
        std::io::ErrorKind::NotFound
    );
    for invalid in [
        "sdable-image-v2:abc:/tmp/image",
        "sdable-image-v1:abc:/tmp/image",
    ] {
        assert!(content_hash(EvidenceKind::Image, invalid).is_err());
    }
}
