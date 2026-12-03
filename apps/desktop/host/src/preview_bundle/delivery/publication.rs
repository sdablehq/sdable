use super::*;
use crate::managed_component_delivery::{publish_staged, sync_directory};
use sdable_core::error::ErrorInput;
use std::io::Write;

struct PreparedPublication {
    bundle: RemoteBundle,
    operation: installation::MaterialOperation,
    archive_url: String,
    archive: PathBuf,
    staging: PathBuf,
}

impl PreviewBundleRegistry {
    pub async fn install(
        &self,
        id: PreviewBundleId,
        node: &sdable_core::node_runtime::NodeRuntimeStatus,
    ) -> Result<PreviewBundleStatus, ErrorInput> {
        let guard = self.service_guard(true)?;
        self.install_available(id, node.clone(), false, guard).await
    }

    pub async fn upgrade(
        &self,
        id: PreviewBundleId,
        node: &sdable_core::node_runtime::NodeRuntimeStatus,
        mut ensure_unused: impl FnMut(PreviewBundleId) -> Result<(), ErrorInput> + Send,
    ) -> Result<PreviewBundleStatus, ErrorInput> {
        ensure_unused(id)?;
        let guard = self.service_guard(true)?;
        ensure_unused(id)?;
        self.install_available(id, node.clone(), true, guard).await
    }

    async fn install_available(
        &self,
        id: PreviewBundleId,
        node: sdable_core::node_runtime::NodeRuntimeStatus,
        upgrading: bool,
        guard: ServiceUseGuard,
    ) -> Result<PreviewBundleStatus, ErrorInput> {
        let owner = self.clone();
        crate::managed_component_delivery::require_tasks(&self.delivery_tasks)?
            .observe(
                "Preview Bundle publication",
                sdable_core::error::ErrorScope::named("storageMaintenance"),
                async move {
                    let guard = std::sync::Arc::new(guard);
                    let worker = owner.clone();
                    let batch_guard = guard.clone();
                    let observed = crate::control_plane::blocking::run(
                        "Preview Bundle admission",
                        move || {
                            let _guard = batch_guard;
                            worker.observe_publication(id, upgrading)
                        },
                    )
                    .await?;
                    let candidates = owner.refresh_catalog().await;
                    let worker = owner.clone();
                    let batch_guard = guard.clone();
                    let prepared = crate::control_plane::blocking::run(
                        "Preview Bundle preparation",
                        move || {
                            let _guard = batch_guard;
                            worker.prepare_publication(id, observed, upgrading, candidates)
                        },
                    )
                    .await?;
                    let download = download_to(
                        &prepared.archive_url,
                        &prepared.archive,
                        prepared.bundle.size_bytes,
                        &prepared.bundle.sha256,
                        &owner.delivery_configuration.network,
                        owner.delivery_configuration.environment,
                    )
                    .await;
                    let worker = owner.clone();
                    let batch_guard = guard.clone();
                    crate::control_plane::blocking::run("Preview Bundle publication", move || {
                        let _guard = batch_guard;
                        worker.publish_prepared(id, prepared, download)
                    })
                    .await?;
                    let result = owner.status(id, &node).await;
                    drop(guard);
                    result
                },
            )
            .await
    }

    fn observe_publication(
        &self,
        id: PreviewBundleId,
        upgrading: bool,
    ) -> Result<Option<RemoteBundle>, ErrorInput> {
        self.recover_installation(id)?;
        let before = self.version_state(id);
        if !upgrading && before.installed_material {
            return Err(ErrorInput::message(format!(
                "{} Preview Bundle is already installed; upgrade or uninstall it instead",
                id.as_str(),
            )));
        }
        if upgrading {
            Ok(Some(before.available().cloned().ok_or_else(|| {
                ErrorInput::message(format!(
                    "{} Preview Bundle has no checked upgrade candidate",
                    id.as_str(),
                ))
            })?))
        } else {
            Ok(None)
        }
    }

    fn prepare_publication(
        &self,
        id: PreviewBundleId,
        observed: Option<RemoteBundle>,
        upgrading: bool,
        candidates: BTreeMap<String, Result<RemoteBundle, ErrorInput>>,
    ) -> Result<PreparedPublication, ErrorInput> {
        let state = self.version_state(id);
        let bundle = candidates
            .get(id.as_str())
            .cloned()
            .ok_or("Preview Bundle catalog has not been checked")??;
        if upgrading {
            if observed.as_ref() != Some(&bundle) {
                return Err("Preview Bundle catalog changed; check for updates again".into());
            }
            let installed = state.installed_version.ok_or_else(|| {
                ErrorInput::message(format!("{} Preview Bundle is not installed", id.as_str()))
            })?;
            if compare_bundle_versions(&installed, &bundle.version)? != std::cmp::Ordering::Less {
                return Err(ErrorInput::message(format!(
                    "{} Preview Bundle has no supported upgrade available",
                    id.as_str()
                )));
            }
        }
        let catalog_url = self
            .catalog_url
            .as_deref()
            .expect("validated candidate has catalog source");
        let archive_url = resolve_artifact_url(
            catalog_url,
            &bundle.url,
            self.delivery_configuration.environment,
        )?;
        let parent = self.bundle_root(id);
        fs::create_dir_all(&parent).map_err(|error| {
            let detail = format!("could not create Preview Bundle package directory: {error}");
            ErrorInput::from(error).context(detail)
        })?;
        sync_directory(self.root.parent().ok_or("Bundle root has no parent")?)?;
        sync_directory(&self.root)?;
        let expected = InstalledManifest {
            service_protocol: service::ServiceBundleProtocol::CURRENT,
            protocol_version: bundle.protocol_version,
            id: bundle.id.clone(),
            version: bundle.version.clone(),
            entry: bundle.entry.clone(),
            sha256: bundle.sha256.clone(),
        };
        let operation =
            self.begin_material_operation(id, installation::Material::from(&expected))?;
        let archive = self.root.join(format!(
            ".{}-download-{}.tar.gz",
            id.as_str(),
            operation.request_id
        ));
        let staging = parent.join(format!(".staging-{}", operation.request_id));
        let reservation = (|| -> Result<(), ErrorInput> {
            fs::create_dir(&staging).map_err(|error| {
                ErrorInput::from(error).context("Could not create Bundle staging")
            })?;
            fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&archive)
                .map_err(|error| {
                    ErrorInput::from(error).context("Could not reserve Bundle download")
                })?;
            Ok(())
        })();
        if let Err(primary) = reservation {
            return Err(self.recover_publication_failure(id, primary));
        }
        Ok(PreparedPublication {
            bundle,
            operation,
            archive_url,
            archive,
            staging,
        })
    }

    fn publish_prepared(
        &self,
        id: PreviewBundleId,
        prepared: PreparedPublication,
        download: Result<(), ErrorInput>,
    ) -> Result<(), ErrorInput> {
        let PreparedPublication {
            bundle,
            operation,
            archive,
            staging,
            ..
        } = prepared;
        let execution = (|| -> Result<(), ErrorInput> {
            download?;
            unpack_archive(&archive, &staging)?;
            validate_staged_bundle(id, &bundle, &staging)?;
            let manifest = InstalledManifest {
                service_protocol: service::ServiceBundleProtocol::CURRENT,
                protocol_version: bundle.protocol_version,
                id: bundle.id.clone(),
                version: bundle.version.clone(),
                entry: bundle.entry.clone(),
                sha256: bundle.sha256.clone(),
            };
            let mut file = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(staging.join("manifest.json"))
                .map_err(|error| {
                    let detail = format!("could not create Preview Bundle manifest: {error}");
                    ErrorInput::from(error).context(detail)
                })?;
            file.write_all(&serde_json::to_vec_pretty(&manifest).map_err(ErrorInput::from)?)
                .and_then(|_| file.sync_all())
                .map_err(|error| {
                    let detail = format!("could not sync Preview Bundle manifest: {error}");
                    ErrorInput::from(error).context(detail)
                })?;
            drop(file);
            publish_staged(&staging, &self.bundle_dir(id, &bundle.version))?;
            self.commit_material_operation(id, &operation)?;
            Ok(())
        })();
        if let Err(primary) = execution {
            return Err(self.recover_publication_failure(id, primary));
        }
        self.settle_retirement_blocking(id)
    }

    fn recover_publication_failure(&self, id: PreviewBundleId, primary: ErrorInput) -> ErrorInput {
        match self.recover_installation(id) {
            Ok(()) => primary,
            Err(handling) => installation::publication_with_handling(primary, handling),
        }
    }
}

#[cfg(test)]
mod tests;
