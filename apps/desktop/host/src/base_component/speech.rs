//! Platform-independent data. No unpacking or executable permissions.
use super::{Asset, Distribution, Kind, ManagedComponent, delivery};
use crate::application_configuration::ComponentDeliveryConfiguration;
use sdable_core::error::ErrorInput;
use serde::Deserialize;
use std::{
    path::{Path, PathBuf},
    sync::LazyLock,
};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Pin {
    pub(crate) entry: String,
    pub(crate) version: String,
    pub(crate) url: String,
    pub(crate) size_bytes: u64,
    pub(crate) sha256: String,
    notices_text: String,
}
pub(crate) fn pin() -> &'static Pin {
    static PIN: LazyLock<Pin> = LazyLock::new(|| {
        serde_json::from_str(include_str!(
            "../../../../../third-party/speech/distribution.json"
        ))
        .expect("embedded speech manifest")
    });
    &PIN
}

pub(super) fn validate(asset: &Asset) -> Result<(), ErrorInput> {
    if asset.size_bytes != pin().size_bytes || asset.notices_text != pin().notices_text {
        return Err("Speech model differs from the pinned manifest".into());
    }
    Ok(())
}

// Only a local file selected by the user can produce this exact receipt.
// Network catalogs must always be signed, even for the identical digest.
pub(super) fn local_import() -> Asset {
    let pin = pin();
    Asset {
        schema_version: 1,
        version: pin.version.clone(),
        platform: "any".into(),
        arch: "any".into(),
        upstream_url: pin.url.clone(),
        url: "local-import".into(),
        size_bytes: pin.size_bytes,
        sha256: pin.sha256.clone(),
        binary_sha256: pin.sha256.clone(),
        entry: pin.entry.clone(),
        required_files: vec![pin.entry.clone()],
        notices_text: pin.notices_text.clone(),
        signature: String::new(),
    }
}

pub(crate) fn permits_redirect(url: &reqwest::Url) -> bool {
    url.scheme() == "https"
        && url.port().is_none()
        && url.username().is_empty()
        && url.password().is_none()
        && url.fragment().is_none()
        && url.host_str().is_some_and(|host| {
            matches!(
                host,
                "huggingface.co" | "cas-bridge.xethub.hf.co" | "cdn-lfs.huggingface.co"
            ) || host.ends_with(".cdn.hf.co")
        })
}

pub(crate) fn verify(file: &Path) -> Result<(), ErrorInput> {
    let pin = pin();
    if native_filesystem::open_regular(file)?.metadata()?.len() != pin.size_bytes {
        return Err("Incorrect speech model size".into());
    }
    delivery::verify_download(file, pin.size_bytes, &pin.sha256)
}

impl ManagedComponent {
    pub(crate) fn speech(
        root: &Path,
        configuration: ComponentDeliveryConfiguration,
    ) -> Result<Self, ErrorInput> {
        let pin = pin();
        Self::configured(
            Kind::Speech,
            root.join("components/speech"),
            configuration,
            Distribution {
                version: pin.version.clone(),
                platform: "any".into(),
                url: pin.url.clone(),
                archive_sha256: pin.sha256.clone(),
                binary_sha256: pin.sha256.clone(),
            },
        )
    }

    pub(crate) fn speech_for_state(state: &crate::RegistryState) -> Result<Self, ErrorInput> {
        let config = &state.application_configuration;
        let mut owner = Self::speech(
            &state.management_root,
            config.delivery.speech(config.environment),
        )?;
        owner.delivery_tasks = Some(delivery::DeliveryTasks::for_app(&state.app_handle)?);
        Ok(owner)
    }

    pub(crate) async fn prepare_speech<F: FnMut(u64) + Send>(
        &self,
        import: Option<PathBuf>,
        progress: F,
    ) -> Result<
        impl FnOnce() -> Result<super::ComponentStatus, ErrorInput> + Send + 'static + use<F>,
        ErrorInput,
    > {
        if self.kind != Kind::Speech {
            return Err("Expected a speech component".into());
        }
        self.prepare_installation((), import, progress).await
    }

    pub(crate) async fn remove_speech(&self) -> Result<(), ErrorInput> {
        if self.kind != Kind::Speech {
            return Err("Expected a speech component".into());
        }
        let status = self.uninstall_guarded(()).await?;
        if let Some(error) = status.error {
            return Err(std::io::Error::other(error).into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
