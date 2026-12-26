use crate::managed_component_delivery as delivery;
use sdable_core::error::ErrorInput;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Path, PathBuf},
};

pub(crate) mod cua;
pub(crate) mod kata;
mod shared;
pub(crate) use shared::Action;
mod installation;
pub(crate) mod speech;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    Tilt,
    Cua,
    Kata,
    Speech,
}
impl Kind {
    fn id(self) -> &'static str {
        match self {
            Self::Tilt => "tilt",
            Self::Cua => "cua",
            Self::Kata => "kata",
            Self::Speech => "speech",
        }
    }
    fn name(self) -> &'static str {
        match self {
            Self::Tilt => "Tilt",
            Self::Cua => "CUA",
            Self::Kata => "Kata Linux",
            Self::Speech => "Qwen3-ASR",
        }
    }
    fn scope(self) -> &'static str {
        match self {
            Self::Tilt => "managedTilt",
            Self::Cua | Self::Speech | Self::Kata => "storageMaintenance",
        }
    }
    fn entry(self) -> &'static str {
        match (self, cfg!(windows)) {
            (Self::Kata, _) => "vmlinux",
            (Self::Speech, _) => speech::pin().entry.as_str(),
            (Self::Tilt, false) => "tilt",
            (Self::Tilt, true) => "tilt.exe",
            (Self::Cua, false) => "cua-driver",
            (Self::Cua, true) => "cua-driver.exe",
        }
    }
    fn required_files(self) -> Vec<&'static str> {
        match self {
            Self::Speech | Self::Kata => vec![self.entry()],
            Self::Tilt => vec![self.entry(), "LICENSE", "README.md"],
            Self::Cua if cfg!(windows) => vec![
                self.entry(),
                "cua-driver-uia.exe",
                "cua-cursor-theme.exe",
                "cua_driver_sdk.dll",
                "LICENSE.md",
            ],
            Self::Cua => vec![self.entry(), "LICENSE.md"],
        }
    }
}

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
    fn signing_payload(&self, kind: Kind) -> String {
        [
            format!("sdable-{}-asset-v1", kind.id()),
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
pub(crate) struct ComponentStatus {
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
    pub control_supported: bool,
    pub update_available: bool,
    pub in_use: bool,
    pub checked: bool,
    pub cleanup_pending: bool,
    pub requirements: Vec<crate::preview_bundle::PreviewBundleRequirement>,
    pub error: Option<String>,
    pub diagnostic: Option<serde_json::Value>,
}

#[derive(Clone)]
pub(crate) struct ManagedComponent {
    kind: Kind,
    root: PathBuf,
    delivery_tasks: Option<delivery::DeliveryTasks>,
    catalog_url: Option<String>,
    source_kind: String,
    public_key: String,
    distribution: Distribution,
    delivery_configuration: crate::application_configuration::ComponentDeliveryConfiguration,
}

impl ManagedComponent {
    pub(crate) fn tilt_for_state(state: &crate::RegistryState) -> Result<Self, ErrorInput> {
        let config = &state.application_configuration;
        let mut owner = Self::tilt_from_configuration(
            state.management_root.join("components/tilt"),
            config.delivery.tilt(config.environment),
        )
        .map_err(|e| failure(Kind::Tilt, e))?;
        owner.delivery_tasks = Some(delivery::DeliveryTasks::for_app(&state.app_handle)?);
        Ok(owner)
    }

    pub(crate) fn tilt_from_configuration(
        root: PathBuf,
        delivery_configuration: crate::application_configuration::ComponentDeliveryConfiguration,
    ) -> Result<Self, ErrorInput> {
        Self::configured(
            Kind::Tilt,
            root,
            delivery_configuration,
            serde_json::from_str(DISTRIBUTION)?,
        )
    }

    fn configured(
        kind: Kind,
        root: PathBuf,
        delivery_configuration: crate::application_configuration::ComponentDeliveryConfiguration,
        distribution: Distribution,
    ) -> Result<Self, ErrorInput> {
        Ok(Self {
            kind,
            root,
            delivery_tasks: None,
            catalog_url: Some(delivery_configuration.catalog_url.clone()),
            source_kind: delivery_configuration.environment.source_kind().into(),
            public_key: delivery_configuration.public_key.clone(),
            distribution,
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
                != if self.kind == Kind::Speech {
                    "any"
                } else if cfg!(windows) {
                    "win32-x64"
                } else {
                    "darwin-arm64"
                }
        {
            return Err("Component differs from the supported upstream material".into());
        }
        if self.kind == Kind::Kata {
            kata::validate(asset)?;
        }
        if self.kind == Kind::Speech {
            speech::validate(asset)?;
        }
        if self.kind == Kind::Cua {
            cua::validate(asset)?;
        }
        self.validate_identity(asset)
    }

    fn validate_identity(&self, asset: &Asset) -> Result<(), ErrorInput> {
        let platform = match (std::env::consts::OS, std::env::consts::ARCH) {
            ("windows", "x86_64") => "windows",
            ("macos", "aarch64") => "darwin",
            _ => return Err("Unsupported component target".into()),
        };
        let (platform, arch) = if self.kind == Kind::Speech {
            ("any", "any")
        } else {
            (platform, std::env::consts::ARCH)
        };
        if asset.schema_version != 1
            || asset.entry != self.kind.entry()
            || asset.required_files != self.kind.required_files()
            || !is_digest(&asset.sha256)
            || !is_digest(&asset.binary_sha256)
            || semver::Version::parse(&asset.version).is_err()
            || asset.size_bytes == 0
            || asset.notices_text.trim().is_empty()
            || asset.platform != platform
            || asset.arch != arch
        {
            return Err("Component asset identity or platform is unsupported".into());
        }
        if self.kind == Kind::Speech && asset == &speech::local_import() {
            return Ok(());
        }
        delivery::verify_signature(
            &self.public_key,
            &asset.signature,
            asset.signing_payload(self.kind).as_bytes(),
        )
    }

    async fn read_candidate(&self) -> Result<Asset, ErrorInput> {
        let url = self
            .catalog_url
            .as_deref()
            .ok_or("Component asset catalog URL is not configured")?;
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
        if asset.signature.is_empty() {
            return Err("A remote component requires a signed catalog".into());
        }
        self.validate_asset(&asset)?;
        let artifact = delivery::resolve_artifact_url(
            url,
            &asset.url,
            self.delivery_configuration.environment,
        )?;
        if matches!(self.kind, Kind::Speech | Kind::Kata)
            && self.delivery_configuration.environment
                == crate::application_configuration::Environment::Production
            && artifact != self.distribution.url
        {
            return Err("Data components must come from the pinned upstream URL".into());
        }
        Ok(asset)
    }

    pub(crate) async fn report_status(
        &self,
        checked: bool,
        in_use: bool,
    ) -> Result<ComponentStatus, ErrorInput> {
        self.status_observation(checked, in_use)
            .await
            .map(|(status, _)| status)
    }

    pub(crate) async fn status_observation(
        &self,
        checked: bool,
        in_use: bool,
    ) -> Result<(ComponentStatus, Option<ErrorInput>), ErrorInput> {
        let owner = self.clone();
        let (mut status, error) =
            crate::control_plane::blocking::run("Component observation", move || {
                Ok(owner.status_observation_blocking(in_use))
            })
            .await?;
        let mut errors = error.into_iter().collect::<Vec<_>>();
        if checked {
            status.checks.retain(|check| check.id != "catalog");
            status.checks.push(match self.read_candidate().await {
                Ok(_) => {
                    crate::check_projection::condition("catalog", "Component catalog", true, "", "")
                }
                Err(error) => {
                    let error = failure(self.kind, error);
                    let check = crate::check_projection::failed(
                        "catalog",
                        "Component catalog",
                        self.kind.scope(),
                        error.clone(),
                    );
                    errors.push(error);
                    check
                }
            });
        }
        status.checked = checked;
        let error = (!errors.is_empty())
            .then(|| ErrorInput::combined("Component observations failed", errors));
        status.error = error.as_ref().map(|error| error.as_error().to_string());
        status.diagnostic = error
            .clone()
            .map(|error| crate::response::diagnostic(self.kind.scope(), error));
        Ok((status, error))
    }

    fn installed_identity(&self) -> Result<Option<Asset>, ErrorInput> {
        let dir = self.directory();
        if !dir.try_exists()? {
            return Ok(None);
        }
        let asset = read_record(&dir)?;
        self.validate_asset(&asset)?;
        self.verify_material(&dir, &asset)?;
        Ok(Some(asset))
    }

    fn verify_material(&self, dir: &Path, asset: &Asset) -> Result<(), ErrorInput> {
        if self.kind == Kind::Cua {
            cua::verify(dir)?;
        }
        validate_files(dir, asset, self.kind)
    }

    // The pre-catalog CUA build only installed pinned driver files and a license.
    // Never trust an unverified receipt or an unrecognized digest for migration.
    fn legacy_cua(&self) -> Result<bool, ErrorInput> {
        self.legacy_at(&self.directory())
    }

    fn legacy_at(&self, path: &Path) -> Result<bool, ErrorInput> {
        let name = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or_default();
        if name.strip_prefix(".retired-").unwrap_or(name) != self.distribution.archive_sha256 {
            return Ok(false);
        }
        if self.kind != Kind::Cua
            || !path.try_exists()?
            || path.join("asset-v1.json").try_exists()?
        {
            return Ok(false);
        }
        cua::verify(path)?;
        let notices = path.join("THIRD-PARTY-NOTICES.txt");
        if notices.try_exists()? && fs::read(&notices)? != fs::read(path.join("LICENSE.md"))? {
            return Err("Unrecognized notices in legacy CUA installation".into());
        }
        Ok(true)
    }

    fn installed_assets(&self) -> Result<Vec<Asset>, ErrorInput> {
        let mut assets = Vec::new();
        for dir in self.material_directories()? {
            let asset = read_record(&dir)?;
            if dir == self.directory() {
                self.validate_asset(&asset)?;
            } else {
                self.validate_identity(&asset)?;
            }
            assets.push(asset);
        }
        assets.sort_by(|a, b| {
            semver::Version::parse(&a.version)
                .ok()
                .cmp(&semver::Version::parse(&b.version).ok())
        });
        Ok(assets)
    }

    pub(crate) fn entry(&self) -> Result<Option<PathBuf>, ErrorInput> {
        self.installed_identity()
            .map(|asset| asset.map(|_| self.directory().join(self.kind.entry())))
            .map_err(|e| failure(self.kind, e))
    }

    fn status_blocking(&self, in_use: bool) -> ComponentStatus {
        self.status_observation_blocking(in_use).0
    }

    fn status_observation_blocking(&self, in_use: bool) -> (ComponentStatus, Option<ErrorInput>) {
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
        let observation = installed
            .as_ref()
            .map_err(Clone::clone)
            .and_then(|_| match current {
                Some(asset) => self.verify_material(&self.directory(), asset),
                None => Ok(()),
            });
        let legacy = current.is_none() && self.legacy_cua().unwrap_or(false);
        let observation = observation.and_then(|_| {
            if current.is_none() && !legacy && self.directory().try_exists()? {
                return Err("Component directory lacks a valid signed receipt".into());
            }
            Ok(())
        });
        let ready = current.is_some() && observation.is_ok();
        let retired = self.retired_directories();
        let mut checks = vec![crate::check_projection::condition(
            "installation",
            self.kind.name(),
            ready,
            "componentMissing",
            "Current component is unavailable",
        )];
        let mut failures = Vec::new();
        for (id, title, result) in [
            ("installedMaterial", "Installed component", observation),
            ("catalog", "Component catalog", Ok(())),
            (
                "cleanup",
                "Component cleanup",
                retired.as_ref().map(|_| ()).map_err(Clone::clone),
            ),
        ] {
            let check = match result {
                Err(error) => {
                    let error = failure(self.kind, error);
                    let check = crate::check_projection::failed(
                        id,
                        title,
                        self.kind.scope(),
                        error.clone(),
                    );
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
            .then(|| ErrorInput::combined("Component observations failed", failures));
        let check_failure = error.clone();
        let status = ComponentStatus {
            checks,
            id: self.kind.id(),
            name: self.kind.name(),
            group: "base",
            source_kind: self.source_kind.clone(),
            catalog_url: self.catalog_url.clone(),
            version: self.distribution.version.clone(),
            installed_version: present
                .map(|asset| asset.version.clone())
                .or_else(|| legacy.then(|| self.distribution.version.clone())),
            installed_path: present
                .map(|asset| self.root.join(&asset.sha256).display().to_string()),
            installed: present.is_some() || legacy,
            ready,
            control_supported: self.kind == Kind::Cua
                && cfg!(all(target_os = "macos", target_arch = "aarch64")),
            update_available: current.is_none() && (present.is_some() || legacy),
            in_use,
            checked: false,
            cleanup_pending: retired.as_ref().is_ok_and(|paths| !paths.is_empty()),
            requirements: vec![],
            error: error.as_ref().map(|error| error.as_error().to_string()),
            diagnostic: error.map(|error| crate::response::diagnostic(self.kind.scope(), error)),
        };
        (status, check_failure)
    }
}

fn receipt_file(name: &str) -> bool {
    matches!(
        name,
        "asset-v1.json"
            | "asset-v1.json.lock"
            | "THIRD-PARTY-NOTICES.txt"
            | "THIRD-PARTY-NOTICES.txt.lock"
    )
}

fn read_record(directory: &Path) -> Result<Asset, ErrorInput> {
    native_filesystem::directory_identity(directory)?;
    let record = native_filesystem::open_regular(&directory.join("asset-v1.json"))?;
    if record.metadata()?.len() > 8 * 1024 * 1024 {
        return Err("Oversized component receipt".into());
    }
    let asset: Asset = serde_json::from_reader(record)?;
    let name = directory
        .file_name()
        .and_then(|s| s.to_str())
        .ok_or("Invalid component directory")?;
    if !is_digest(&asset.sha256) || name.strip_prefix(".retired-").unwrap_or(name) != asset.sha256 {
        return Err("Component receipt does not match its directory".into());
    }
    Ok(asset)
}

fn validate_files(directory: &Path, asset: &Asset, kind: Kind) -> Result<(), ErrorInput> {
    for relative in &asset.required_files {
        let metadata = fs::symlink_metadata(directory.join(relative)).map_err(ErrorInput::from)?;
        if !metadata.is_file() || native_filesystem::is_link(&metadata) {
            return Err("Component is missing a required regular file".into());
        }
    }
    // Data is hashed during transfer and before inference. A status refresh only reads metadata.
    if kind == Kind::Speech
        && fs::symlink_metadata(directory.join(&asset.entry))?.len() != asset.size_bytes
    {
        return Err("Incorrect speech model size".into());
    }
    if kind == Kind::Kata {
        kata::verify(&directory.join(&asset.entry))?;
    }
    if kind == Kind::Tilt {
        let mut binary = native_filesystem::open_regular(&directory.join(&asset.entry))?;
        let mut hash = Sha256::new();
        std::io::copy(&mut binary, &mut hash)?;
        if format!("{:x}", hash.finalize()) != asset.binary_sha256 {
            return Err("Component executable differs from the signed upstream asset".into());
        }
    }
    let mut notices = native_filesystem::open_regular(&directory.join("THIRD-PARTY-NOTICES.txt"))?;
    let mut contents = String::new();
    if notices.metadata()?.len() != asset.notices_text.len() as u64
        || std::io::Read::read_to_string(&mut notices, &mut contents)? != asset.notices_text.len()
        || contents != asset.notices_text
    {
        return Err("Component notices differ from their signed source".into());
    }
    Ok(())
}

fn is_digest(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase())
}

fn failure(kind: Kind, error: ErrorInput) -> ErrorInput {
    sdable_core::error::ErrorScope::named(kind.scope())
        .capture(error)
        .into()
}
