#![cfg(test)]
use super::*;
use crate::project_storage::upgrade;

#[test]
fn database_formats_publish_the_executable_project_step() {
    let manifest = compatibility_manifest();
    let formats = manifest["formats"].as_array().unwrap();
    let owner = formats
        .iter()
        .find(|f| f["kind"] == "project.layout")
        .unwrap();
    assert_eq!(owner["currentDataVersion"], PROJECT_LAYOUT_VERSION);
    assert_eq!(owner["steps"][0]["id"], upgrade::INITIATIVE_STEP.id);
    assert_eq!(owner["steps"][0]["from"], upgrade::INITIATIVE_STEP.from);
    assert_eq!(owner["steps"][0]["to"], upgrade::INITIATIVE_STEP.to);
    for format in formats.iter().filter(|f| f.get("databaseKind").is_some()) {
        assert_eq!(format["databaseKind"], owner["kind"]);
        assert_eq!(format["currentDataVersion"], owner["currentDataVersion"]);
        assert_eq!(format["supportedSources"], owner["supportedSources"]);
    }
}
