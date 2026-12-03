use super::*;
use sdable_core::error::ErrorInput;
use sdable_core::runtime::ServiceBundleReference;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct ServiceBundleProtocol {
    protocol_version: u32,
    resource_protocol_version: u32,
}

impl ServiceBundleProtocol {
    pub(super) const CURRENT: Self = Self {
        protocol_version: crate::service_bundle::PROTOCOL_VERSION,
        resource_protocol_version: crate::resource_owner::PROTOCOL_VERSION,
    };

    pub(super) fn validate(self) -> Result<(), ErrorInput> {
        if self != Self::CURRENT {
            return Err(super::materials::MaterialsFailure::message(
                "Service Bundle protocol is incompatible with Host resource ownership",
            )
            .into());
        }
        Ok(())
    }
}

pub(super) fn validate_service_protocol(directory: &Path) -> Result<(), ErrorInput> {
    let result = (|| -> Result<ServiceBundleProtocol, ErrorInput> {
        let path = directory.join("service-bundle/protocol.json");
        let contents = fs::read(path).map_err(|error| {
            ErrorInput::from(error).context("Service Bundle protocol declaration is unavailable")
        })?;
        let protocol: ServiceBundleProtocol =
            serde_json::from_slice(&contents).map_err(|error| {
                ErrorInput::from(error).context("Service Bundle protocol declaration is invalid")
            })?;
        Ok(protocol)
    })();
    result
        .map_err(super::materials::MaterialsFailure::from)?
        .validate()
}
pub(crate) struct ServiceUseGuard(std::fs::File);

impl Drop for ServiceUseGuard {
    fn drop(&mut self) {
        let _ = self.0.unlock();
    }
}

#[derive(Debug)]
pub(crate) struct ServiceUseBusy;

impl std::fmt::Display for ServiceUseBusy {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("Bundle operation is in progress; retry after it completes")
    }
}

impl std::error::Error for ServiceUseBusy {}

impl PreviewBundleRegistry {
    pub(crate) fn service_guard(&self, exclusive: bool) -> Result<ServiceUseGuard, ErrorInput> {
        use std::os::fd::AsRawFd;
        std::fs::create_dir_all(&self.root).map_err(ErrorInput::from)?;
        let file = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(self.root.join(".service-use.lock"))
            .map_err(ErrorInput::from)?;
        if unsafe {
            libc::flock(
                file.as_raw_fd(),
                (if exclusive {
                    libc::LOCK_EX
                } else {
                    libc::LOCK_SH
                }) | libc::LOCK_NB,
            )
        } != 0
        {
            let error = std::io::Error::last_os_error();
            if error.kind() == std::io::ErrorKind::WouldBlock {
                return Err(ErrorInput::source(ServiceUseBusy));
            }
            return Err(ErrorInput::from(error).context("Could not acquire Bundle use lock"));
        }
        Ok(ServiceUseGuard(file))
    }
    pub fn configuration_material_available(
        &self,
        id: PreviewBundleId,
        version: Option<&str>,
    ) -> Result<bool, ErrorInput> {
        let Some(active) = self.active_material(id)? else {
            return Ok(false);
        };
        if let Some(version) = version {
            if version.is_empty()
                || !version
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
            {
                return Err("Invalid Bundle version".into());
            }
            if version != active.version {
                return Ok(false);
            }
        }
        Ok(true)
    }

    pub fn service_reference(
        &self,
        id: PreviewBundleId,
    ) -> Result<ServiceBundleReference, ErrorInput> {
        let manifest = self.read_manifest(id)?;
        let reference = ServiceBundleReference {
            id: manifest.id,
            version: manifest.version,
            digest: manifest.sha256,
        };
        self.service_entry(&reference)?;
        Ok(reference)
    }
    pub fn service_root(&self, reference: &ServiceBundleReference) -> Result<PathBuf, ErrorInput> {
        self.service_entry(reference)?
            .parent()
            .and_then(|p| p.parent())
            .map(PathBuf::from)
            .ok_or_else(|| "Bundle root is missing".into())
    }
    pub fn service_entry(&self, reference: &ServiceBundleReference) -> Result<PathBuf, ErrorInput> {
        let id = PreviewBundleId::parse(&reference.id)?;
        self.ensure_active_reference(reference)?;
        if reference.version.is_empty()
            || !reference
                .version
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
        {
            return Err("Invalid Bundle version".into());
        }
        let directory = self.bundle_root(id).join(&reference.version);
        let manifest = self.read_manifest(id)?;
        if manifest.id != reference.id
            || manifest.version != reference.version
            || manifest.sha256 != reference.digest
        {
            return Err("Frozen Bundle identity does not match installed material".into());
        }
        if manifest.protocol_version != id.protocol_version() {
            return Err("Bundle protocol mismatch".into());
        }
        let entry = directory.join("service-bundle/entry.mjs");
        Ok(entry)
    }
}

#[cfg(test)]
mod configuration_tests;

#[cfg(test)]
mod tests;
