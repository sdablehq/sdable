use super::SCHEMA_VERSION;
use serde_json::{Value, json};

pub(crate) fn format_manifest() -> Value {
    json!({
        "kind": "preview-bundle-installation",
        "scope": "application.bundleId",
        "currentDataVersion": SCHEMA_VERSION,
        "supportedSources": [],
        "steps": [],
        "sourceFixtures": []
    })
}
