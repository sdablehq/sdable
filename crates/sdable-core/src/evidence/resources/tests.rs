#![cfg(test)]
use super::*;
#[test]
fn same_bytes_share_resource_and_corruption_is_rejected() {
    let dir = tempfile::tempdir().unwrap();
    let image = "data:image/png;base64,AQID";
    let first = retain(dir.path(), image).unwrap();
    assert_eq!(retain(dir.path(), image).unwrap(), first);
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    assert_eq!(read(&first).unwrap(), image);
    let path = fs::read_dir(dir.path())
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    fs::write(path, "corrupt").unwrap();
    assert!(read(&first).is_err());
    assert!(retain(dir.path(), image).is_err());
    assert!(read(image).is_err());
}
#[test]
fn explicit_upgrade_reuses_original_without_changing_admission_or_identity() {
    let dir = tempfile::tempdir().unwrap();
    let original = serde_json::json!({"evidence":[
        {"id":"one","kind":"image","content":"data:image/png;base64,AQID", "contentHash":"old", "admission":"agentProposed"},
        {"id":"two","kind":"image","content":"data:image/png;base64,AQID", "contentHash":"old", "admission":"agentReviewed"}
    ]});
    let mut upgraded = original.clone();
    assert_eq!(upgrade_value(&mut upgraded, dir.path()).unwrap(), 2);
    assert_eq!(upgrade_value(&mut upgraded, dir.path()).unwrap(), 0);
    assert_eq!(
        upgraded["evidence"][0]["content"],
        upgraded["evidence"][1]["content"]
    );
    assert_eq!(upgraded["evidence"][1]["id"], "two");
    assert_eq!(upgraded["evidence"][1]["admission"], "agentReviewed");
    assert!(original.to_string().contains("data:image/"));
}
