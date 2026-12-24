use crate::managed_component_delivery as delivery;
use sdable_core::error::ErrorInput;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Path, PathBuf},
};

mod installation;
#[cfg(test)]
pub(crate) mod tests;
mod windows_archive;

#[cfg(windows)]
const DISTRIBUTION: &str =
    include_str!("../../../../third-party/tilt/distribution.windows-x64.json");
#[cfg(not(windows))]
const DISTRIBUTION: &str = include_str!("../../../../third-party/tilt/distribution.json");

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Distribution {
    version: String,
    platform: String,
    url: String,
    archive_sha256: String,
    binary_sha256: String,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Asset {
    schema_version: u32,
    version: String,
    platform: String,
    arch: String,
    upstream_url: String,
    url: String,
    size_bytes: u64,
    sha256: String,
    binary_sha256: String,
    entry: String,
    required_files: Vec<String>,
    notices_text: String,
    signature: String,
}

impl Asset {
    fn signing_payload(&self) -> String {
        [
            "sdable-tilt-asset-v1".into(),
            self.schema_version.to_string(),
            self.version.clone(),
            self.platform.clone(),
            self.arch.clone(),
            self.upstream_url.clone(),
            self.size_bytes.to_string(),
            self.sha256.clone(),
            self.binary_sha256.clone(),
            self.entry.clone(),
            self.required_files.join(","),
            format!("{:x}", Sha256::digest(self.notices_text.as_bytes())),
        ]
        .join("\n")
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TiltStatus {
    pub checks: Vec<sdable_core::checks::CheckItem>,
    pub id: &'static str,
    pub name: &'static str,
    pub group: &'static str,
    pub source_kind: String,
    pub catalog_url: Option<String>,
    pub version: String,
    pub installed_version: Option<String>,
    pub installed_path: Option<String>,
    pub installed: bool,
    pub ready: bool,
    pub update_available: bool,
    pub in_use: bool,
    pub checked: bool,
    pub cleanup_pending: bool,
    pub requirements: Vec<crate::preview_bundle::PreviewBundleRequirement>,
    pub error: Option<String>,
    pub diagnostic: Option<serde_json::Value>,
}

#[derive(Clone)]
pub(crate) struct ManagedTilt {
    root: PathBuf,
    delivery_tasks: Option<delivery::DeliveryTasks>,
    catalog_url: Option<String>,
    source_kind: String,
    public_key: String,
    distribution: Distribution,
    delivery_configuration: crate::application_configuration::ComponentDeliveryConfiguration,
}

impl ManagedTilt {
    pub(crate) fn for_state(state: &crate::RegistryState) -> Result<Self, ErrorInput> {
        let config = &state.application_configuration;
        let mut owner = Self::from_configuration(
            state.management_root.join("components/tilt"),
            config.delivery.tilt(config.environment),
        )
        .map_err(failure)?;
        owner.delivery_tasks = Some(delivery::DeliveryTasks::for_app(&state.app_handle)?);
        Ok(owner)
    }

    pub(crate) fn from_configuration(
        root: PathBuf,
        delivery_configuration: crate::application_configuration::ComponentDeliveryConfiguration,
    ) -> Result<Self, ErrorInput> {
        Ok(Self {
            root,
            delivery_tasks: None,
            catalog_url: Some(delivery_configuration.catalog_url.clone()),
            source_kind: delivery_configuration.environment.source_kind().into(),
            public_key: delivery_configuration.public_key.clone(),
            distribution: serde_json::from_str(DISTRIBUTION).map_err(ErrorInput::from)?,
            delivery_configuration,
        })
    }

    fn directory(&self) -> PathBuf {
        self.root.join(&self.distribution.archive_sha256)
    }

    fn validate_asset(&self, asset: &Asset) -> Result<(), ErrorInput> {
        if asset.version != self.distribution.version
            || asset.sha256 != self.distribution.archive_sha256
            || asset.binary_sha256 != self.distribution.binary_sha256
            || asset.upstream_url != self.distribution.url
            || self.distribution.platform
                != if cfg!(windows) {
                    "win32-x64"
                } else {
                    "darwin-arm64"
                }
        {
            return Err("Tilt asset differs from this Host's supported upstream material".into());
        }
        self.validate_identity(asset)
    }

    fn validate_identity(&self, asset: &Asset) -> Result<(), ErrorInput> {
        let (platform, entry) = match (std::env::consts::OS, std::env::consts::ARCH) {
            ("windows", "x86_64") => ("windows", "tilt.exe"),
            ("macos", "aarch64") => ("darwin", "tilt"),
            _ => return Err("Unsupported Tilt target".into()),
        };
        if asset.schema_version != 1
            || asset.entry != entry
            || asset.required_files != [entry, "LICENSE", "README.md"]
            || !is_digest(&asset.sha256)
            || !is_digest(&asset.binary_sha256)
            || semver::Version::parse(&asset.version).is_err()
            || asset.size_bytes == 0
            || asset.notices_text.trim().is_empty()
            || asset.platform != platform
            || asset.arch != std::env::consts::ARCH
        {
            return Err("Tilt asset identity or platform is unsupported".into());
        }
        delivery::verify_signature(
            &self.public_key,
            &asset.signature,
            asset.signing_payload().as_bytes(),
        )
    }

    async fn read_candidate(&self) -> Result<Asset, ErrorInput> {
        let url = self
            .catalog_url
            .as_deref()
            .ok_or("Tilt asset catalog URL is not configured")?;
        delivery::validate_source(url, self.delivery_configuration.environment)?;
        let asset: Asset = serde_json::from_slice(
            &delivery::fetch_bytes(
                url,
                8 * 1024 * 1024,
                &self.delivery_configuration.network,
                self.delivery_configuration.environment,
            )
            .await?,
        )
        .map_err(ErrorInput::from)?;
        self.validate_asset(&asset)?;
        let _artifact = delivery::resolve_artifact_url(
            url,
            &asset.url,
            self.delivery_configuration.environment,
        )?;
        Ok(asset)
    }

    pub(crate) async fn report_status(
        &self,
        checked: bool,
        in_use: bool,
    ) -> Result<TiltStatus, ErrorInput> {
        self.status_observation(checked, in_use)
            .await
            .map(|(status, _)| status)
    }

    pub(crate) async fn status_observation(
        &self,
        checked: bool,
        in_use: bool,
    ) -> Result<(TiltStatus, Option<ErrorInput>), ErrorInput> {
        let owner = self.clone();
        let (mut status, error) =
            crate::control_plane::blocking::run("Tilt observation", move || {
                Ok(owner.status_observation_blocking(in_use))
            })
            .await?;
        let mut errors = error.into_iter().collect::<Vec<_>>();
        if checked {
            status.checks.retain(|check| check.id != "catalog");
            status.checks.push(match self.read_candidate().await {
                Ok(_) => {
                    crate::check_projection::condition("catalog", "Tilt catalog", true, "", "")
                }
                Err(error) => {
                    let error = failure(error);
                    let check = crate::check_projection::failed(
                        "catalog",
                        "Tilt catalog",
                        "managedTilt",
                        error.clone(),
                    );
                    errors.push(error);
                    check
                }
            });
        }
        status.checked = checked;
        let error =
            (!errors.is_empty()).then(|| ErrorInput::combined("Tilt observations failed", errors));
        status.error = error.as_ref().map(|error| error.as_error().to_string());
        status.diagnostic = error
            .clone()
            .map(|error| crate::response::diagnostic("managedTilt", error));
        Ok((status, error))
    }

    fn read_installed(&self, directory: &Path) -> Result<Asset, ErrorInput> {
        serde_json::from_slice(
            &fs::read(directory.join("asset-v1.json")).map_err(ErrorInput::from)?,
        )
        .map_err(ErrorInput::from)
    }

    fn installed_identity(&self) -> Result<Option<Asset>, ErrorInput> {
        match fs::read(self.directory().join("asset-v1.json")) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error.into()),
            Ok(bytes) => serde_json::from_slice(&bytes)
                .map(Some)
                .map_err(ErrorInput::from),
        }
    }

    fn installed_assets(&self) -> Result<Vec<Asset>, ErrorInput> {
        let entries = match fs::read_dir(&self.root) {
            Ok(entries) => entries,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(vec![]),
            Err(error) => return Err(error.into()),
        };
        entries
            .filter_map(|entry| match entry {
                Ok(entry) if entry.file_name().to_str().is_some_and(is_digest) => {
                    Some(self.read_installed(&entry.path()))
                }
                Ok(_) => None,
                Err(error) => Some(Err(error.into())),
            })
            .collect()
    }

    pub(crate) fn entry(&self) -> Result<Option<PathBuf>, ErrorInput> {
        self.installed_identity()
            .map(|asset| asset.map(|value| self.directory().join(value.entry)))
            .map_err(failure)
    }

    fn status_blocking(&self, in_use: bool) -> TiltStatus {
        self.status_observation_blocking(in_use).0
    }

    fn status_observation_blocking(&self, in_use: bool) -> (TiltStatus, Option<ErrorInput>) {
        let installed = self.installed_assets();
        let current = installed.as_ref().ok().and_then(|assets| {
            assets
                .iter()
                .find(|asset| asset.sha256 == self.distribution.archive_sha256)
        });
        let present = installed
            .as_ref()
            .ok()
            .and_then(|assets| current.or_else(|| assets.last()));
        let ready = current.is_some();
        let retired = self.retired_directories();
        let mut checks = vec![crate::check_projection::condition(
            "installation",
            "Tilt",
            current.is_some(),
            "componentMissing",
            "Current Tilt component is unavailable",
        )];
        let mut failures = Vec::new();
        for (id, title, result) in [
            (
                "installedMaterial",
                "Installed Tilt material",
                installed.as_ref().map(|_| ()).map_err(Clone::clone),
            ),
            ("catalog", "Tilt catalog", Ok(())),
            (
                "cleanup",
                "Tilt cleanup",
                retired.as_ref().map(|_| ()).map_err(Clone::clone),
            ),
        ] {
            let check = match result {
                Err(error) => {
                    let error = failure(error);
                    let check =
                        crate::check_projection::failed(id, title, "managedTilt", error.clone());
                    failures.push(error);
                    check
                }
                Ok(()) if id == "catalog" => crate::check_projection::not_run(id, title, &[]),
                Ok(()) if id == "installedMaterial" && current.is_none() => {
                    crate::check_projection::not_run(id, title, &["installation"])
                }
                Ok(()) => crate::check_projection::condition(id, title, true, "", ""),
            };
            checks.push(check);
        }
        let error = (!failures.is_empty())
            .then(|| ErrorInput::combined("Tilt observations failed", failures));
        let check_failure = error.clone();
        let status = TiltStatus {
            checks,
            id: "tilt",
            name: "Tilt",
            group: "base",
            source_kind: self.source_kind.clone(),
            catalog_url: self.catalog_url.clone(),
            version: self.distribution.version.clone(),
            installed_version: present.map(|asset| asset.version.clone()),
            installed_path: present
                .map(|asset| self.root.join(&asset.sha256).display().to_string()),
            installed: present.is_some(),
            ready,
            update_available: current.is_none() && present.is_some(),
            in_use,
            checked: false,
            cleanup_pending: retired.as_ref().is_ok_and(|paths| !paths.is_empty()),
            requirements: vec![],
            error: error.as_ref().map(|error| error.as_error().to_string()),
            diagnostic: error.map(|error| crate::response::diagnostic("managedTilt", error)),
        };
        (status, check_failure)
    }
}

fn validate_files(directory: &Path, asset: &Asset) -> Result<(), ErrorInput> {
    for relative in &asset.required_files {
        let metadata = fs::symlink_metadata(directory.join(relative)).map_err(ErrorInput::from)?;
        if !metadata.is_file() || native_filesystem::is_link(&metadata) {
            return Err("Tilt asset is missing a required regular file".into());
        }
    }
    let bytes = fs::read(directory.join(&asset.entry)).map_err(ErrorInput::from)?;
    if format!("{:x}", Sha256::digest(&bytes)) != asset.binary_sha256 {
        return Err("Tilt executable differs from the signed upstream asset".into());
    }
    if fs::read_to_string(directory.join("THIRD-PARTY-NOTICES.txt")).map_err(ErrorInput::from)?
        != asset.notices_text
    {
        return Err("Tilt notices differ from their signed source".into());
    }
    Ok(())
}

fn is_digest(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase())
}

fn failure(error: ErrorInput) -> ErrorInput {
    sdable_core::error::ErrorScope::named("managedTilt")
        .capture(error)
        .into()
}
