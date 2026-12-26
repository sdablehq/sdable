//! One content-addressed driver per application, independent of Preview bundles.
use crate::application_configuration::{DownloadConfiguration, Environment};
use crate::managed_component_delivery as delivery;
use sdable_core::error::ErrorInput;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::{self, Read},
    path::{Path, PathBuf},
};

const MAC: &str = include_str!("../../../../third-party/cua/distribution.json");
const WINDOWS: &str = include_str!("../../../../third-party/cua/distribution.windows-x64.json");
const LICENSE: &str = include_str!("../../../../third-party/cua/LICENSE.md");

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

#[derive(Clone)]
pub(crate) struct ManagedCua(PathBuf);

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

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Status {
    version: String,
    installed: bool,
    valid: bool,
    control_supported: bool,
}

impl ManagedCua {
    pub(crate) fn new(management_root: &Path) -> Self {
        Self(management_root.join("components/cua"))
    }

    fn lock(&self, exclusive: bool) -> Result<File, ErrorInput> {
        fs::create_dir_all(&self.0)?;
        native_filesystem::directory_identity(&self.0)?;
        let lock = native_filesystem::open_lock(&self.0.join("use.lock"), false)?;
        if exclusive {
            lock.try_lock()
        } else {
            lock.try_lock_shared()
        }
        .map_err(|_| "CUA is in use or being updated")?;
        Ok(lock)
    }
    pub(crate) fn acquire(&self) -> Result<Driver, ErrorInput> {
        let lease = self.lock(false)?;
        let pin = Pin::read(cfg!(windows))?;
        let dir = self.0.join(&pin.archive_sha256);
        pin.verify(&dir)
            .map_err(|e| e.context("Install or repair CUA in Settings before native control"))?;
        Ok(Driver {
            path: dir.join(pin.entry()),
            _lease: lease,
        })
    }
    pub(crate) fn status(&self) -> Result<Status, ErrorInput> {
        let pin = Pin::read(cfg!(windows))?;
        let dir = self.0.join(&pin.archive_sha256);
        let installed = dir.try_exists()?;
        Ok(Status {
            valid: installed && pin.verify(&dir).is_ok(),
            installed,
            version: pin.version,
            control_supported: cfg!(all(target_os = "macos", target_arch = "aarch64")),
        })
    }
    pub(crate) fn remove(&self) -> Result<(), ErrorInput> {
        let _lease = self.lock(true)?;
        let path = self.0.join(Pin::read(cfg!(windows))?.archive_sha256);
        if path.try_exists()? {
            native_filesystem::directory_identity(&path)?;
            fs::remove_dir_all(path)?;
            delivery::sync_directory(&self.0)?;
        }
        Ok(())
    }
    pub(crate) async fn install(
        &self,
        environment: Environment,
        local: Option<String>,
        network: DownloadConfiguration,
    ) -> Result<(), ErrorInput> {
        let pin = Pin::read(cfg!(windows))?;
        let owner = self.clone();
        let Some((lease, temp, pin)) =
            crate::control_plane::blocking::run("Prepare CUA download", move || {
                let lease = owner.lock(true)?;
                let dir = owner.0.join(&pin.archive_sha256);
                if dir.try_exists()? {
                    pin.verify(&dir).map_err(|e| {
                        e.context("Remove damaged CUA in Settings before downloading it again")
                    })?;
                    return Ok(None);
                }
                Ok(Some((lease, tempfile::tempdir_in(owner.0)?, pin)))
            })
            .await?
        else {
            return Ok(());
        };
        let url = match environment {
            Environment::Production => pin.url.clone(),
            Environment::Test => local.ok_or("Prepare local CUA material before installing")?,
        };
        let archive = temp.path().join("archive");
        delivery::download_to(
            &url,
            &archive,
            pin.size_bytes,
            &pin.archive_sha256,
            &network,
            environment,
        )
        .await?;
        let root = self.0.clone();
        crate::control_plane::blocking::run("Verify and install CUA", move || {
            let (_lease, _temp) = (lease, temp);
            let staging = tempfile::tempdir_in(&root)?;
            pin.extract(&archive, staging.path())?;
            let dir = root.join(&pin.archive_sha256);
            delivery::publish_staged(staging.path(), &dir)
        })
        .await
    }
}

#[cfg(test)]
mod tests;
