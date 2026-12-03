use super::*;
use crate::managed_component_delivery::{
    download_to, fetch_bytes, resolve_artifact_url, unpack_archive,
};
use sdable_core::error::ErrorInput;
use serde::{Deserialize, Serialize};
use std::fs;

const CATALOG_SCHEMA_VERSION: u32 = 1;

mod publication;
mod validation;
use validation::validate_staged_bundle;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PreviewBundleCatalog {
    schema_version: u32,
    bundles: Vec<RemoteBundle>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct RemoteBundle {
    pub(super) id: String,
    pub(super) version: String,
    pub(super) protocol_version: u32,
    pub(super) platform: String,
    pub(super) arch: String,
    pub(super) url: String,
    pub(super) size_bytes: u64,
    pub(super) sha256: String,
    pub(super) signature: String,
    pub(super) entry: String,
}

impl PreviewBundleRegistry {
    pub async fn uninstall(
        &self,
        id: PreviewBundleId,
        node: &sdable_core::node_runtime::NodeRuntimeStatus,
        ensure_unused: impl FnOnce(PreviewBundleId) -> Result<(), ErrorInput> + Send,
    ) -> Result<PreviewBundleStatus, ErrorInput> {
        let guard = std::sync::Arc::new(self.service_guard(true)?);
        ensure_unused(id)?;
        let owner = self.clone();
        let node = node.clone();
        crate::managed_component_delivery::require_tasks(&self.delivery_tasks)?
            .observe(
                "Preview Bundle removal",
                sdable_core::error::ErrorScope::named("storageMaintenance"),
                async move {
                    let _guard = guard.clone();
                    let worker = owner.clone();
                    crate::control_plane::blocking::run("Preview Bundle uninstall", move || {
                        let _guard = guard;
                        worker.begin_uninstall_operation(id)?;
                        worker.settle_retirement_blocking(id)
                    })
                    .await?;
                    owner.status(id, &node).await
                },
            )
            .await
    }

    pub async fn retry_cleanup(
        &self,
        id: PreviewBundleId,
        node: &sdable_core::node_runtime::NodeRuntimeStatus,
    ) -> Result<PreviewBundleStatus, ErrorInput> {
        let guard = std::sync::Arc::new(self.service_guard(true)?);
        let owner = self.clone();
        let node = node.clone();
        crate::managed_component_delivery::require_tasks(&self.delivery_tasks)?
            .observe(
                "Preview Bundle removal",
                sdable_core::error::ErrorScope::named("storageMaintenance"),
                async move {
                    let _guard = guard.clone();
                    let worker = owner.clone();
                    crate::control_plane::blocking::run("Preview Bundle cleanup", move || {
                        let _guard = guard;
                        worker.retry_cleanup_blocking(id)
                    })
                    .await?;
                    owner.status(id, &node).await
                },
            )
            .await
    }

    async fn read_catalog(&self) -> Result<(String, PreviewBundleCatalog), ErrorInput> {
        let url = self
            .catalog_url
            .as_deref()
            .ok_or_else(|| "Preview Bundle catalog URL is not configured")?;
        crate::managed_component_delivery::validate_source(
            url,
            self.delivery_configuration.environment,
        )?;
        let catalog: PreviewBundleCatalog = serde_json::from_slice(
            &fetch_bytes(
                url,
                1_048_576,
                &self.delivery_configuration.network,
                self.delivery_configuration.environment,
            )
            .await?,
        )
        .map_err(|error| {
            let detail = format!("Preview Bundle catalog is invalid: {error}");
            ErrorInput::from(error).context(detail)
        })?;
        if catalog.schema_version != CATALOG_SCHEMA_VERSION {
            return Err("Preview Bundle catalog schema version is incompatible".into());
        }
        Ok((url.to_string(), catalog))
    }

    pub(super) async fn refresh_catalog(
        &self,
    ) -> BTreeMap<String, Result<RemoteBundle, ErrorInput>> {
        let catalog = self.read_catalog().await;
        let candidates: BTreeMap<String, Result<RemoteBundle, ErrorInput>> =
            [PreviewBundleId::Web, PreviewBundleId::Tauri]
                .into_iter()
                .map(|id| {
                    let candidate = match &catalog {
                        Ok((url, catalog)) => select_candidate(
                            id,
                            catalog,
                            url,
                            &self.public_key,
                            self.delivery_configuration.environment,
                        ),
                        Err(error) => Err(error.clone()),
                    };
                    (id.as_str().to_string(), candidate)
                })
                .collect();
        if let Ok(mut current) = self.candidates.lock() {
            *current = candidates.clone();
        }
        if let Ok(mut observations) = self.observations.lock() {
            observations.clear();
        }
        candidates
    }

    fn retry_cleanup_blocking(&self, id: PreviewBundleId) -> Result<(), ErrorInput> {
        let Some(record) = self.install_record(id)? else {
            return Ok(());
        };
        match record.operation.map(|operation| operation.phase) {
            Some(installation::OperationPhase::Retiring) => self.settle_retirement_blocking(id),
            Some(installation::OperationPhase::Preparing) => {
                Err("Preview Bundle publication needs recovery before cleanup".into())
            }
            None => Ok(()),
        }
    }

    fn settle_retirement_blocking(&self, id: PreviewBundleId) -> Result<(), ErrorInput> {
        if let Err(primary) = self.recover_installation(id) {
            if let Err(handling) = self.note_retirement_failure(id, &primary) {
                return Err(installation::cleanup_with_handling(primary, handling));
            }
        }
        self.install_record(id)?
            .ok_or("Preview Bundle installation record disappeared during cleanup")?;
        self.invalidate_observations();
        Ok(())
    }
}

fn select_candidate(
    id: PreviewBundleId,
    catalog: &PreviewBundleCatalog,
    catalog_url: &str,
    public_key: &str,
    environment: crate::application_configuration::Environment,
) -> Result<RemoteBundle, ErrorInput> {
    let platform = if std::env::consts::OS == "macos" {
        "darwin"
    } else {
        std::env::consts::OS
    };
    let mut matching = catalog.bundles.iter().filter(|bundle| {
        bundle.id == id.as_str()
            && bundle.platform == platform
            && bundle.arch == std::env::consts::ARCH
    });
    let bundle = matching
        .next()
        .ok_or_else(|| {
            format!(
                "{} Preview Bundle is unavailable for this machine",
                id.as_str()
            )
        })
        .map_err(sdable_core::error::ErrorInput::message)?;
    if matching.next().is_some() {
        return Err(sdable_core::error::ErrorInput::message(format!(
            "{} Preview Bundle has duplicate catalog candidates",
            id.as_str()
        )));
    }
    validate_remote_bundle(id, bundle, public_key)?;
    resolve_artifact_url(catalog_url, &bundle.url, environment)?;
    Ok(bundle.clone())
}

pub(super) fn validate_remote_bundle(
    id: PreviewBundleId,
    bundle: &RemoteBundle,
    public_key: &str,
) -> Result<(), ErrorInput> {
    compare_bundle_versions(&bundle.version, &bundle.version)?;
    if bundle.protocol_version != id.protocol_version() {
        return Err("Preview Bundle protocol version is incompatible".into());
    }
    let expected_entry = match id {
        PreviewBundleId::Web => "service-bundle/entry.mjs",
        PreviewBundleId::Tauri => "preview-tauri/provider.mjs",
    };
    if bundle.entry != expected_entry || bundle.size_bytes == 0 || bundle.sha256.len() != 64 {
        return Err("Preview Bundle catalog entry is invalid".into());
    }
    crate::managed_component_delivery::verify_signature(
        public_key,
        &bundle.signature,
        signing_payload(bundle).as_bytes(),
    )
}

pub(super) fn signing_payload(bundle: &RemoteBundle) -> String {
    [
        "sdable-preview-bundle-v1".to_string(),
        bundle.id.clone(),
        bundle.version.clone(),
        bundle.protocol_version.to_string(),
        bundle.platform.clone(),
        bundle.arch.clone(),
        bundle.size_bytes.to_string(),
        bundle.sha256.clone(),
        bundle.entry.clone(),
    ]
    .join("\n")
}

#[cfg(test)]
#[path = "../../../../../quality/cases/rust/desktop/preview_bundle/delivery/tests.rs"]
mod tests;
