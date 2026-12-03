use super::process::{KIND, SCHEMA_VERSION, directories, record_path_for_run, validate_current};
use sdable_core::error::ErrorInput;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{fs, path::Path};

pub(crate) fn format_manifest() -> Value {
    json!({"kind":KIND,"scope":"runtime.instanceKey","currentDataVersion":SCHEMA_VERSION,
        "supportedSources":[],"steps":[],"sourceFixtures":[]})
}

pub(crate) fn inspect_storage(root: &Path) -> Result<Value, ErrorInput> {
    let mut entries = Vec::new();
    let mut blockers = Vec::new();
    for directory in directories(root)? {
        let instance = directory
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or("Invalid Preview resource directory")?;
        let inspected = (|| -> Result<Option<Value>, ErrorInput> {
            let Some(current) = record_path_for_run(&directory)? else {
                return Ok(None);
            };
            validate_current(&directory)?;
            if !fs::symlink_metadata(&current)
                .map_err(ErrorInput::from)?
                .is_file()
            {
                return Err("Preview resource owner is not a regular file".into());
            }
            let bytes = fs::read(current).map_err(ErrorInput::from)?;
            Ok(Some(json!({
                "relativePath":format!("attempts/{instance}/resource-owner.json"),"instanceKey":instance,
                "kind":KIND,"source":"current","digest":format!("{:x}",Sha256::digest(&bytes)),"action":"none"
            })))
        })();
        match inspected {
            Ok(Some(entry)) => entries.push(entry),
            Ok(None) => {}
            Err(error) => blockers.push(
                json!({"relativePath":format!("attempts/{instance}"),"reason":error.as_error().to_string(),
                "diagnostics":crate::response::diagnostic("storageMaintenance",error)}),
            ),
        }
    }
    if let Err(error) = crate::workspace_tilt::occupied_bundle_ids(root) {
        blockers.push(
            json!({"relativePath":"tilt","reason":error.as_error().to_string(),
            "diagnostics":crate::response::diagnostic("storageMaintenance",error)}),
        );
    }
    let removals = crate::attempt_runtime_removal::inspect(root)?;
    if let Some(removal_entries) = removals["entries"].as_array() {
        entries.extend(removal_entries.iter().cloned());
    }
    if let Some(removal_blockers) = removals["blockers"].as_array() {
        blockers.extend(removal_blockers.iter().cloned());
    }
    let status = if !blockers.is_empty() {
        "blocked"
    } else {
        "ready"
    };
    let plan = serde_json::to_vec(&(&entries, &blockers)).map_err(ErrorInput::from)?;
    Ok(
        json!({"schemaVersion":1,"planId":format!("{:x}",Sha256::digest(plan)),"maintenanceAvailable":true,
        "status":status,"entries":entries,"blockers":blockers,"formats":[format_manifest(),crate::attempt_runtime_removal::format_manifest()]}),
    )
}
