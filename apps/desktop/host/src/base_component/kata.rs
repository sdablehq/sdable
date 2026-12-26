//! macOS isolation data is shared across projects. Only the Host publishes it.
use super::*;
use crate::application_configuration::ComponentDeliveryConfiguration;
use std::sync::LazyLock;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Pin {
    version: String,
    platform: String,
    url: String,
    size_bytes: u64,
    sha256: String,
    entry: String,
    archive_entry: String,
    binary_bytes: u64,
    binary_sha256: String,
    notices_text: String,
}
static PIN: LazyLock<Pin> = LazyLock::new(|| {
    serde_json::from_str(include_str!(
        "../../../../../third-party/kata/distribution.json"
    ))
    .expect("embedded Kata manifest")
});

pub(crate) const SUPPORTED: bool = cfg!(all(target_os = "macos", target_arch = "aarch64"));

pub(super) fn validate(asset: &Asset) -> Result<(), ErrorInput> {
    if !SUPPORTED
        || asset.size_bytes != PIN.size_bytes
        || asset.notices_text != PIN.notices_text
        || asset.entry != PIN.entry
        || PIN.archive_entry.is_empty()
    {
        return Err("Kata kernel differs from its pinned distribution".into());
    }
    Ok(())
}

pub(super) fn permits_redirect(url: &reqwest::Url) -> bool {
    url.scheme() == "https"
        && url.username().is_empty()
        && url.password().is_none()
        && url.port().is_none()
        && url.fragment().is_none()
        && matches!(
            url.host_str(),
            Some(
                "github.com"
                    | "release-assets.githubusercontent.com"
                    | "objects.githubusercontent.com"
            )
        )
}

pub(super) fn verify(path: &Path) -> Result<(), ErrorInput> {
    if native_filesystem::open_regular(path)?.metadata()?.len() != PIN.binary_bytes {
        return Err("Incorrect kernel size".into());
    }
    delivery::verify_download(path, PIN.binary_bytes, &PIN.binary_sha256)
}

// Never unpack the archive tree or follow vmlinux.container, which is a symlink.
// Open only the pinned regular member and verify its contents again before publication.
#[cfg(target_os = "macos")]
pub(super) fn extract(archive: &Path, directory: &Path) -> Result<(), ErrorInput> {
    use std::io::Read;
    let decoder = zstd::stream::read::Decoder::new(native_filesystem::open_regular(archive)?)?;
    let mut tar = tar::Archive::new(decoder.take(4 * 1024 * 1024 * 1024));
    for item in tar.entries()? {
        let mut entry = item?;
        if entry.path()? != Path::new(&PIN.archive_entry)
            && entry.path()? != Path::new(".").join(&PIN.archive_entry)
        {
            continue;
        }
        if !entry.header().entry_type().is_file() || entry.size() != PIN.binary_bytes {
            return Err("Unexpected Kata kernel member".into());
        }
        let mut file = fs::File::create_new(directory.join(&PIN.entry))?;
        if std::io::copy(&mut entry, &mut file)? != PIN.binary_bytes {
            return Err("Truncated Kata kernel".into());
        }
        file.sync_all()?;
        return Ok(());
    }
    Err("Pinned kernel not present in Kata distribution".into())
}
#[cfg(not(target_os = "macos"))]
pub(super) fn extract(_: &Path, _: &Path) -> Result<(), ErrorInput> {
    Err("Apple isolation is unavailable".into())
}

pub(crate) struct Kernel {
    pub(crate) descriptor: serde_json::Value,
    pub(crate) lease: fs::File,
}

impl ManagedComponent {
    pub(crate) fn kata(
        bundle_root: &Path,
        config: ComponentDeliveryConfiguration,
    ) -> Result<Self, ErrorInput> {
        if !SUPPORTED {
            return Err("Apple isolation is unavailable".into());
        }
        // The Host and the detached workspace worker already share this root.
        let root = bundle_root
            .parent()
            .ok_or("Missing shared Preview root")?
            .join("components/kata");
        Self::configured(
            Kind::Kata,
            root,
            config,
            Distribution {
                version: PIN.version.clone(),
                platform: PIN.platform.clone(),
                url: PIN.url.clone(),
                archive_sha256: PIN.sha256.clone(),
                binary_sha256: PIN.binary_sha256.clone(),
            },
        )
    }

    pub(crate) fn kata_for_state(state: &crate::RegistryState) -> Result<Self, ErrorInput> {
        let config = &state.application_configuration;
        let mut owner = Self::kata(
            state.preview_providers.bundles().installation_root(),
            config.delivery.kata(config.environment),
        )?;
        owner.delivery_tasks = Some(delivery::DeliveryTasks::for_app(&state.app_handle)?);
        Ok(owner)
    }

    pub(crate) fn acquire_kernel(&self) -> Result<Option<Kernel>, ErrorInput> {
        if self.kind != Kind::Kata {
            return Err("Expected Kata kernel".into());
        }
        if !self.root.try_exists()? {
            return Ok(None);
        }
        let lease = self.lock(false)?;
        Ok(self.entry()?.map(|path| Kernel {
            descriptor: serde_json::json!({"path":path,"sha256":PIN.binary_sha256,"bytes":PIN.binary_bytes}),
            lease,
        }))
    }

    pub(crate) async fn install_kernel(
        &self,
        roots: Vec<PathBuf>,
    ) -> Result<ComponentStatus, ErrorInput> {
        if self.kind != Kind::Kata {
            return Err("Expected Kata kernel".into());
        }
        let owner = self.clone();
        let (guard, source) = crate::control_plane::blocking::run("Kernel admission", move || {
            let guard = owner.lock(true)?;
            let source = roots.into_iter().find_map(legacy_kernel);
            Ok((guard, source))
        })
        .await?;
        self.install_material(guard, source).await
    }
}

// Old source.sha256 markers covered the archive only. Copy verified bytes,
// leave legacy directories in place for old installations and live guests.
fn legacy_kernel(root: PathBuf) -> Option<PathBuf> {
    let assets = root.join("assets");
    let directory = assets.join("kernel");
    for path in [&root, &assets, &directory] {
        native_filesystem::directory_identity(path).ok()?;
    }
    let file = directory.join("vmlinux");
    verify(&file).ok()?;
    Some(file)
}
pub(super) fn binary_bytes() -> u64 {
    PIN.binary_bytes
}

#[cfg(all(test, target_os = "macos", target_arch = "aarch64"))]
mod tests {
    use super::*;
    #[test]
    fn invalid_cache_marker_and_redirect_cannot_authorize_material() {
        let root = tempfile::tempdir().unwrap();
        let old = root.path().join("assets/kernel");
        fs::create_dir_all(&old).unwrap();
        fs::write(old.join("source.sha256"), PIN.sha256.as_bytes()).unwrap();
        fs::write(old.join("vmlinux"), b"corrupt").unwrap();
        assert!(legacy_kernel(root.path().into()).is_none());
        for url in [
            "http://github.com/file",
            "https://github.com.example.invalid/file",
            "https://name@github.com/file",
            "https://github.com:4321/file",
        ] {
            assert!(!permits_redirect(&reqwest::Url::parse(url).unwrap()));
        }
        assert!(permits_redirect(
            &reqwest::Url::parse("https://release-assets.githubusercontent.com/file?example=yes")
                .unwrap()
        ));
    }
    #[test]
    #[ignore = "requires pinned Kata archive with an ephemeral signed catalog"]
    fn signed_kernel_install_legacy_migration_lease_and_corruption() {
        let mut config = crate::application_configuration::test_preview_configuration();
        config.environment = crate::application_configuration::Environment::Test;
        config.catalog_url = std::env::var("SDABLE_TEST_KATA_CATALOG").unwrap();
        config.public_key = std::env::var("SDABLE_TEST_COMPONENT_PUBLIC_KEY").unwrap();
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        let mut owner = ManagedComponent::kata(&root.join("bundles"), config).unwrap();
        owner.delivery_tasks = Some(delivery::tests::task_owner().0);
        tauri::async_runtime::block_on(async {
            assert!(owner.acquire_kernel().unwrap().is_none());
            let status = owner.install_kernel(vec![]).await.unwrap();
            assert!(status.ready && status.installed);
            let kernel = owner.acquire_kernel().unwrap().unwrap();
            assert_eq!(kernel.descriptor["sha256"], PIN.binary_sha256);
            let path = owner.entry().unwrap().unwrap();
            let old = root.join("assets/kernel");
            fs::create_dir_all(&old).unwrap();
            fs::copy(&path, old.join("vmlinux")).unwrap();
            assert!(owner.shared_operation(Action::Status).await.unwrap().in_use);
            assert!(owner.lock(true).is_err());
            assert!(owner.acquire_kernel().unwrap().is_some());
            if let Some(runner) = std::env::var_os("SDABLE_TEST_KATA_RUNNER") {
                let probe = |command: &str, descriptor: &serde_json::Value| {
                    std::process::Command::new(&runner)
                        .arg(command)
                        .arg(root)
                        .arg(descriptor.to_string())
                        .output()
                        .unwrap()
                };
                let descriptor = kernel.descriptor.clone();
                for command in ["probe", "prepare"] {
                    let output = probe(command, &descriptor);
                    assert!(output.status.success(), "{output:?}");
                    let response: serde_json::Value =
                        serde_json::from_slice(&output.stdout).unwrap();
                    assert_eq!(response["protocolVersion"], 1);
                    assert_eq!(response["result"]["kernelReady"], true);
                    assert_eq!(response["result"]["ready"], true);
                }
                let mut invalid = descriptor.clone();
                invalid["sha256"] = serde_json::json!("0".repeat(64));
                assert!(!probe("prepare", &invalid).status.success());
                drop(kernel);
                let _exclusive = owner.lock(true).unwrap();
                assert!(!probe("probe", &descriptor).status.success());
            } else {
                drop(kernel);
            }
            assert!(
                !owner
                    .shared_operation(Action::Remove)
                    .await
                    .unwrap()
                    .installed
            );
            // The catalog signature authenticates the pinned upstream identity, not a local mirror URL.
            let catalog = tauri::Url::parse(&owner.delivery_configuration.catalog_url)
                .unwrap()
                .to_file_path()
                .unwrap();
            let mut asset: Asset = serde_json::from_slice(&fs::read(&catalog).unwrap()).unwrap();
            asset.url = "unavailable.tar.zst".into();
            fs::write(&catalog, serde_json::to_vec(&asset).unwrap()).unwrap();
            assert!(
                owner
                    .install_kernel(vec![root.to_owned()])
                    .await
                    .unwrap()
                    .ready
            );
            assert!(old.join("vmlinux").is_file());
            fs::write(&path, b"corrupt").unwrap();
            assert!(owner.acquire_kernel().is_err());
            assert!(!owner.shared_operation(Action::Status).await.unwrap().ready);
            assert!(
                !owner
                    .shared_operation(Action::Remove)
                    .await
                    .unwrap()
                    .installed
            );
            asset.signature.clear();
            fs::write(&catalog, serde_json::to_vec(&asset).unwrap()).unwrap();
            assert!(owner.install_kernel(vec![root.to_owned()]).await.is_err());
            assert!(!path.exists());
        });
    }
}
