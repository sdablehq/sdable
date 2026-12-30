mod candidates;
mod npm;
pub(crate) mod npm_directory;
mod support;
#[cfg(any(test, feature = "native-acceptance-test-support"))]
pub(crate) mod test_registry;
pub(crate) mod updates;

pub use support::{ConnectorClientIdentity, ConnectorVerification};

pub use candidates::ConnectorCandidate;
pub(crate) use support::{ConnectorLaunchMaterial, launch_material};

use sdable_core::error::ErrorInput;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentConnectorStatus {
    pub adapter: String,
    pub state: String,
    pub version: Option<String>,
    pub detail: Option<String>,
    pub diagnostic: Option<crate::response::AppResponse>,
    pub support_source: Option<String>,
}

mod catalog;
use catalog::*;

pub(crate) fn withdraw(
    root: &Path,
    adapter: &str,
    version: &str,
) -> Result<tempfile::TempDir, ErrorInput> {
    let package = npm_directory::managed_package(adapter).ok_or("Not a managed Agent connector")?;
    let target = root.join(adapter);
    if !target
        .symlink_metadata()
        .map_err(ErrorInput::source)?
        .is_dir()
        || root.join(format!(".{adapter}.previous")).exists()
        || !installed_artifact(root, adapter)
            .is_some_and(|record| record.package == package && record.version == version)
    {
        return Err("The installed connector changed. Refresh its status before removal.".into());
    }
    let retired = tempfile::Builder::new()
        .prefix(".retired-")
        .tempdir_in(root)
        .map_err(ErrorInput::source)?;
    fs::rename(target, retired.path().join("material")).map_err(ErrorInput::source)?;
    Ok(retired)
}

pub fn recover_installed_material(root: &Path) -> Result<(), ErrorInput> {
    for adapter in ["codex", "claude"] {
        recover_interrupted_publish(root, adapter)?;
    }
    Ok(())
}

fn recover_interrupted_publish(root: &Path, adapter: &str) -> Result<(), ErrorInput> {
    let previous = root.join(format!(".{adapter}.previous"));
    if !previous.exists() {
        return Ok(());
    }
    let target = root.join(adapter);
    if !complete_material(&previous, adapter)? {
        return Err(
            "The prior Connector material is incomplete; both installations are preserved".into(),
        );
    }
    if target.exists() {
        if complete_material(&target, adapter)? {
            fs::remove_dir_all(previous).map_err(|error| {
                ErrorInput::source(error).context("could not clear prior connector material")
            })?;
            return Ok(());
        }
        fs::remove_dir_all(&target).map_err(|error| {
            ErrorInput::source(error).context("could not remove incomplete connector material")
        })?;
    }
    fs::rename(previous, target).map_err(|error| {
        ErrorInput::source(error).context("could not restore the last complete connector")
    })
}

fn complete_material(target: &Path, adapter: &str) -> Result<bool, ErrorInput> {
    support::validate_installed_format(target)?;
    let record = read_artifact_record_checked(target)?;
    if let Some(candidate) = support::read_installed_support(target, adapter, &record)? {
        candidates::verify_installed_integrity(target, &candidate)?;
    }
    match fs::read(target.join(&record.entry)) {
        Ok(bytes) => Ok(format!("{:x}", Sha256::digest(bytes)) == record.sha256),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(ErrorInput::source(error)),
    }
}

pub fn unlisted_installed(root: &Path) -> Vec<AgentConnectorStatus> {
    let listed = ["codex", "claude"]
        .into_iter()
        .collect::<std::collections::BTreeSet<_>>();
    let Ok(entries) = fs::read_dir(root) else {
        return Vec::new();
    };
    let mut unlisted = entries
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let adapter = entry.file_name().to_string_lossy().into_owned();
            if adapter.starts_with('.') || listed.contains(adapter.as_str()) {
                return None;
            }
            let record = read_artifact_record(&entry.path())?;
            Some(AgentConnectorStatus {
                adapter: adapter.clone(),
                state: "notInCatalog".to_string(),
                version: Some(record.version),
                detail: Some(
                    "Installed connector is no longer listed in the Agent catalog; it is kept"
                        .to_string(),
                ),
                diagnostic: None,
                support_source: support::historical_source(&entry.path()),
            })
        })
        .collect::<Vec<_>>();
    unlisted.sort_by(|left, right| left.adapter.cmp(&right.adapter));
    unlisted
}

fn install_root(root: &Path, definition: &ConnectorDefinition) -> PathBuf {
    root.join(&definition.adapter)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ArtifactRecord {
    package: String,
    version: String,
    entry: String,
    sha256: String,
}

fn artifact_record_path(target: &Path) -> PathBuf {
    target.join("artifact.json")
}

fn read_artifact_record(target: &Path) -> Option<ArtifactRecord> {
    read_artifact_record_checked(target).ok()
}

fn read_artifact_record_checked(target: &Path) -> Result<ArtifactRecord, ErrorInput> {
    serde_json::from_slice(&fs::read(artifact_record_path(target)).map_err(ErrorInput::from)?)
        .map_err(ErrorInput::from)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ConnectorArtifactIdentity {
    pub package: String,
    pub version: String,
    pub sha256: String,
}

impl ConnectorArtifactIdentity {
    pub(crate) fn summary(&self) -> String {
        format!("{}@{}", self.package, self.version)
    }
}

pub(crate) fn installed_artifact(root: &Path, adapter: &str) -> Option<ConnectorArtifactIdentity> {
    let record = read_artifact_record(&root.join(adapter))?;
    Some(ConnectorArtifactIdentity {
        package: record.package,
        version: record.version,
        sha256: record.sha256,
    })
}

pub(crate) fn artifact_identity(
    entry: &Path,
    adapter: &str,
) -> Result<Option<ConnectorArtifactIdentity>, ErrorInput> {
    let Some(target) = entry
        .ancestors()
        .find(|directory| artifact_record_path(directory).is_file())
    else {
        return Ok(None);
    };
    let record = read_artifact_record(target).ok_or("Installed Connector record is unreadable")?;
    if npm_directory::managed_package(adapter) != Some(record.package.as_str()) {
        return Ok(None);
    }
    if target.join(&record.entry) != entry {
        return Ok(None);
    }
    Ok(Some(ConnectorArtifactIdentity {
        package: record.package,
        version: record.version,
        sha256: record.sha256,
    }))
}

fn resolve_entry(target: &Path, definition: &ConnectorDefinition) -> Result<String, ErrorInput> {
    if let Some(entry) = definition.entry.as_deref() {
        if target.join(entry).is_file() {
            return Ok(entry.to_string());
        }
        return Err("Downloaded Connector is missing its confirmed directory entry".into());
    }
    let manifest_path = target
        .join("node_modules")
        .join(&definition.package)
        .join("package.json");
    let manifest = fs::read_to_string(&manifest_path).map_err(|error| {
        let detail = format!("installed {} has no package manifest", definition.package);
        ErrorInput::source(error).context(detail)
    })?;
    let manifest: serde_json::Value = serde_json::from_str(&manifest).map_err(|error| {
        let detail = format!("installed {} manifest is invalid", definition.package);
        ErrorInput::source(error).context(detail)
    })?;
    let relative = match manifest.get("bin") {
        Some(serde_json::Value::String(path)) => Some(path.clone()),
        Some(serde_json::Value::Object(entries)) => {
            let package_name = definition
                .package
                .rsplit('/')
                .next()
                .unwrap_or(&definition.package);
            entries
                .get(package_name)
                .and_then(serde_json::Value::as_str)
                .or_else(|| entries.values().next().and_then(serde_json::Value::as_str))
                .map(str::to_string)
        }
        _ => manifest
            .get("main")
            .and_then(serde_json::Value::as_str)
            .map(str::to_string),
    }
    .ok_or_else(|| {
        format!(
            "installed {} declares no launchable entry",
            definition.package
        )
    })
    .map_err(sdable_core::error::ErrorInput::message)?;
    Ok(format!(
        "node_modules/{}/{}",
        definition.package,
        relative.trim_start_matches("./")
    ))
}

fn artifact_digest(path: &Path) -> Result<String, ErrorInput> {
    let bytes = fs::read(path).map_err(|error| {
        let detail = format!("could not read the installed connector: {error}");
        ErrorInput::from(error).context(detail)
    })?;
    Ok(format!("{:x}", Sha256::digest(bytes)))
}

pub fn entry_path(root: &Path, adapter: &str) -> Result<Option<PathBuf>, ErrorInput> {
    let Some(package) = npm_directory::managed_package(adapter) else {
        return Ok(None);
    };
    let target = root.join(adapter);
    let record = read_artifact_record_checked(&target).map_err(|error| {
        let message = if target.exists() {
            "Installed Connector could not be opened; install it again"
        } else {
            "Connector is not installed"
        };
        error.context(message)
    })?;
    if record.package != package {
        return Err("Installed Connector uses a retired package identity; install it again".into());
    }
    Ok(Some(target.join(record.entry)))
}

pub fn status(root: &Path, adapter: &str) -> AgentConnectorStatus {
    let Some(package) = npm_directory::managed_package(adapter) else {
        return AgentConnectorStatus {
            adapter: adapter.to_string(),
            state: "notRequired".to_string(),
            version: None,
            detail: None,
            diagnostic: None,
            support_source: support::historical_source(&root.join(adapter)),
        };
    };
    let target = root.join(adapter);
    if !target.exists() {
        return AgentConnectorStatus {
            adapter: adapter.to_owned(),
            state: "missing".into(),
            version: None,
            detail: None,
            diagnostic: None,
            support_source: None,
        };
    }
    let repair = |failure: ErrorInput| {
        let detail = failure.as_error().to_string();
        AgentConnectorStatus {
            adapter: adapter.to_string(),
            state: "repairRequired".to_string(),
            version: read_artifact_record(&target).map(|record| record.version),
            detail: Some(detail),
            diagnostic: Some(crate::response::AppResponse::failure(
                sdable_core::session_context::OutputLocale::EnUs,
                crate::response::transport_error(
                    sdable_core::error::ErrorScope::named("get_agent_catalog"),
                    failure,
                ),
            )),
            support_source: support::historical_source(&root.join(adapter)),
        }
    };
    let record = match read_artifact_record_checked(&target) {
        Ok(record) => record,
        Err(error) => return repair(error),
    };
    if record.package != package {
        return repair("Installed connector does not match the catalog manifest".into());
    }
    if let Err(error) = support::read_installed_support(&target, adapter, &record) {
        return repair(error);
    }
    if let Err(error) = semver::Version::parse(&record.version) {
        return repair(ErrorInput::source(error).context("Installed Connector version is invalid"));
    }
    AgentConnectorStatus {
        adapter: adapter.to_string(),
        state: "ready".to_string(),
        version: Some(record.version),
        detail: None,
        diagnostic: None,
        support_source: support::historical_source(&target),
    }
}

#[cfg(test)]
fn install(
    root: &Path,
    adapter: &str,
    npm: &Path,
    node: &Path,
) -> Result<AgentConnectorStatus, ErrorInput> {
    let definition = tests::fixture_definition(adapter)
        .ok_or_else(|| format!("{adapter} connects directly over ACP and has no managed connector"))
        .map_err(ErrorInput::message)?;
    install_material_blocking(
        root,
        &definition,
        npm,
        node,
        None,
        &mut || {
            Ok(updates::ConnectorUpdateBasis {
                node_digest: "test Node".into(),
                selected_client: None,
            })
        },
        |publish| publish(),
    )
}

pub(crate) async fn install_selected(
    root: &Path,
    candidate: &updates::ConnectorUpdateCandidate,
    configuration: &crate::application_configuration::ConnectorConfiguration,
    npm: &Path,
    node: &Path,
    basis: impl FnMut() -> Result<updates::ConnectorUpdateBasis, ErrorInput> + Send + 'static,
    publish_guard: impl FnOnce(&mut dyn FnMut() -> Result<(), ErrorInput>) -> Result<(), ErrorInput>
    + Send
    + 'static,
) -> Result<AgentConnectorStatus, ErrorInput> {
    let (root, candidate, configuration, npm, node) = (
        root.to_path_buf(),
        candidate.clone(),
        configuration.clone(),
        npm.to_path_buf(),
        node.to_path_buf(),
    );
    crate::control_plane::blocking::run("Connector installation and publication", move || {
        install_selected_blocking(
            &root,
            &candidate,
            &configuration,
            &npm,
            &node,
            basis,
            publish_guard,
        )
    })
    .await
}

fn install_selected_blocking(
    root: &Path,
    candidate: &updates::ConnectorUpdateCandidate,
    configuration: &crate::application_configuration::ConnectorConfiguration,
    npm: &Path,
    node: &Path,
    mut basis: impl FnMut() -> Result<updates::ConnectorUpdateBasis, ErrorInput>,
    publish_guard: impl FnOnce(&mut dyn FnMut() -> Result<(), ErrorInput>) -> Result<(), ErrorInput>,
) -> Result<AgentConnectorStatus, ErrorInput> {
    confirm_update_blocking(candidate, configuration, npm, node, &mut basis)?;
    let definition = ConnectorDefinition {
        adapter: candidate.definition.adapter.clone(),
        package: candidate.definition.package.clone(),
        version: candidate.definition.version.clone(),
        entry: Some(candidate.definition.entry.clone()),
        upstream_version: candidate.definition.upstream_version.clone(),
        verified_against: candidate.definition.verified_against.clone(),
    };
    install_material_blocking(
        root,
        &definition,
        npm,
        node,
        Some((candidate, configuration)),
        &mut basis,
        publish_guard,
    )
}

#[allow(
    clippy::disallowed_methods,
    reason = "Private Connector installation worker rechecks the directory and exact material around a synchronous identity callback; the callback runs outside each runtime entry"
)]
fn confirm_update_blocking(
    candidate: &updates::ConnectorUpdateCandidate,
    configuration: &crate::application_configuration::ConnectorConfiguration,
    npm: &Path,
    node: &Path,
    basis: &mut dyn FnMut() -> Result<updates::ConnectorUpdateBasis, ErrorInput>,
) -> Result<(), ErrorInput> {
    let current =
        tauri::async_runtime::block_on(npm_directory::read_directory(configuration, npm, node))?;
    updates::confirm_entry(candidate, &current, &basis()?)?;
    tauri::async_runtime::block_on(npm_directory::verify_connector(
        configuration,
        &candidate.definition,
        npm,
        node,
    ))
}

#[allow(
    clippy::disallowed_methods,
    reason = "The Connector maintenance owner re-reads the directory synchronously inside its blocking publication worker"
)]
pub(crate) fn recheck_selected_candidate_blocking(
    candidate: &updates::ConnectorUpdateCandidate,
    configuration: &crate::application_configuration::ConnectorConfiguration,
    npm: &Path,
    node: &Path,
    basis: &updates::ConnectorUpdateBasis,
) -> Result<(), ErrorInput> {
    let current =
        tauri::async_runtime::block_on(npm_directory::read_directory(configuration, npm, node))?;
    updates::confirm_entry(candidate, &current, basis)
}

fn historical_candidate(candidate: &updates::ConnectorUpdateCandidate) -> ConnectorCandidate {
    ConnectorCandidate {
        adapter: candidate.definition.adapter.clone(),
        package: candidate.definition.package.clone(),
        version: candidate.definition.version.clone(),
        source: candidate.directory.archive_url.clone(),
        catalog_sha256: candidate.directory.catalog_sha256.clone(),
        integrity: candidate.definition.integrity.clone(),
        upstream_version: candidate.definition.upstream_version.clone(),
        verified_against: candidate.definition.verified_against.clone(),
        selected_client: candidate.basis.selected_client.clone(),
    }
}

#[allow(
    clippy::disallowed_methods,
    reason = "Private Connector installation worker retains staging and synchronous final publication; the async process owner retains the finite npm child and cleanup"
)]
fn install_material_blocking(
    root: &Path,
    definition: &ConnectorDefinition,
    npm: &Path,
    node: &Path,
    selected: Option<(
        &updates::ConnectorUpdateCandidate,
        &crate::application_configuration::ConnectorConfiguration,
    )>,
    basis: &mut dyn FnMut() -> Result<updates::ConnectorUpdateBasis, ErrorInput>,
    publish_guard: impl FnOnce(&mut dyn FnMut() -> Result<(), ErrorInput>) -> Result<(), ErrorInput>,
) -> Result<AgentConnectorStatus, ErrorInput> {
    let adapter = definition.adapter.as_str();
    let target = install_root(root, &definition);
    if status(root, adapter).state == "ready"
        && read_artifact_record(&target).is_some_and(|record| {
            record.package == definition.package && record.version == definition.version
        })
    {
        return Ok(status(root, adapter));
    }
    fs::create_dir_all(root).map_err(|error| {
        let detail = format!("could not create Agent connector store {}", root.display());
        ErrorInput::source(error).context(detail)
    })?;
    let staging_owner = std::sync::Arc::new(
        tempfile::Builder::new()
            .prefix(&format!(".{adapter}-"))
            .suffix(".staging")
            .tempdir_in(root)
            .map_err(|error| {
                ErrorInput::source(error).context("could not create connector staging directory")
            })?,
    );
    let staging = fs::canonicalize(staging_owner.path()).map_err(|error| {
        ErrorInput::source(error).context("could not resolve connector staging directory")
    })?;
    if let Some((candidate, configuration)) = selected {
        tauri::async_runtime::block_on(npm::install(
            &staging_owner,
            definition,
            &candidate.definition.integrity,
            npm,
            node,
            configuration,
        ))?;
    } else {
        #[cfg(test)]
        tests::download_fixture(&staging, definition, npm, node)?;
        #[cfg(not(test))]
        return Err("Connector installation requires a confirmed candidate".into());
    }
    let installed_manifest = staging
        .join("node_modules")
        .join(&definition.package)
        .join("package.json");
    let installed_identity = fs::read_to_string(&installed_manifest)
        .map_err(|error| {
            let detail = format!("downloaded {} has no package manifest", definition.package);
            ErrorInput::source(error).context(detail)
        })
        .and_then(|manifest| {
            serde_json::from_str::<serde_json::Value>(&manifest).map_err(|error| {
                let detail = format!("downloaded {} manifest is invalid", definition.package);
                ErrorInput::source(error).context(detail)
            })
        });
    let installed_identity = match installed_identity {
        Ok(identity) => identity,
        Err(error) => {
            let _ = fs::remove_dir_all(&staging);
            return Err(ErrorInput::from(error));
        }
    };
    if installed_identity
        .get("name")
        .and_then(serde_json::Value::as_str)
        != Some(definition.package.as_str())
        || installed_identity
            .get("version")
            .and_then(serde_json::Value::as_str)
            != Some(definition.version.as_str())
    {
        let _ = fs::remove_dir_all(&staging);
        return Err(sdable_core::error::ErrorInput::message(format!(
            "downloaded connector is not {}@{}",
            definition.package, definition.version
        )));
    }
    if let Some((candidate, _)) = selected {
        if let Err(error) =
            candidates::verify_installed_integrity(&staging, &historical_candidate(candidate))
        {
            let _ = fs::remove_dir_all(&staging);
            return Err(error);
        }
    }
    let resolved_entry = match resolve_entry(&staging, &definition) {
        Ok(entry) if staging.join(&entry).is_file() => entry,
        Ok(entry) => {
            let _ = fs::remove_dir_all(&staging);
            return Err(sdable_core::error::ErrorInput::message(format!(
                "downloaded {} does not contain its declared entry {entry}",
                definition.package
            )));
        }
        Err(error) => {
            let _ = fs::remove_dir_all(&staging);
            return Err(error);
        }
    };
    let record = ArtifactRecord {
        package: definition.package.clone(),
        version: definition.version.clone(),
        sha256: artifact_digest(&staging.join(&resolved_entry))?,
        entry: resolved_entry,
    };
    if let Some((candidate, _)) = selected {
        support::publish_installed_support(&staging, &historical_candidate(candidate))?;
    }
    crate::file_publication::publish_artifact(
        &artifact_record_path(&staging),
        &serde_json::to_vec(&record).map_err(ErrorInput::from)?,
    )?;
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent).map_err(|error| {
            let detail = format!("could not publish {adapter} ACP connector: {error}");
            ErrorInput::from(error).context(detail)
        })?;
    }
    if let Some((candidate, configuration)) = selected
        && let Err(error) = confirm_update_blocking(candidate, configuration, npm, node, basis)
    {
        let _ = fs::remove_dir_all(&staging);
        return Err(error);
    }
    let mut publish = || {
        let previous = root.join(format!(".{}.previous", definition.adapter));
        if previous.exists() {
            return Err(sdable_core::error::ErrorInput::message(format!(
                "{adapter} has an interrupted connector publish; recover it first"
            )));
        }
        if target.exists() {
            fs::rename(&target, &previous).map_err(|error| {
                ErrorInput::source(error).context(format!(
                    "could not preserve the previous {adapter} connector"
                ))
            })?;
        }
        if let Err(error) = fs::rename(&staging, &target) {
            let primary = ErrorInput::source(error)
                .context(format!("could not publish {adapter} ACP connector"));
            if previous.exists()
                && let Err(handling) = fs::rename(&previous, &target)
            {
                let mut failure = crate::response::transport_error(
                    sdable_core::error::ErrorScope::named("install_agent_connector"),
                    primary,
                );
                failure.handling_failed(crate::response::transport_error(
                    sdable_core::error::ErrorScope::named("storageMaintenance"),
                    handling,
                ));
                return Err(failure.into());
            }
            return Err(primary);
        }
        if previous.exists() {
            let _ = fs::remove_dir_all(&previous);
        }
        Ok(())
    };
    if let Err(error) = publish_guard(&mut publish) {
        let _ = fs::remove_dir_all(&staging);
        return Err(error);
    }
    Ok(status(root, adapter))
}

#[cfg(test)]
#[path = "../../../../quality/cases/rust/desktop/agent_connectors/tests.rs"]
mod tests;
