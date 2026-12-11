use super::*;
use base64::Engine;
use sdable_core::error::{ErrorScope, ScopedError};
use sha2::Sha512;
use std::{collections::BTreeMap, io::Read};

const SCOPE: ErrorScope = ErrorScope::named("connectorCatalogRead");
const MAX_DATA_BYTES: u64 = 8 * 1024 * 1024;

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct ConnectorDirectoryEntry {
    pub adapter: String,
    pub package: String,
    pub version: String,
    pub entry: String,
    pub integrity: String,
    pub release_notes: String,
    pub upstream_version: Option<String>,
    pub verified_against: Option<Vec<ConnectorVerification>>,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct DirectoryIdentity {
    pub package: String,
    pub version: String,
    pub integrity: String,
    pub archive_url: String,
    pub catalog_sha256: String,
}

#[derive(Debug, Clone)]
pub(crate) struct DirectorySnapshot {
    pub identity: DirectoryIdentity,
    pub(super) entries: Vec<serde_json::Value>,
}

impl DirectorySnapshot {
    pub fn entry(&self, adapter: &str) -> Result<Option<ConnectorDirectoryEntry>, ErrorInput> {
        let matching: Vec<_> = self
            .entries
            .iter()
            .filter(|entry| {
                entry.get("adapter").and_then(serde_json::Value::as_str) == Some(adapter)
            })
            .collect();
        if matching.len() > 1 {
            return Err(SCOPE.message("directory repeats the selected Agent").into());
        }
        let Some(raw) = matching.first() else {
            return Ok(None);
        };
        if !raw.as_object().is_some_and(|object| {
            object.contains_key("upstreamVersion") && object.contains_key("verifiedAgainst")
        }) {
            return Err(SCOPE
                .message("entry requires explicit nullable support facts")
                .into());
        }
        let entry: ConnectorDirectoryEntry =
            serde_json::from_value((*raw).clone()).map_err(|error| SCOPE.source(error))?;
        validate_entry(&entry)?;
        Ok(Some(entry))
    }
}

pub(crate) fn managed_package(adapter: &str) -> Option<&'static str> {
    match adapter {
        "codex" => Some("@agentclientprotocol/codex-acp"),
        "claude" => Some("@agentclientprotocol/claude-agent-acp"),
        _ => None,
    }
}

fn validate_entry(entry: &ConnectorDirectoryEntry) -> Result<(), ErrorInput> {
    if managed_package(&entry.adapter) != Some(entry.package.as_str())
        || entry.entry != format!("node_modules/{}/dist/index.js", entry.package)
        || entry.release_notes.trim().is_empty()
        || entry
            .upstream_version
            .as_ref()
            .is_some_and(|version| version.trim().is_empty())
    {
        return Err(SCOPE
            .message("selected Agent entry has an unsupported identity or empty facts")
            .into());
    }
    semver::Version::parse(&entry.version).map_err(|error| SCOPE.source(error))?;
    integrity_digest(&entry.integrity)?;
    for support in entry.verified_against.iter().flatten() {
        if support.client_version.trim().is_empty()
            || support.evidence.trim().is_empty()
            || support
                .capabilities
                .iter()
                .any(|capability| capability != "steering")
        {
            return Err(SCOPE
                .message("selected Agent support facts are incomplete")
                .into());
        }
        semver::Version::parse(&support.host_version).map_err(|error| SCOPE.source(error))?;
    }
    Ok(())
}

pub(crate) fn integrity_digest(integrity: &str) -> Result<Vec<u8>, ErrorInput> {
    let digest = integrity.strip_prefix("sha512-").and_then(|encoded| {
        base64::engine::general_purpose::STANDARD
            .decode(encoded)
            .ok()
    });
    digest.filter(|bytes| bytes.len() == 64).ok_or_else(|| {
        SCOPE
            .message("npm material requires sha512 integrity")
            .into()
    })
}

pub(crate) fn check_archive_source(registry: &str, archive: &str) -> Result<(), ErrorInput> {
    let registry =
        tauri::Url::parse(registry).map_err(|_| SCOPE.message("Registry identity is invalid"))?;
    let archive =
        tauri::Url::parse(archive).map_err(|_| SCOPE.message("archive identity is invalid"))?;
    if archive.origin() != registry.origin()
        || !archive.path().starts_with(registry.path())
        || !archive.username().is_empty()
        || archive.password().is_some()
        || archive.query().is_some()
        || archive.fragment().is_some()
    {
        return Err(SCOPE
            .message("npm archive leaves the configured Registry")
            .into());
    }
    Ok(())
}

pub(super) async fn verify_connector(
    configuration: &crate::application_configuration::ConnectorConfiguration,
    definition: &ConnectorDirectoryEntry,
    npm: &Path,
    node: &Path,
) -> Result<(), ErrorInput> {
    let connector = ConnectorDefinition {
        adapter: definition.adapter.clone(),
        package: definition.package.clone(),
        version: definition.version.clone(),
        entry: Some(definition.entry.clone()),
        upstream_version: definition.upstream_version.clone(),
        verified_against: definition.verified_against.clone(),
    };
    let actual = super::npm::integrity(npm, node, &connector, configuration).await?;
    if actual != definition.integrity {
        return Err(SCOPE
            .message("Connector material differs from the exact directory entry")
            .into());
    }
    Ok(())
}

pub(crate) async fn read_directory(
    configuration: &crate::application_configuration::ConnectorConfiguration,
    npm: &Path,
    node: &Path,
) -> Result<DirectorySnapshot, ErrorInput> {
    let material = super::npm::catalog(configuration, npm, node).await?;
    let identity = format!(
        "{}@{}",
        configuration.catalog_package, configuration.catalog_tag
    );
    let snapshot = (|| -> Result<DirectorySnapshot, ErrorInput> {
        if material.name != configuration.catalog_package {
            return Err(SCOPE.message("directory package identity differs").into());
        }
        semver::Version::parse(&material.version).map_err(|error| SCOPE.source(error))?;
        check_archive_source(&configuration.npm_registry, &material.url)?;
        let digest = integrity_digest(&material.integrity)?;
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(&material.bytes)
            .map_err(|_| SCOPE.message("directory archive encoding is invalid"))?;
        if bytes.len() as u64 > MAX_DATA_BYTES || Sha512::digest(&bytes).as_slice() != digest.as_slice()
        {
            return Err(SCOPE
                .message("directory archive integrity or size differs")
                .into());
        }
        read_archive(
            &bytes,
            &material.name,
            &material.version,
            &material.integrity,
            &material.url,
        )
    })();
    snapshot.map_err(|error| directory_error(error, &identity))
}

fn directory_error(error: ErrorInput, identity: &str) -> ErrorInput {
    if let Some(scoped) = error.as_error().downcast_ref::<ScopedError>() {
        let mut scoped = scoped.clone();
        scoped.technical_detail = format!(
            "Directory {identity} could not be read: {}",
            scoped.technical_detail
        );
        return scoped.into();
    }
    let reason = error.as_error().to_string();
    error.context(format!("Directory {identity} could not be read: {reason}"))
}

fn read_archive(
    bytes: &[u8],
    package: &str,
    version: &str,
    integrity: &str,
    archive_url: &str,
) -> Result<DirectorySnapshot, ErrorInput> {
    let mut archive = tar::Archive::new(flate2::read::GzDecoder::new(bytes));
    let mut files = BTreeMap::new();
    let mut size = 0u64;
    for file in archive.entries().map_err(|error| SCOPE.source(error))? {
        let mut file = file.map_err(|error| SCOPE.source(error))?;
        let path = file
            .path()
            .map_err(|error| SCOPE.source(error))?
            .into_owned();
        if !file.header().entry_type().is_file()
            || !matches!(
                path.to_str(),
                Some(
                    "package/package.json"
                        | "package/catalog.json"
                        | "package/catalog.schema.json"
                        | "package/LICENSE"
                )
            )
            || files.contains_key(&path)
        {
            return Err(SCOPE
                .message("directory archive has unsafe or duplicate members")
                .into());
        }
        size = size
            .checked_add(file.size())
            .ok_or_else(|| SCOPE.message("directory size exceeds supported material"))?;
        if size > MAX_DATA_BYTES {
            return Err(SCOPE
                .message("directory data exceeds supported size")
                .into());
        }
        let mut body = Vec::new();
        file.read_to_end(&mut body)
            .map_err(|error| SCOPE.source(error))?;
        files.insert(path, body);
    }
    if files.len() != 4 {
        return Err(SCOPE.message("directory data package is incomplete").into());
    }
    let manifest: serde_json::Value =
        serde_json::from_slice(&files[Path::new("package/package.json")])
            .map_err(|error| SCOPE.source(error))?;
    if manifest.get("name").and_then(serde_json::Value::as_str) != Some(package)
        || manifest.get("version").and_then(serde_json::Value::as_str) != Some(version)
        || [
            "scripts",
            "bin",
            "main",
            "exports",
            "dependencies",
            "optionalDependencies",
            "peerDependencies",
            "bundledDependencies",
        ]
        .iter()
        .any(|field| manifest.get(*field).is_some())
    {
        return Err(SCOPE
            .message("directory manifest must match the exact data-only package")
            .into());
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase", deny_unknown_fields)]
    struct Document {
        schema_version: u32,
        connectors: Vec<serde_json::Value>,
    }
    let body = &files[Path::new("package/catalog.json")];
    let catalog: Document = serde_json::from_slice(body).map_err(|error| SCOPE.source(error))?;
    if catalog.schema_version != 1 {
        return Err(SCOPE
            .message("directory catalog schemaVersion must be 1")
            .into());
    }
    if catalog.connectors.iter().any(|entry| {
        !matches!(
            entry.get("adapter").and_then(serde_json::Value::as_str),
            Some("codex" | "claude")
        )
    }) {
        return Err(SCOPE
            .message("directory catalog contains an unsupported Agent")
            .into());
    }
    Ok(DirectorySnapshot {
        identity: DirectoryIdentity {
            package: package.into(),
            version: version.into(),
            integrity: integrity.into(),
            archive_url: archive_url.into(),
            catalog_sha256: format!("{:x}", Sha256::digest(body)),
        },
        entries: catalog.connectors,
    })
}

#[cfg(test)]
mod tests;
