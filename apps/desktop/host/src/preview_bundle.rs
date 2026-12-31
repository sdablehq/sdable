use sdable_core::error::ErrorInput;
use serde::{Deserialize, Serialize};
use std::{
    cmp::Ordering,
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    process::Command,
};

mod capabilities;
mod delivery;
mod execution;
mod installation;
mod materials;
pub(crate) use installation::{
    format_manifest as installation_format_manifest, prepare_installations,
};
mod check_projection;
#[cfg(test)]
#[path = "../../../../quality/cases/rust/desktop/preview_bundle/live_tests.rs"]
mod live_tests;
#[cfg(test)]
mod projection_tests;
mod service;
pub(crate) use service::ServiceUseGuard;

#[cfg(test)]
use delivery::{RemoteBundle, signing_payload, validate_remote_bundle};

pub const PREVIEW_BUNDLE_PROTOCOL_VERSION: u32 = 1;
#[cfg(test)]
const TRUSTED_PUBLIC_KEY: &str =
    include_str!("../../../../packages/preview-contracts/resources/preview-bundle-public-key.txt");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreviewBundleId {
    Web,
    Tauri,
}

impl PreviewBundleId {
    pub fn parse(value: &str) -> Result<Self, ErrorInput> {
        match value {
            "web" => Ok(Self::Web),
            "tauri" => Ok(Self::Tauri),
            _ => Err(sdable_core::error::ErrorInput::message(format!(
                "unknown Preview Bundle: {value}"
            ))),
        }
    }
    pub fn parse_input(value: &str) -> Result<Self, ErrorInput> {
        Self::parse(value).map_err(crate::agents::tool_rejection_source)
    }
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Web => "web",
            Self::Tauri => "tauri",
        }
    }

    fn protocol_version(self) -> u32 {
        PREVIEW_BUNDLE_PROTOCOL_VERSION
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewBundleRequirement {
    pub id: String,
    pub label: String,
    pub ready: bool,
    pub detail: Option<String>,
    pub missing_default_path: bool,
    pub configurable: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewBundleStatus {
    #[serde(default)]
    pub checks: Vec<sdable_core::checks::CheckItem>,
    pub id: String,
    pub name: String,
    pub group: String,
    pub source_kind: String,
    pub version: Option<String>,
    pub installed_version: Option<String>,
    pub installed_path: Option<String>,
    pub catalog_url: Option<String>,
    pub installed: bool,
    #[serde(default)]
    pub cleanup_pending: bool,
    pub update_available: bool,
    pub ready: bool,
    pub requirements: Vec<PreviewBundleRequirement>,
    pub error: Option<String>,
    #[serde(default)]
    pub diagnostic: Option<serde_json::Value>,
    pub checked: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct InstalledManifest {
    service_protocol: service::ServiceBundleProtocol,
    protocol_version: u32,
    id: String,
    version: String,
    entry: String,
    sha256: String,
}

struct PreviewBundleVersionState {
    installed_material: bool,
    installed_version: Option<String>,
    installed: Result<Option<InstalledManifest>, ErrorInput>,
    available: Option<Result<delivery::RemoteBundle, ErrorInput>>,
    operation_notice: Option<ErrorInput>,
    cleanup_pending: bool,
}

impl PreviewBundleVersionState {
    fn available(&self) -> Option<&delivery::RemoteBundle> {
        self.available
            .as_ref()
            .and_then(|candidate| candidate.as_ref().ok())
    }

    fn installed(&self) -> Option<&InstalledManifest> {
        self.installed.as_ref().ok().and_then(Option::as_ref)
    }

    fn update_available(&self) -> bool {
        self.installed_version
            .as_deref()
            .zip(self.available())
            .is_some_and(|(installed, available)| {
                compare_bundle_versions(installed, &available.version)
                    .is_ok_and(|ordering| ordering == Ordering::Less)
            })
    }

    fn error(&self) -> Option<ErrorInput> {
        self.installed
            .as_ref()
            .err()
            .cloned()
            .or_else(|| self.operation_notice.clone())
            .or_else(|| {
                self.available
                    .as_ref()
                    .and_then(|candidate| candidate.as_ref().err().cloned())
            })
    }
}

#[derive(Clone)]
pub struct PreviewBundleRegistry {
    root: PathBuf,
    delivery_tasks: Option<crate::managed_component_delivery::DeliveryTasks>,
    catalog_url: Option<String>,
    public_key: String,
    delivery_configuration: crate::application_configuration::ComponentDeliveryConfiguration,
    observations: std::sync::Arc<std::sync::Mutex<BTreeMap<String, PreviewBundleStatus>>>,
    candidates: std::sync::Arc<
        std::sync::Mutex<BTreeMap<String, Result<delivery::RemoteBundle, ErrorInput>>>,
    >,
}

impl PreviewBundleRegistry {
    pub(crate) fn from_configuration(
        root: PathBuf,
        delivery_configuration: crate::application_configuration::ComponentDeliveryConfiguration,
    ) -> Self {
        Self {
            root,
            delivery_tasks: None,
            catalog_url: (!delivery_configuration.catalog_url.is_empty())
                .then(|| delivery_configuration.catalog_url.clone()),
            public_key: delivery_configuration.public_key.clone(),
            delivery_configuration,
            observations: Default::default(),
            candidates: Default::default(),
        }
    }

    #[cfg(test)]
    fn new(root: PathBuf, catalog_url: Option<String>, public_key: String) -> Self {
        let app = crate::application_configuration::ApplicationConfiguration::embedded().unwrap();
        let mut config = app.delivery.preview(app.environment);
        config.environment = if catalog_url
            .as_deref()
            .is_some_and(|url| url.starts_with("https://"))
        {
            crate::application_configuration::Environment::Production
        } else {
            crate::application_configuration::Environment::Test
        };
        config.catalog_url = catalog_url.clone().unwrap_or_default();
        config.public_key = public_key;
        let mut registry = Self::from_configuration(root, config);
        registry.catalog_url = catalog_url;
        registry.delivery_tasks = Some(crate::managed_component_delivery::tests::task_owner().0);
        registry
    }

    pub(crate) fn for_delivery(&self, app: &tauri::AppHandle) -> Result<Self, ErrorInput> {
        Ok(Self {
            delivery_tasks: Some(crate::managed_component_delivery::DeliveryTasks::for_app(app)?),
            ..self.clone()
        })
    }

    pub(crate) fn installation_root(&self) -> &Path {
        &self.root
    }

    fn version_state(&self, id: PreviewBundleId) -> PreviewBundleVersionState {
        let (cleanup_pending, operation_notice) = self.installation_operation(id);
        PreviewBundleVersionState {
            installed_material: self.has_installed_material(id),
            installed_version: self
                .active_material(id)
                .ok()
                .flatten()
                .map(|active| active.version),
            installed: self.installed_manifest(id),
            available: self
                .candidates
                .lock()
                .ok()
                .and_then(|items| items.get(id.as_str()).cloned()),
            operation_notice,
            cleanup_pending,
        }
    }

    pub fn read_list(&self) -> Vec<PreviewBundleStatus> {
        [PreviewBundleId::Web, PreviewBundleId::Tauri]
            .into_iter()
            .map(|id| {
                let state = self.version_state(id);
                let version = state.installed_version.clone();
                if let Ok(observations) = self.observations.lock() {
                    if let Some(status) = observations.get(id.as_str()) {
                        if status.installed == state.installed_material
                            && status.installed_version == version
                            && status.cleanup_pending == state.cleanup_pending
                        {
                            return status.clone();
                        }
                    }
                }
                let mut status = PreviewBundleStatus {
                    checks: Vec::new(),
                    id: id.as_str().into(),
                    name: match id {
                        PreviewBundleId::Web => "web",
                        PreviewBundleId::Tauri => "tauri",
                    }
                    .into(),
                    group: "preview".into(),
                    source_kind: self.source_kind().into(),
                    update_available: state.update_available(),
                    version: state.available().map(|bundle| bundle.version.clone()),
                    installed_path: version
                        .as_deref()
                        .map(|version| self.bundle_root(id).join(version).display().to_string()),
                    catalog_url: self.catalog_url.clone(),
                    installed_version: version,
                    installed: state.installed_material,
                    cleanup_pending: state.cleanup_pending,
                    ready: false,
                    requirements: vec![],
                    error: state
                        .error()
                        .as_ref()
                        .map(|error| error.as_error().to_string()),
                    diagnostic: state
                        .error()
                        .map(|error| crate::response::diagnostic("list_preview_bundles", error)),
                    checked: false,
                };
                status.checks = check_projection::checks(&status);
                status
            })
            .collect()
    }

    fn source_kind(&self) -> &'static str {
        self.delivery_configuration.environment.source_kind()
    }

    pub fn invalidate_observations(&self) {
        if let Ok(mut observations) = self.observations.lock() {
            observations.clear();
        }
    }

    pub async fn list(
        &self,
        node: &sdable_core::node_runtime::NodeRuntimeStatus,
    ) -> Result<Vec<PreviewBundleStatus>, ErrorInput> {
        let _ = self.refresh_catalog().await;
        self.list_cached(node).await
    }

    pub async fn list_cached(
        &self,
        node: &sdable_core::node_runtime::NodeRuntimeStatus,
    ) -> Result<Vec<PreviewBundleStatus>, ErrorInput> {
        let (web, tauri) = tokio::join!(
            self.status(PreviewBundleId::Web, node),
            self.status(PreviewBundleId::Tauri, node)
        );
        let cached = self.read_list();
        let mut statuses = Vec::new();
        for (id, result) in [(PreviewBundleId::Web, web), (PreviewBundleId::Tauri, tauri)] {
            match result {
                Ok(status) => statuses.push(status),
                Err(error) => {
                    let mut status = cached
                        .iter()
                        .find(|status| status.id == id.as_str())
                        .expect("registered Bundle")
                        .clone();
                    status.ready = false;
                    status.checks.push(crate::check_projection::failed(
                        "probe",
                        status.name.clone(),
                        "check_preview_bundles",
                        error,
                    ));
                    statuses.push(status);
                }
            }
        }
        Ok(statuses)
    }

    pub async fn status(
        &self,
        id: PreviewBundleId,
        node: &sdable_core::node_runtime::NodeRuntimeStatus,
    ) -> Result<PreviewBundleStatus, ErrorInput> {
        self.status_observation(id, node)
            .await
            .map(|(status, _)| status)
    }

    pub(crate) async fn status_observation(
        &self,
        id: PreviewBundleId,
        node: &sdable_core::node_runtime::NodeRuntimeStatus,
    ) -> Result<(PreviewBundleStatus, Option<ErrorInput>), ErrorInput> {
        let owner = self.clone();
        let (state, material_error) =
            crate::control_plane::blocking::run("Preview Bundle material observation", move || {
                let state = owner.version_state(id);
                Ok((state, None::<ErrorInput>))
            })
            .await?;
        let installed_version = state.installed_version.clone();
        let current_installed = state.installed().is_some() && material_error.is_none();
        let requirements = match id {
            PreviewBundleId::Web => vec![
                node_requirement(node),
                PreviewBundleRequirement {
                    id: "capture-browser".into(),
                    label: "Chromium Capture".into(),
                    ready: current_installed,
                    detail: None,
                    missing_default_path: false,
                    configurable: false,
                },
            ],
            PreviewBundleId::Tauri => vec![node_requirement(node)],
        };
        let update_available = state.update_available();
        let ready = current_installed && requirements.iter().all(|requirement| requirement.ready);
        let classify = |error| {
            ErrorInput::from(crate::response::transport_error(
                sdable_core::error::ErrorScope::named("check_preview_bundles"),
                error,
            ))
        };
        let material_failure = state
            .installed
            .as_ref()
            .err()
            .cloned()
            .or(material_error)
            .map(classify);
        let execution_failure = material_failure.clone();
        let error = material_failure.or_else(|| state.error());
        let mut status = PreviewBundleStatus {
            checks: Vec::new(),
            id: id.as_str().into(),
            name: match id {
                PreviewBundleId::Web => "web".into(),
                PreviewBundleId::Tauri => "tauri".into(),
            },
            group: "preview".into(),
            source_kind: self.source_kind().into(),
            version: state.available().map(|bundle| bundle.version.clone()),
            installed_path: installed_version
                .as_deref()
                .map(|version| self.bundle_root(id).join(version).display().to_string()),
            catalog_url: self.catalog_url.clone(),
            installed_version,
            installed: state.installed_material,
            cleanup_pending: state.cleanup_pending,
            update_available,
            ready,
            requirements,
            error: error.as_ref().map(|error| error.as_error().to_string()),
            diagnostic: error
                .map(|error| crate::response::diagnostic("check_preview_bundles", error)),
            checked: true,
        };
        status.checks = check_projection::checks(&status);
        if let Ok(mut observations) = self.observations.lock() {
            observations.insert(id.as_str().into(), status.clone());
        }
        Ok((status, execution_failure))
    }

    pub fn entry(&self, id: PreviewBundleId) -> Result<PathBuf, ErrorInput> {
        let manifest = self.read_manifest(id)?;
        if manifest.protocol_version != id.protocol_version() {
            return Err("Preview Bundle protocol version is incompatible".into());
        }
        let path = self.bundle_dir(id, &manifest.version).join(&manifest.entry);
        Ok(path)
    }

    pub fn web_capture_dir(&self) -> Result<PathBuf, ErrorInput> {
        let manifest = self.read_manifest(PreviewBundleId::Web)?;
        Ok(self
            .bundle_dir(PreviewBundleId::Web, &manifest.version)
            .join("capture"))
    }

    fn bundle_root(&self, id: PreviewBundleId) -> PathBuf {
        self.root.join(id.as_str())
    }

    fn bundle_dir(&self, id: PreviewBundleId, version: &str) -> PathBuf {
        self.bundle_root(id).join(version)
    }

    fn has_installed_material(&self, id: PreviewBundleId) -> bool {
        self.active_material(id)
            .is_ok_and(|material| material.is_some())
    }

    fn installed_manifest(
        &self,
        id: PreviewBundleId,
    ) -> Result<Option<InstalledManifest>, ErrorInput> {
        let Some(active) = self.active_material(id)? else {
            return Ok(None);
        };
        let manifest: InstalledManifest =
            Self::read_manifest_at(&self.bundle_dir(id, &active.version))?;
        manifest.service_protocol.validate()?;
        Ok(Some(manifest))
    }

    fn read_manifest(&self, id: PreviewBundleId) -> Result<InstalledManifest, ErrorInput> {
        (self
            .version_state(id)
            .installed?
            .ok_or_else(|| format!("{} Preview Bundle is not installed", id.as_str())))
        .map_err(ErrorInput::message)
    }

    fn read_manifest_at<T: serde::de::DeserializeOwned>(directory: &Path) -> Result<T, ErrorInput> {
        let path = directory.join("manifest.json");
        let contents = fs::read(&path).map_err(|error| {
            let detail = format!("Preview Bundle manifest is unavailable: {error}");
            ErrorInput::from(materials::MaterialsFailure::from(
                ErrorInput::from(error).context(detail),
            ))
        })?;
        serde_json::from_slice(&contents).map_err(|error| {
            let detail = format!("Preview Bundle manifest is invalid: {error}");
            ErrorInput::from(materials::MaterialsFailure::from(
                ErrorInput::from(error).context(detail),
            ))
        })
    }
}

fn node_requirement(
    node: &sdable_core::node_runtime::NodeRuntimeStatus,
) -> PreviewBundleRequirement {
    PreviewBundleRequirement {
        id: "node".into(),
        label: "Node.js".into(),
        ready: node.executable_ready(),
        detail: node.version.clone(),
        missing_default_path: !node.available,
        configurable: false,
    }
}

fn compare_bundle_versions(left: &str, right: &str) -> Result<Ordering, ErrorInput> {
    Ok(parse_bundle_version(left)?.cmp(&parse_bundle_version(right)?))
}

fn parse_bundle_version(value: &str) -> Result<(u64, u64, u64), ErrorInput> {
    let parts = value
        .split('.')
        .map(str::parse::<u64>)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| {
            ErrorInput::message(format!(
                "Preview Bundle version is not stable semantic version: {value}"
            ))
        })?;
    match parts.as_slice() {
        [major, minor, patch] => Ok((*major, *minor, *patch)),
        _ => Err(sdable_core::error::ErrorInput::message(format!(
            "Preview Bundle version is not stable semantic version: {value}"
        ))),
    }
}
#[cfg(test)]
mod tests;
