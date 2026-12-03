use super::{PreviewBundleId, PreviewBundleRegistry};
use sdable_core::error::ErrorInput;
use sdable_core::runtime::PreviewCapabilities;
use std::{fs, path::Path};

impl PreviewBundleRegistry {
    pub fn service_capabilities(
        &self,
        reference: &sdable_core::runtime::ServiceBundleReference,
    ) -> Result<PreviewCapabilities, ErrorInput> {
        read(&self.service_root(reference)?)
    }
    pub fn capabilities(&self, id: PreviewBundleId) -> Result<PreviewCapabilities, ErrorInput> {
        let entry = self.entry(id)?;
        read(
            if id == PreviewBundleId::Tauri {
                entry.parent().and_then(|p| p.parent())
            } else {
                entry.parent()
            }
            .ok_or("Preview Bundle entry has no parent")?,
        )
    }
}

fn read(root: &Path) -> Result<PreviewCapabilities, ErrorInput> {
    match fs::read(root.join("preview-capabilities.json")) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(|error| {
            let detail = format!("Invalid Preview Bundle capabilities: {error}");
            ErrorInput::from(error).context(detail)
        }),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            Ok(PreviewCapabilities::default())
        }
        Err(error) => {
            Err(ErrorInput::from(error).context("Cannot read Preview Bundle capabilities"))
        }
    }
}

#[cfg(test)]
mod tests;
