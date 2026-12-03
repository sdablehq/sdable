use super::*;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub(crate) struct ConnectorLaunchMaterial {
    pub package: String,
    pub version: String,
    pub support: Option<ConnectorCandidate>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConnectorVerification {
    pub host_version: String,
    pub client_version: String,
    pub capabilities: Vec<String>,
    pub evidence: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConnectorClientIdentity {
    pub executable_path: PathBuf,
    pub version: String,
}

impl From<crate::agents::AgentRuntimeIdentity> for ConnectorClientIdentity {
    fn from(identity: crate::agents::AgentRuntimeIdentity) -> Self {
        Self {
            executable_path: identity.executable_path,
            version: identity.version,
        }
    }
}

impl ConnectorClientIdentity {
    pub fn observed(identity: crate::agents::AgentRuntimeIdentity) -> Option<Self> {
        identity.version_major.is_some().then(|| identity.into())
    }
}

pub(super) fn historical_source(target: &Path) -> Option<String> {
    read_installed_format(target)
        .ok()
        .flatten()
        .map(|support| support.candidate.source)
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct InstalledSupport {
    schema_version: u32,
    candidate: ConnectorCandidate,
}

pub(super) fn publish_installed_support(
    staging: &Path,
    candidate: &ConnectorCandidate,
) -> Result<(), ErrorInput> {
    crate::file_publication::publish_artifact(
        &staging.join("support.json"),
        &serde_json::to_vec_pretty(&InstalledSupport {
            schema_version: 1,
            candidate: candidate.clone(),
        })
        .map_err(ErrorInput::source)?,
    )
}

pub(crate) fn launch_material(
    entry: &Path,
    adapter: &str,
) -> Result<Option<ConnectorLaunchMaterial>, ErrorInput> {
    let Some(target) = entry
        .ancestors()
        .find(|directory| artifact_record_path(directory).is_file())
    else {
        return Ok(None);
    };
    let record = read_artifact_record(target).ok_or("Installed Connector record is unreadable")?;
    if npm_directory::managed_package(adapter) != Some(record.package.as_str()) {
        return Err("Installed Connector does not match the managed package identity".into());
    }
    semver::Version::parse(&record.version).map_err(|error| {
        ErrorInput::source(error).context("Installed Connector version is invalid")
    })?;
    if target.join(&record.entry) != entry {
        return Err("Connector launch entry differs from its published artifact".into());
    }
    let support = read_installed_support(target, adapter, &record)?;
    Ok(Some(ConnectorLaunchMaterial {
        package: record.package,
        version: record.version,
        support,
    }))
}

pub(super) fn read_installed_support(
    target: &Path,
    adapter: &str,
    record: &ArtifactRecord,
) -> Result<Option<ConnectorCandidate>, ErrorInput> {
    let Some(support) = read_installed_format(target)? else {
        return Ok(None);
    };
    if support.candidate.adapter != adapter
        || support.candidate.package != record.package
        || support.candidate.version != record.version
    {
        return Err(
            "Installed Connector support evidence has a different material identity".into(),
        );
    }
    Ok(Some(support.candidate))
}

pub(super) fn validate_installed_format(target: &Path) -> Result<(), ErrorInput> {
    read_installed_format(target).map(|_| ())
}

fn read_installed_format(target: &Path) -> Result<Option<InstalledSupport>, ErrorInput> {
    let bytes = match fs::read(target.join("support.json")) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.into()),
    };
    let support: InstalledSupport = serde_json::from_slice(&bytes).map_err(ErrorInput::source)?;
    if support.schema_version != 1 {
        return Err(sdable_core::error::ErrorInput::message(format!(
            "Installed Connector support schema {} is unsupported; material is preserved",
            support.schema_version
        )));
    }
    Ok(Some(support))
}

#[cfg(test)]
mod tests;
