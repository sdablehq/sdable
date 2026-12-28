use super::*;
use sdable_core::managed_storage::WriterLease;

pub(super) struct ComponentStage {
    directory: tempfile::TempDir,
    identity: native_filesystem::Identity,
}

impl ComponentStage {
    pub(super) fn new(parent: &Path) -> Result<Self, ErrorInput> {
        let directory = tempfile::Builder::new()
            .prefix(".staging-")
            .tempdir_in(parent)?;
        let identity = native_filesystem::directory_identity(directory.path())?;
        Ok(Self {
            directory,
            identity,
        })
    }

    pub(super) fn path(&self) -> &Path {
        self.directory.path()
    }

    pub(super) fn publish(&self, destination: &Path) -> Result<(), ErrorInput> {
        let source = self.path();
        delivery::publish_using(
            source,
            destination,
            || Ok(()),
            || native_filesystem::publish_directory(source, destination, self.identity),
            || Ok(()),
        )
    }
}

impl Drop for ComponentStage {
    fn drop(&mut self) {
        // TempDir removes by name, including a replacement left by another owner.
        if native_filesystem::directory_identity(self.path()).ok() != Some(self.identity) {
            self.directory.disable_cleanup(true);
        }
    }
}

impl ManagedComponent {
    pub(crate) async fn install(
        &self,
        guard: crate::preview_bundle::ServiceUseGuard,
    ) -> Result<ComponentStatus, ErrorInput> {
        if self.kind != Kind::Tilt {
            return Err("Wrong component lease".into());
        }
        self.install_guarded(guard).await
    }
    pub(super) async fn install_guarded(
        &self,
        guard: impl Send + Sync + 'static,
    ) -> Result<ComponentStatus, ErrorInput> {
        self.install_material(guard, None).await
    }
    pub(super) async fn install_material(
        &self,
        guard: impl Send + Sync + 'static,
        source: Option<PathBuf>,
    ) -> Result<ComponentStatus, ErrorInput> {
        let owner = self.clone();
        delivery::require_tasks(&self.delivery_tasks)?
            .observe(
                "Component install",
                sdable_core::error::ErrorScope::named(self.kind.scope()),
                async move {
                    let commit = owner.prepare_installation(guard, source, |_| {}).await?;
                    crate::control_plane::blocking::run("Component material publication", commit)
                        .await
                },
            )
            .await
    }
    pub(crate) async fn uninstall(
        &self,
        guard: crate::preview_bundle::ServiceUseGuard,
    ) -> Result<ComponentStatus, ErrorInput> {
        if self.kind != Kind::Tilt {
            return Err("Wrong component lease".into());
        }
        self.uninstall_guarded(guard).await
    }
    pub(super) async fn uninstall_guarded(
        &self,
        guard: impl Send + Sync + 'static,
    ) -> Result<ComponentStatus, ErrorInput> {
        let owner = self.clone();
        delivery::require_tasks(&self.delivery_tasks)?
            .observe(
                "Component uninstall",
                sdable_core::error::ErrorScope::named(self.kind.scope()),
                async move {
                    crate::control_plane::blocking::run("Component uninstall", move || {
                        let _guard = guard;
                        owner.uninstall_blocking()
                    })
                    .await
                },
            )
            .await
    }

    pub(super) async fn prepare_installation<G: Send + Sync + 'static, F: FnMut(u64) + Send>(
        &self,
        guard: G,
        import: Option<PathBuf>,
        mut progress: F,
    ) -> Result<
        impl FnOnce() -> Result<ComponentStatus, ErrorInput> + Send + 'static + use<G, F>,
        ErrorInput,
    > {
        let owner = self.clone();
        let lease =
            crate::control_plane::blocking::run("Component installation admission", move || {
                fs::create_dir_all(&owner.root).map_err(ErrorInput::from)?;
                let lease = WriterLease::try_acquire(&owner.root.join("installation"))
                    .map_err(ErrorInput::from)?;
                Ok(std::sync::Arc::new((guard, lease)))
            })
            .await?;
        let imported_kernel = self.kind == Kind::Kata && import.is_some();
        let asset = if import.is_some() && !imported_kernel {
            if self.kind != Kind::Speech {
                return Err("This component cannot import local data".into());
            }
            speech::local_import()
        } else {
            self.read_candidate().await?
        };
        let owner = self.clone();
        let batch_lease = lease.clone();
        let candidate = asset.clone();
        let prepared =
            crate::control_plane::blocking::run("Component installation preparation", move || {
                let _lease = batch_lease;
                if owner.legacy_cua()? {
                    // The signed candidate was checked above. Publish its receipt last.
                    let dir = owner.directory();
                    let notices = dir.join("THIRD-PARTY-NOTICES.txt");
                    if !notices.try_exists()? {
                        crate::file_publication::publish_artifact(
                            &notices,
                            candidate.notices_text.as_bytes(),
                        )?;
                    }
                    crate::file_publication::publish_artifact(
                        &dir.join("asset-v1.json"),
                        &serde_json::to_vec(&candidate)?,
                    )?;
                    delivery::sync_directory(&dir)?;
                }
                if owner.installed_identity()?.is_some() {
                    if owner.kind == Kind::Speech {
                        speech::verify(&owner.directory().join(&candidate.entry))?;
                    }
                    return Ok(None);
                }
                let staging = ComponentStage::new(&owner.root)?;
                let archive =
                    tempfile::NamedTempFile::new_in(&owner.root).map_err(ErrorInput::from)?;
                Ok(Some((staging, archive)))
            })
            .await?;
        let owner = self.clone();
        if let Some((_, archive)) = &prepared {
            if let Some(source) = import {
                delivery::import_verified(
                    source,
                    archive.path(),
                    if imported_kernel {
                        kata::binary_bytes()
                    } else {
                        asset.size_bytes
                    },
                    if imported_kernel {
                        &asset.binary_sha256
                    } else {
                        &asset.sha256
                    },
                    Some(&mut progress),
                )
                .await?;
            } else {
                let config = &self.delivery_configuration;
                let url = delivery::resolve_artifact_url(
                    self.catalog_url
                        .as_deref()
                        .ok_or("Component source missing")?,
                    &asset.url,
                    config.environment,
                )?;
                let transfer = match self.kind {
                    Kind::Speech => Some(delivery::DataTransfer {
                        progress: &mut progress,
                        permits_redirect: speech::permits_redirect,
                    }),
                    Kind::Kata => Some(delivery::DataTransfer {
                        progress: &mut progress,
                        permits_redirect: kata::permits_redirect,
                    }),
                    _ => None,
                };
                delivery::download_with_progress(
                    &url,
                    archive.path(),
                    asset.size_bytes,
                    &asset.sha256,
                    &config.network,
                    config.environment,
                    transfer,
                )
                .await?;
            }
        }
        // Dropping the preparation future can never enqueue a late publication.
        Ok(move || {
            let _lease = lease;
            let Some((staging, archive)) = prepared else {
                return Ok(owner.status_blocking(false));
            };
            let material = staging.path();
            if owner.kind == Kind::Speech || imported_kernel {
                archive
                    .persist_noclobber(material.join(&asset.entry))
                    .map_err(ErrorInput::source)?;
            } else if owner.kind == Kind::Kata {
                kata::extract(archive.path(), material)?;
            } else if owner.kind == Kind::Cua {
                cua::extract(archive.path(), material)?;
            } else if asset.entry == "tilt.exe" {
                super::windows_archive::extract(archive.path(), material)?;
            } else {
                delivery::unpack_archive(archive.path(), material)?;
            }
            crate::file_publication::publish_artifact(
                &material.join("THIRD-PARTY-NOTICES.txt"),
                asset.notices_text.as_bytes(),
            )?;
            owner.verify_material(material, &asset)?;
            crate::file_publication::publish_artifact(
                &material.join("asset-v1.json"),
                &serde_json::to_vec(&asset).map_err(ErrorInput::from)?,
            )?;
            staging.publish(&owner.directory())?;
            let status = owner.status_blocking(false);
            if !status.ready {
                return Err("Component publication did not become readable".into());
            }
            Ok(status)
        })
    }

    pub(super) fn retired_directories(&self) -> Result<Vec<PathBuf>, ErrorInput> {
        self.directories(".retired-")
    }
    pub(super) fn material_directories(&self) -> Result<Vec<PathBuf>, ErrorInput> {
        self.directories("")
    }
    fn directories(&self, prefix: &str) -> Result<Vec<PathBuf>, ErrorInput> {
        if self.root.try_exists()? {
            native_filesystem::directory_identity(&self.root)?;
        }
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
                .and_then(|name| name.strip_prefix(prefix))
                .is_some_and(is_digest)
            {
                let kind = entry.file_type().map_err(ErrorInput::from)?;
                if !kind.is_dir() || kind.is_symlink() {
                    return Err("Component retired material must be a regular directory".into());
                }
                // A digest-shaped name alone is never evidence of ownership.
                let path = entry.path();
                if let Ok(asset) = read_record(&path) {
                    if self.validate_identity(&asset).is_ok() {
                        paths.push(path);
                    }
                } else if prefix == ".retired-" && self.legacy_at(&path).unwrap_or(false) {
                    paths.push(path);
                }
            }
        }
        Ok(paths)
    }

    fn check_owned_files(&self, path: &Path) -> Result<Vec<PathBuf>, ErrorInput> {
        if self.legacy_at(path)? {
            return fs::read_dir(path)?.map(|e| Ok(e?.path())).collect();
        }
        let record = read_record(path)?;
        self.validate_identity(&record)?;
        let mut files = Vec::new();
        for item in fs::read_dir(path)? {
            let file = item?.path();
            let name = file
                .file_name()
                .and_then(|n| n.to_str())
                .ok_or("Unrecognized component file")?;
            if !receipt_file(name) && !record.required_files.iter().any(|s| s == name) {
                return Err("Unrecognized file in component installation; cleanup stopped".into());
            }
            native_filesystem::open_regular(&file)?;
            if name != "asset-v1.json" {
                files.push(file);
            }
        }
        files.push(path.join("asset-v1.json"));
        Ok(files)
    }

    fn cleanup_retired(&self) -> Result<(), ErrorInput> {
        for path in self.retired_directories()? {
            for file in self.check_owned_files(&path)? {
                fs::remove_file(file)?;
            }
            fs::remove_dir(path)?;
        }
        delivery::sync_directory(&self.root)
    }

    fn uninstall_blocking(&self) -> Result<ComponentStatus, ErrorInput> {
        self.uninstall_inner().map_err(|e| failure(self.kind, e))
    }

    fn uninstall_inner(&self) -> Result<ComponentStatus, ErrorInput> {
        fs::create_dir_all(&self.root).map_err(ErrorInput::from)?;
        let _lease =
            WriterLease::try_acquire(&self.root.join("installation")).map_err(ErrorInput::from)?;
        let mut assets = self.material_directories()?;
        if self.legacy_cua()? {
            assets.push(self.directory());
        }
        let retirement = (|| -> Result<(), ErrorInput> {
            self.cleanup_retired()?;
            for path in assets {
                self.check_owned_files(&path)?;
                let digest = path
                    .file_name()
                    .and_then(|s| s.to_str())
                    .ok_or("Invalid component directory")?;
                let target = self.root.join(format!(".retired-{digest}"));
                if target.try_exists()? {
                    return Err("Unrecognized retirement destination".into());
                }
                fs::rename(&path, target).map_err(ErrorInput::from)?;
                delivery::sync_directory(&self.root)?;
            }
            self.cleanup_retired()
        })();
        let mut status = self.status_blocking(false);
        if let Err(error) = retirement {
            let scope = if self.kind == Kind::Tilt {
                "managedTiltCleanup"
            } else {
                "storageMaintenance"
            };
            let failure = sdable_core::error::ErrorScope::named(scope).capture(error);
            status.error = Some(failure.to_string());
            status.diagnostic = Some(crate::response::diagnostic(scope, failure));
        }
        Ok(status)
    }
}
