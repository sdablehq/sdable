use super::{
    CHANGE_GOVERNANCE_FILE, ChangeGovernanceDocument, GovernanceModelIdentity,
    OpenSpecRuntimeError, governance_pin_state,
};
use crate::openspec::context::{
    CONTEXT_GOVERNANCE_MODEL_NAME, CONTEXT_GOVERNANCE_MODEL_VERSION, verify_change_root,
};
use serde::{Deserialize, Serialize};
use sha2::Digest;
use std::{fs, path::Path};

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct HistoricalContextPin {
    base: HistoricalContextBase,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct HistoricalContextBase {
    revision: u64,
    digest: String,
}

pub fn change_governance_binding_digest(
    project_root: &Path,
    change_root: &Path,
) -> Result<Option<String>, OpenSpecRuntimeError> {
    verify_change_root(project_root, change_root).map_err(OpenSpecRuntimeError::Context)?;
    let Some(pin) = read_optional_pin(change_root)? else {
        return Ok(None);
    };
    if pin.context.is_none()
        && !(pin.schema.source == "package" && is_local_context_model(pin.model.as_ref()))
    {
        return Ok(None);
    }
    let canonical = serde_json::to_vec(&pin).map_err(|error| {
        OpenSpecRuntimeError::Governance(format!(
            "Change governance binding could not be canonicalized: {error}"
        ))
        .with_cause(crate::error::ErrorInput::source(error))
    })?;
    Ok(Some(format!(
        "sha256:{:x}",
        sha2::Sha256::digest(canonical)
    )))
}

pub fn is_local_context_model(model: Option<&GovernanceModelIdentity>) -> bool {
    model.is_some_and(|model| {
        model.name == CONTEXT_GOVERNANCE_MODEL_NAME
            && model.version == CONTEXT_GOVERNANCE_MODEL_VERSION
    })
}

pub fn read_change_model(
    project_root: &Path,
    change_root: &Path,
) -> Result<Option<GovernanceModelIdentity>, OpenSpecRuntimeError> {
    verify_change_root(project_root, change_root).map_err(OpenSpecRuntimeError::Context)?;
    let pin = read_optional_pin(change_root)?.ok_or_else(|| {
        OpenSpecRuntimeError::Governance("Change has no explicit governance binding".into())
    })?;
    Ok(pin.model)
}

pub(super) fn read_optional_pin(
    change_root: &Path,
) -> Result<Option<ChangeGovernanceDocument>, OpenSpecRuntimeError> {
    let path = change_root.join(CHANGE_GOVERNANCE_FILE);
    let label = change_root
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or_default();
    if !governance_pin_state(&path, label)? {
        return Ok(None);
    }
    let bytes = fs::read(&path).map_err(|error| {
        OpenSpecRuntimeError::ReadFailed(error.to_string())
            .with_cause(crate::error::ErrorInput::from(error))
    })?;
    parse_pin(&bytes, &path).map(Some)
}

pub fn change_model_from_bytes(
    bytes: &[u8],
    path: &Path,
) -> Result<Option<GovernanceModelIdentity>, OpenSpecRuntimeError> {
    Ok(parse_pin(bytes, path)?.model)
}

fn parse_pin(bytes: &[u8], path: &Path) -> Result<ChangeGovernanceDocument, OpenSpecRuntimeError> {
    serde_yaml::from_slice(bytes).map_err(|error| {
        OpenSpecRuntimeError::Governance(format!(
            "Change governance binding is invalid at {}: {error}",
            path.display()
        ))
        .with_cause(crate::error::ErrorInput::source(error))
    })
}
