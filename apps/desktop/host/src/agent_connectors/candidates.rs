use super::*;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConnectorCandidate {
    pub adapter: String,
    pub package: String,
    pub version: String,
    pub source: String,
    pub catalog_sha256: String,
    pub integrity: String,
    pub upstream_version: Option<String>,
    pub verified_against: Option<Vec<ConnectorVerification>>,
    pub selected_client: Option<ConnectorClientIdentity>,
}

pub(super) fn verify_installed_integrity(
    staging: &Path,
    candidate: &ConnectorCandidate,
) -> Result<(), ErrorInput> {
    let body = fs::read_to_string(staging.join("package-lock.json")).map_err(|error| {
        ErrorInput::source(error).context("connector install has no npm integrity lockfile")
    })?;
    let lock: serde_json::Value = serde_json::from_str(&body).map_err(ErrorInput::from)?;
    let package_path = format!("node_modules/{}", candidate.package);
    let integrity = lock
        .get("packages")
        .and_then(|packages| packages.get(&package_path))
        .and_then(|entry| entry.get("integrity"))
        .and_then(serde_json::Value::as_str);
    if integrity != Some(candidate.integrity.as_str()) {
        return Err("Installed connector integrity differs from the selected npm candidate".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests;
