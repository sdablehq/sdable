use super::*;
use sdable_core::managed_storage::WriterLease;

impl ManagedTilt {
    pub(crate) async fn install(
        &self,
        guard: crate::preview_bundle::ServiceUseGuard,
    ) -> Result<TiltStatus, ErrorInput> {
        let owner = self.clone();
        delivery::require_tasks(&self.delivery_tasks)?
            .observe(
                "Tilt install",
                sdable_core::error::ErrorScope::named("managedTilt"),
                async move { owner.install_inner(guard).await },
            )
            .await
    }
    pub(crate) async fn uninstall(
        &self,
        guard: crate::preview_bundle::ServiceUseGuard,
    ) -> Result<TiltStatus, ErrorInput> {
        let owner = self.clone();
        delivery::require_tasks(&self.delivery_tasks)?
            .observe(
                "Tilt uninstall",
                sdable_core::error::ErrorScope::named("managedTilt"),
                async move {
                    crate::control_plane::blocking::run("Tilt uninstall", move || {
                        let _guard = guard;
                        owner.uninstall_blocking()
                    })
                    .await
                },
            )
            .await
    }

    async fn install_inner(
        &self,
        guard: crate::preview_bundle::ServiceUseGuard,
    ) -> Result<TiltStatus, ErrorInput> {
        let owner = self.clone();
        let lease = crate::control_plane::blocking::run("Tilt installation admission", move || {
            fs::create_dir_all(&owner.root).map_err(ErrorInput::from)?;
            let lease = WriterLease::try_acquire(&owner.root.join("installation"))
                .map_err(ErrorInput::from)?;
            Ok(std::sync::Arc::new((guard, lease)))
        })
        .await?;
        let asset = self.read_candidate().await?;
        let owner = self.clone();
        let batch_lease = lease.clone();
        let prepared =
            crate::control_plane::blocking::run("Tilt installation preparation", move || {
                let _lease = batch_lease;
                if owner.installed_identity()?.is_some() {
                    return Ok(None);
                }
                let staging = tempfile::Builder::new()
                    .prefix(".staging-")
                    .tempdir_in(&owner.root)
                    .map_err(ErrorInput::from)?;
                let archive =
                    tempfile::NamedTempFile::new_in(&owner.root).map_err(ErrorInput::from)?;
                Ok(Some((staging, archive)))
            })
            .await?;
        let owner = self.clone();
        let Some((staging, archive)) = prepared else {
            return crate::control_plane::blocking::run("Tilt installed observation", move || {
                let _lease = lease;
                Ok(owner.status_blocking(false))
            })
            .await;
        };
        let url = delivery::resolve_artifact_url(
            self.catalog_url.as_deref().ok_or("Tilt source missing")?,
            &asset.url,
            self.delivery_configuration.environment,
        )?;
        let download = delivery::download_to(
            &url,
            archive.path(),
            asset.size_bytes,
            &asset.sha256,
            &self.delivery_configuration.network,
            self.delivery_configuration.environment,
        )
        .await;
        crate::control_plane::blocking::run("Tilt material publication", move || {
            let _lease = lease;
            let staging = staging;
            let archive = archive;
            let material = staging.path();
            download?;
            if asset.entry == "tilt.exe" {
                super::windows_archive::extract(archive.path(), material)?;
            } else {
                delivery::unpack_archive(archive.path(), material)?;
            }
            crate::file_publication::publish_artifact(
                &material.join("THIRD-PARTY-NOTICES.txt"),
                asset.notices_text.as_bytes(),
            )?;
            validate_files(material, &asset)?;
            crate::file_publication::publish_artifact(
                &material.join("asset-v1.json"),
                &serde_json::to_vec(&asset).map_err(ErrorInput::from)?,
            )?;
            delivery::publish_staged(material, &owner.directory())?;
            owner
                .installed_identity()?
                .ok_or("Tilt publication did not become readable")?;
            Ok(owner.status_blocking(false))
        })
        .await
    }

    pub(super) fn retired_directories(&self) -> Result<Vec<PathBuf>, ErrorInput> {
        let entries = match fs::read_dir(&self.root) {
            Ok(entries) => entries,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(vec![]),
            Err(error) => return Err(error.into()),
        };
        let mut paths = vec![];
        for entry in entries {
            let entry = entry.map_err(ErrorInput::from)?;
            if entry
                .file_name()
                .to_str()
                .and_then(|name| name.strip_prefix(".retired-"))
                .is_some_and(is_digest)
            {
                let kind = entry.file_type().map_err(ErrorInput::from)?;
                if !kind.is_dir() || kind.is_symlink() {
                    return Err("Tilt retired material must be a regular directory".into());
                }
                paths.push(entry.path());
            }
        }
        Ok(paths)
    }

    fn cleanup_retired(&self) -> Result<(), ErrorInput> {
        for path in self.retired_directories()? {
            fs::remove_dir_all(path).map_err(ErrorInput::from)?;
        }
        delivery::sync_directory(&self.root)
    }

    fn uninstall_blocking(&self) -> Result<TiltStatus, ErrorInput> {
        self.uninstall_inner().map_err(failure)
    }

    fn uninstall_inner(&self) -> Result<TiltStatus, ErrorInput> {
        fs::create_dir_all(&self.root).map_err(ErrorInput::from)?;
        let _lease =
            WriterLease::try_acquire(&self.root.join("installation")).map_err(ErrorInput::from)?;
        let assets = self.installed_assets()?;
        let retirement = (|| -> Result<(), ErrorInput> {
            self.cleanup_retired()?;
            for asset in assets {
                fs::rename(
                    self.root.join(&asset.sha256),
                    self.root.join(format!(".retired-{}", asset.sha256)),
                )
                .map_err(ErrorInput::from)?;
                delivery::sync_directory(&self.root)?;
            }
            self.cleanup_retired()
        })();
        let mut status = self.status_blocking(false);
        if let Err(error) = retirement {
            let failure =
                sdable_core::error::ErrorScope::named("managedTiltCleanup").capture(error);
            status.error = Some(failure.to_string());
            status.diagnostic = Some(crate::response::diagnostic("managedTiltCleanup", failure));
        }
        Ok(status)
    }
}
