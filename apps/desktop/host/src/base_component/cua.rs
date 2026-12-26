//! One content-addressed driver per application, independent of Preview bundles.
use super::{ComponentStatus, Distribution, Kind, ManagedComponent};
use crate::application_configuration::ComponentDeliveryConfiguration;
use crate::managed_component_delivery as delivery;
use sdable_core::error::ErrorInput;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::{self, Read},
    path::{Path, PathBuf},
};

const MAC: &str = include_str!("../../../../../third-party/cua/distribution.json");
const WINDOWS: &str = include_str!("../../../../../third-party/cua/distribution.windows-x64.json");
const LICENSE: &str = include_str!("../../../../../third-party/cua/LICENSE.md");

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Pin {
    version: String,
    platform: String,
    archive_sha256: String,
    size_bytes: u64,
    url: String,
    binary_sha256: Option<String>,
    #[serde(default)]
    files: BTreeMap<String, String>,
}

impl Pin {
    fn read(windows: bool) -> Result<Self, ErrorInput> {
        let mut pin: Self = serde_json::from_str(if windows { WINDOWS } else { MAC })?;
        if windows {
            // The Node binding belongs to the SDK client, not the runtime.
            pin.files.remove("cua_driver_node_runtime.node");
            if pin.platform != "win32-x64"
                || pin.files.len() != 4
                || [
                    "cua-driver.exe",
                    "cua-driver-uia.exe",
                    "cua-cursor-theme.exe",
                    "cua_driver_sdk.dll",
                ]
                .iter()
                .any(|name| !pin.files.contains_key(*name))
            {
                return Err("Invalid Windows CUA distribution".into());
            }
        } else {
            if pin.platform != "darwin-arm64" || !pin.files.is_empty() {
                return Err("Invalid macOS CUA distribution".into());
            }
            pin.files.insert(
                "cua-driver".into(),
                pin.binary_sha256.take().ok_or("Missing CUA identity")?,
            );
        }
        Ok(pin)
    }
    fn entry(&self) -> &'static str {
        if self.platform == "win32-x64" {
            "cua-driver.exe"
        } else {
            "cua-driver"
        }
    }
    fn verify(&self, directory: &Path) -> Result<(), ErrorInput> {
        native_filesystem::directory_identity(directory)?;
        let mut count = 0;
        for item in fs::read_dir(directory)? {
            let path = item?.path();
            let mut file = native_filesystem::open_regular(&path)?;
            let name = path
                .file_name()
                .and_then(|x| x.to_str())
                .ok_or("Invalid CUA file")?;
            if super::receipt_file(name) {
                continue;
            }
            if name == "LICENSE.md" {
                if file.metadata()?.len() != LICENSE.len() as u64
                    || fs::read(&path)? != LICENSE.as_bytes()
                {
                    return Err("Invalid CUA license".into());
                }
            } else {
                let expected = self
                    .files
                    .get(name)
                    .ok_or("Unexpected file in CUA directory")?;
                if file.metadata()?.len() > 256 * 1024 * 1024 {
                    return Err("Invalid CUA size".into());
                }
                let mut hash = Sha256::new();
                io::copy(&mut file, &mut hash)?;
                if format!("{:x}", hash.finalize()) != *expected {
                    return Err("CUA file integrity check failed".into());
                }
            }
            count += 1;
        }
        if count != self.files.len() + 1 {
            return Err("CUA installation is incomplete".into());
        }
        Ok(())
    }
    fn extract(&self, archive: &Path, dir: &Path) -> Result<(), ErrorInput> {
        let input = native_filesystem::open_regular(archive)?;
        if self.platform == "win32-x64" {
            let mut zip = zip::ZipArchive::new(input).map_err(ErrorInput::source)?;
            for name in self.files.keys() {
                let key = format!("cua-driver-rs-{}-windows-x86_64/{name}", self.version);
                let entry = zip.by_name(&key).map_err(ErrorInput::source)?;
                if !entry.is_file() || entry.is_symlink() || entry.name_raw() != key.as_bytes() {
                    return Err("Invalid CUA archive member".into());
                }
                extract_file(entry, &dir.join(name))?;
            }
        } else {
            let mut tar = tar::Archive::new(flate2::read::GzDecoder::new(input));
            let key = format!("cua-driver-rs-{}-darwin-arm64/cua-driver", self.version);
            for item in tar.entries()? {
                let entry = item?;
                if entry.path_bytes().as_ref() == key.as_bytes()
                    && entry.header().entry_type().is_file()
                {
                    extract_file(entry, &dir.join(self.entry()))?;
                    #[cfg(unix)]
                    {
                        use std::os::unix::fs::PermissionsExt;
                        fs::set_permissions(
                            dir.join(self.entry()),
                            fs::Permissions::from_mode(0o755),
                        )?;
                    }
                }
            }
        }
        fs::write(dir.join("LICENSE.md"), LICENSE)?;
        self.verify(dir)
    }
}

fn extract_file(input: impl Read, path: &Path) -> Result<(), ErrorInput> {
    const LIMIT: u64 = 256 * 1024 * 1024;
    let mut output = File::create_new(path)?;
    if io::copy(&mut input.take(LIMIT + 1), &mut output)? > LIMIT {
        return Err("CUA file exceeds size limit".into());
    }
    Ok(())
}

pub(crate) struct Driver {
    pub(crate) path: PathBuf,
    _lease: File,
}
#[cfg(test)]
impl Driver {
    pub(crate) fn fixture(path: PathBuf) -> Self {
        Self {
            path,
            _lease: tempfile::tempfile().unwrap(),
        }
    }
}

impl ManagedComponent {
    pub(crate) fn cua_from_configuration(
        root: &Path,
        config: ComponentDeliveryConfiguration,
    ) -> Result<Self, ErrorInput> {
        let pin = Pin::read(cfg!(windows))?;
        let binary_sha256 = pin.files[pin.entry()].clone();
        Self::configured(
            Kind::Cua,
            root.join("components/cua"),
            config,
            Distribution {
                version: pin.version,
                platform: pin.platform,
                url: pin.url,
                archive_sha256: pin.archive_sha256,
                binary_sha256,
            },
        )
    }

    pub(crate) fn cua_for_state(state: &crate::RegistryState) -> Result<Self, ErrorInput> {
        let config = &state.application_configuration;
        let mut owner = Self::cua_from_configuration(
            &state.management_root,
            config.delivery.cua(config.environment),
        )?;
        owner.delivery_tasks = Some(delivery::DeliveryTasks::for_app(&state.app_handle)?);
        Ok(owner)
    }

    fn lock(&self, exclusive: bool) -> Result<File, ErrorInput> {
        if self.kind != Kind::Cua {
            return Err("Not a CUA component".into());
        }
        fs::create_dir_all(&self.root)?;
        native_filesystem::directory_identity(&self.root)?;
        let lock = native_filesystem::open_lock(&self.root.join("use.lock"), false)?;
        if exclusive {
            lock.try_lock()
        } else {
            lock.try_lock_shared()
        }
        .map_err(|_| "CUA is in use or being updated")?;
        Ok(lock)
    }
    pub(crate) async fn cua_operation(
        &self,
        action: Action,
    ) -> Result<ComponentStatus, ErrorInput> {
        let owner = self.clone();
        let (guard, used) = crate::control_plane::blocking::run("CUA admission", move || {
            if matches!(action, Action::Install | Action::Remove) {
                return owner.lock(true).map(|lock| (Some(lock), false));
            }
            if !owner.root.try_exists()? {
                return Ok((None, false));
            }
            Ok((None, owner.lock(true).is_err()))
        })
        .await?;
        match action {
            Action::Install => self.install_guarded(guard.ok_or("CUA is in use")?).await,
            Action::Remove => self.uninstall_guarded(guard.ok_or("CUA is in use")?).await,
            Action::Status | Action::Check => {
                self.report_status(action == Action::Check, used).await
            }
        }
    }
    pub(crate) fn acquire(&self) -> Result<Driver, ErrorInput> {
        let lease = self.lock(false)?;
        let path = self
            .entry()?
            .ok_or("Install CUA in Settings before native control")?;
        Ok(Driver {
            path,
            _lease: lease,
        })
    }
}

#[derive(Deserialize, Clone, Copy, PartialEq)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Action {
    Status,
    Check,
    Install,
    Remove,
}

pub(super) fn validate(asset: &super::Asset) -> Result<(), ErrorInput> {
    let pin = Pin::read(cfg!(windows))?;
    if pin.size_bytes != asset.size_bytes || asset.notices_text != LICENSE {
        return Err("CUA archive size or notices differ from the supported distribution".into());
    }
    Ok(())
}
pub(super) fn extract(archive: &Path, dir: &Path) -> Result<(), ErrorInput> {
    Pin::read(cfg!(windows))?.extract(archive, dir)
}
pub(super) fn verify(dir: &Path) -> Result<(), ErrorInput> {
    Pin::read(cfg!(windows))?.verify(dir)
}

#[cfg(test)]
mod tests;
