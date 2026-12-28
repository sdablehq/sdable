use crate::application_configuration::{DownloadConfiguration, Environment};
use flate2::read::GzDecoder;
use sdable_core::error::ErrorInput;
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{self, Read},
    path::{Component, Path},
};

#[derive(Clone)]
pub(crate) struct DeliveryTasks {
    pub(crate) supervisor: std::sync::Arc<crate::control_plane::task_supervisor::TaskSupervisor>,
    exit: std::sync::Arc<crate::control_plane::exit::ExitCoordinator>,
}

impl DeliveryTasks {
    pub(crate) fn for_app(app: &tauri::AppHandle) -> Result<Self, ErrorInput> {
        use tauri::Manager;
        Ok(Self {
            supervisor: crate::control_plane::task_supervisor::supervisor(app)?,
            exit: app
                .try_state::<std::sync::Arc<crate::control_plane::exit::ExitCoordinator>>()
                .map(|exit| exit.inner().clone())
                .ok_or_else(|| {
                    sdable_core::error::ErrorScope::named("hostTaskAdmissionFailed")
                        .message("App exit owner is not installed")
                })?,
        })
    }

    pub(crate) async fn observe<T: Send + 'static>(
        &self,
        operation: &'static str,
        scope: sdable_core::error::ErrorScope,
        work: impl std::future::Future<Output = Result<T, ErrorInput>> + Send + 'static,
    ) -> Result<T, ErrorInput> {
        use crate::control_plane::task_supervisor::TaskOutcome;
        let (send, receive) = tokio::sync::oneshot::channel();
        self.supervisor.submit_top_level(
            &self.exit,
            operation,
            async move {
                TaskOutcome::from_scoped_result(work.await.map_err(|error| scope.capture(error)))
            },
            move |outcome| async move {
                let result = outcome.and_then(|result| result);
                match send.send(result) {
                    Ok(()) | Err(Ok(_)) => Ok(()),
                    Err(Err(error)) => Err(error),
                }
            },
        )?;
        receive
            .await
            .map_err(|error| {
                sdable_core::error::ErrorScope::named("hostTaskSupervisionFailed").source(error)
            })?
            .map_err(ErrorInput::from)
    }
}

pub(crate) fn require_tasks(tasks: &Option<DeliveryTasks>) -> Result<&DeliveryTasks, ErrorInput> {
    tasks.as_ref().ok_or_else(|| {
        sdable_core::error::ErrorScope::named("hostTaskAdmissionFailed")
            .message("Component delivery has no App task receiver")
            .into()
    })
}

pub(crate) async fn fetch_bytes(
    url: &str,
    limit: usize,
    network: &DownloadConfiguration,
    environment: Environment,
) -> Result<Vec<u8>, ErrorInput> {
    validate_source(url, environment)?;
    if url.starts_with("file://") {
        let path = tauri::Url::parse(url)
            .map_err(ErrorInput::source)?
            .to_file_path()
            .map_err(|_| "Invalid component file URL")?;
        return crate::control_plane::blocking::run("Managed component catalog read", move || {
            let bytes = fs::read(path).map_err(|error| {
                ErrorInput::source(error).context("Could not read Managed component catalog")
            })?;
            if bytes.len() > limit {
                return Err("Managed component catalog is too large".into());
            }
            Ok(bytes)
        })
        .await;
    }
    let mut bytes = Vec::new();
    http_download(url, &mut bytes, limit as u64, network, environment).await?;
    Ok(bytes)
}

pub(crate) async fn download_to(
    url: &str,
    path: &Path,
    expected_size: u64,
    expected_hash: &str,
    network: &DownloadConfiguration,
    environment: Environment,
) -> Result<(), ErrorInput> {
    download_with_progress(
        url,
        path,
        expected_size,
        expected_hash,
        network,
        environment,
        None,
    )
    .await
}

pub(crate) struct DataTransfer<'a> {
    pub(crate) progress: &'a mut (dyn FnMut(u64) + Send),
    pub(crate) permits_redirect: fn(&reqwest::Url) -> bool,
}

pub(crate) async fn download_with_progress(
    url: &str,
    path: &Path,
    expected_size: u64,
    expected_hash: &str,
    network: &DownloadConfiguration,
    environment: Environment,
    transfer: Option<DataTransfer<'_>>,
) -> Result<(), ErrorInput> {
    validate_source(url, environment)?;
    let owned_path = path.to_path_buf();
    if url.starts_with("file://") {
        let source_path = tauri::Url::parse(url)
            .map_err(ErrorInput::source)?
            .to_file_path()
            .map_err(|_| "Invalid component file URL")?;
        return import_verified(
            source_path,
            path,
            expected_size,
            expected_hash,
            transfer.map(|data| data.progress),
        )
        .await;
    } else {
        let mut destination = tokio::fs::File::create(path)
            .await
            .map_err(ErrorInput::source)?;
        let transfer = if let Some(data) = transfer {
            let client = crate::application_http::client_with_redirects(
                reqwest::Client::builder(),
                data.permits_redirect,
            )
            .connect_timeout(std::time::Duration::from_secs(
                network.connect_timeout_seconds.into(),
            ))
            .read_timeout(std::time::Duration::from_secs(60))
            .timeout(std::time::Duration::from_secs(1800))
            .build()
            .map_err(ErrorInput::source)?;
            crate::application_http::write_download(
                client.get(url),
                &mut destination,
                expected_size,
                data.progress,
            )
            .await
        } else {
            http_download(url, &mut destination, expected_size, network, environment).await
        };
        let flushed = tokio::io::AsyncWriteExt::flush(&mut destination)
            .await
            .map_err(ErrorInput::source);
        drop(destination);
        if let Err(error) = transfer {
            let removed = tokio::fs::remove_file(path)
                .await
                .map_err(ErrorInput::source);
            let handling = [flushed.err(), removed.err()]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>();
            if handling.is_empty() {
                return Err(error);
            }
            let scope = sdable_core::error::ErrorScope::named("storageMaintenance");
            let mut primary = crate::response::transport_error(scope, error);
            for handling in handling {
                primary.handling_failed(crate::response::transport_error(scope, handling));
            }
            return Err(primary.into());
        }
        flushed?;
    }
    let hash = expected_hash.to_string();
    crate::control_plane::blocking::run("Managed component verification", move || {
        verify_download(&owned_path, expected_size, &hash)
    })
    .await
}

pub(crate) async fn import_verified(
    source: std::path::PathBuf,
    path: &Path,
    size: u64,
    expected: &str,
    mut progress: Option<&mut (dyn FnMut(u64) + Send)>,
) -> Result<(), ErrorInput> {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let input = crate::control_plane::blocking::run("Open local component", move || {
        let input = native_filesystem::open_regular(&source)?;
        if input.metadata()?.len() != size {
            return Err("Local component size mismatch".into());
        }
        Ok(input)
    })
    .await?;
    let mut input = tokio::fs::File::from_std(input);
    let mut out = tokio::fs::File::create(path).await?;
    // Dropping the future stops the transfer after at most one in-flight chunk.
    let mut hash = Sha256::new();
    let mut buffer = vec![0_u8; 256 * 1024];
    let mut written = 0;
    loop {
        let count = input.read(&mut buffer).await?;
        if count == 0 {
            break;
        }
        written += count as u64;
        if written > size {
            return Err("Local component grew during transfer".into());
        }
        out.write_all(&buffer[..count]).await?;
        hash.update(&buffer[..count]);
        if let Some(callback) = &mut progress {
            callback(written);
        }
    }
    out.flush().await?;
    if written != size || format!("{:x}", hash.finalize()) != expected {
        return Err("Local component does not match its signed manifest".into());
    }
    Ok(())
}

pub(crate) fn verify_download(
    path: &Path,
    expected_size: u64,
    expected_hash: &str,
) -> Result<(), ErrorInput> {
    let mut source = native_filesystem::open_regular(path).map_err(|error| {
        ErrorInput::from(error).context("Could not open Managed component download")
    })?;
    let mut hasher = Sha256::new();
    let mut size = 0_u64;
    let mut buffer = [0_u8; 64 * 1024];
    loop {
        let read = source.read(&mut buffer).map_err(|error| {
            ErrorInput::from(error).context("Could not read Managed component download")
        })?;
        if read == 0 {
            break;
        }
        size += read as u64;
        if size > expected_size {
            return Err("Managed component download is larger than declared".into());
        }
        hasher.update(&buffer[..read]);
    }
    if size != expected_size {
        return Err("Managed component download size does not match its signed manifest".into());
    }
    if format!("{:x}", hasher.finalize()) != expected_hash {
        return Err("Managed component download hash does not match its signed manifest".into());
    }
    Ok(())
}

pub(crate) fn resolve_artifact_url(
    catalog_url: &str,
    artifact_url: &str,
    environment: Environment,
) -> Result<String, ErrorInput> {
    validate_source(catalog_url, environment)?;
    let catalog = tauri::Url::parse(catalog_url).map_err(ErrorInput::source)?;
    let artifact = catalog.join(artifact_url).map_err(ErrorInput::source)?;
    validate_source(artifact.as_str(), environment)?;
    Ok(artifact.into())
}

pub(crate) fn validate_source(url: &str, environment: Environment) -> Result<(), ErrorInput> {
    let valid = match environment {
        Environment::Test => tauri::Url::parse(url)
            .ok()
            .is_some_and(|url| url.scheme() == "file" && url.to_file_path().is_ok()),
        Environment::Production => environment.permits_network_url(url),
    };
    if valid {
        Ok(())
    } else {
        Err("Managed component download source does not match the application environment".into())
    }
}

async fn http_download(
    url: &str,
    destination: &mut (impl tokio::io::AsyncWrite + Unpin),
    limit: u64,
    network: &DownloadConfiguration,
    environment: Environment,
) -> Result<(), ErrorInput> {
    http_download_with_builder(
        url,
        destination,
        limit,
        network,
        environment,
        reqwest::Client::builder(),
    )
    .await
}

async fn http_download_with_builder(
    url: &str,
    destination: &mut (impl tokio::io::AsyncWrite + Unpin),
    limit: u64,
    network: &DownloadConfiguration,
    environment: Environment,
    builder: reqwest::ClientBuilder,
) -> Result<(), ErrorInput> {
    let timeout = std::time::Duration::from_secs(u64::from(network.request_timeout_seconds));
    let client = crate::application_http::configure_client(environment, builder)
        .connect_timeout(std::time::Duration::from_secs(u64::from(
            network.connect_timeout_seconds,
        )))
        .timeout(timeout)
        .build()
        .map_err(ErrorInput::source)?;
    tokio::time::timeout(
        timeout,
        crate::application_http::transfer(url, destination, limit, environment, &client),
    )
    .await
    .map_err(|error| {
        ErrorInput::source(error).context("Managed component download operation timed out")
    })?
}

pub(crate) fn unpack_archive(archive: &Path, destination: &Path) -> Result<(), ErrorInput> {
    let file = File::open(archive).map_err(|error| {
        let detail = format!("could not open Managed component archive: {error}");
        ErrorInput::from(error).context(detail)
    })?;
    let mut archive = tar::Archive::new(GzDecoder::new(file));
    let entries = archive.entries().map_err(|error| {
        let detail = format!("could not read Managed component archive: {error}");
        ErrorInput::from(error).context(detail)
    })?;
    for entry in entries {
        let mut entry = entry.map_err(|error| {
            let detail = format!("could not read Managed component entry: {error}");
            ErrorInput::from(error).context(detail)
        })?;
        if !entry.header().entry_type().is_file() && !entry.header().entry_type().is_dir() {
            return Err("Managed component archive contains an unsupported entry type".into());
        }
        let path = entry.path().map_err(|error| {
            let detail = format!("Managed component archive path is invalid: {error}");
            ErrorInput::from(error).context(detail)
        })?;
        if path
            .components()
            .any(|component| !matches!(component, Component::Normal(_) | Component::CurDir))
        {
            return Err("Managed component archive path escapes the install directory".into());
        }
        if !entry.unpack_in(destination).map_err(|error| {
            let detail = format!("could not unpack Managed component entry: {error}");
            ErrorInput::from(error).context(detail)
        })? {
            return Err("Managed component archive path escapes the install directory".into());
        }
    }
    Ok(())
}

pub(crate) fn verify_signature(
    public_key: &str,
    signature: &str,
    payload: &[u8],
) -> Result<(), ErrorInput> {
    use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64};
    use ed25519_dalek::{Signature, VerifyingKey};
    let key_bytes: [u8; 32] = BASE64
        .decode(public_key)
        .map_err(|_| "Managed component public key is invalid")?
        .try_into()
        .map_err(|_| "Managed component public key has an invalid length")?;
    let key = VerifyingKey::from_bytes(&key_bytes)
        .map_err(|_| "Managed component public key is invalid")?;
    let signature = Signature::try_from(
        BASE64
            .decode(signature)
            .map_err(|_| "Managed component signature is invalid")?
            .as_slice(),
    )
    .map_err(|_| "Managed component signature is invalid")?;
    (key.verify_strict(payload, &signature)
        .map_err(|_| "Managed component signature verification failed".to_string()))
    .map_err(ErrorInput::message)
}

pub(crate) fn sync_directory(path: &Path) -> Result<(), ErrorInput> {
    native_filesystem::prepare_directory_sync(path)
        .and_then(|directory| directory.sync_all())
        .map_err(|error| {
            let detail = format!("could not sync Managed component directory: {error}");
            ErrorInput::from(error).context(detail)
        })
}

fn sync_tree(path: &Path) -> Result<(), ErrorInput> {
    let metadata = fs::symlink_metadata(path).map_err(|error| {
        let detail = format!("could not inspect Managed component staging: {error}");
        ErrorInput::from(error).context(detail)
    })?;
    if native_filesystem::is_link(&metadata) {
        return Err("Managed component staging contains a symbolic link".into());
    }
    if metadata.is_dir() {
        for entry in fs::read_dir(path).map_err(ErrorInput::from)? {
            sync_tree(&entry.map_err(ErrorInput::from)?.path())?;
        }
    } else if !metadata.is_file() {
        return Err("Managed component staging contains an unsupported file".into());
    }
    if metadata.is_dir() {
        return sync_directory(path);
    }
    native_filesystem::sync_file(path).map_err(|error| {
        let detail = format!("could not sync Managed component staging: {error}");
        ErrorInput::from(error).context(detail)
    })
}

fn ensure_absent(path: &Path) -> Result<(), ErrorInput> {
    match fs::symlink_metadata(path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Ok(_) => Err("Managed component version already exists; it cannot be overwritten".into()),
        Err(error) => {
            Err(ErrorInput::from(error).context("could not inspect Managed component version"))
        }
    }
}

pub(crate) fn publish_staged(staging: &Path, destination: &Path) -> Result<(), ErrorInput> {
    publish_staged_with(staging, destination, || Ok(()), || Ok(()))
}

pub(crate) fn publish_staged_with(
    staging: &Path,
    destination: &Path,
    before_rename: impl FnOnce() -> Result<(), ErrorInput>,
    after_rename: impl FnOnce() -> Result<(), ErrorInput>,
) -> Result<(), ErrorInput> {
    publish_using(
        staging,
        destination,
        before_rename,
        || native_filesystem::rename_exclusive(staging, destination),
        after_rename,
    )
}

pub(crate) fn publish_using(
    staging: &Path,
    destination: &Path,
    before_rename: impl FnOnce() -> Result<(), ErrorInput>,
    rename: impl FnOnce() -> io::Result<()>,
    after_rename: impl FnOnce() -> Result<(), ErrorInput>,
) -> Result<(), ErrorInput> {
    if staging.parent() != destination.parent() {
        return Err("Managed component staging and version must share a parent".into());
    }
    ensure_absent(destination)?;
    sync_tree(staging)?;
    before_rename()?;
    ensure_absent(destination)?;
    rename().map_err(|error| {
        let detail = format!("could not publish Managed component version: {error}");
        ErrorInput::from(error).context(detail)
    })?;
    after_rename().map_err(|error| {
        let detail = format!(
            "Managed component commit uncertain: {error}",
            error = error.as_error()
        );
        ErrorInput::from(error).context(detail)
    })?;
    sync_directory(
        destination
            .parent()
            .ok_or("Managed component version has no parent")?,
    )
    .map_err(|error| {
        let detail = format!(
            "Managed component commit uncertain: {error}",
            error = error.as_error()
        );
        ErrorInput::from(error).context(detail)
    })
}

#[cfg(test)]
pub(crate) mod tests;
