#![cfg(test)]
use super::compatibility_manifest;
use crate::project_storage::PROJECT_LAYOUT_VERSION;
use serde_json::json;

#[test]
fn project_formats_publish_only_the_formal_v1_baseline() {
    let manifest = compatibility_manifest();
    assert_eq!(manifest["manifestVersion"], 1);
    let formats = manifest["formats"].as_array().unwrap();
    for kind in [
        "project.layout",
        "project.authority",
        "project.sessions",
        "project.runtime",
        "project.principles",
        "project.guides",
    ] {
        let format = formats
            .iter()
            .find(|format| format["kind"] == kind)
            .unwrap_or_else(|| panic!("missing {kind}"));
        assert_eq!(format["currentDataVersion"], PROJECT_LAYOUT_VERSION);
        assert_eq!(format["supportedSources"], json!([]));
        assert_eq!(format["steps"], json!([]));
    }
    assert!(manifest.get("absorbedFormats").is_none());
}
