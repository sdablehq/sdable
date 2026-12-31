use super::*;
use sdable_core::command_execution::CommandObserver;
use std::sync::atomic::{AtomicBool, Ordering};
use tempfile::TempDir;

// Never return embedded credentials or a signed query to a renderer.
pub(super) fn endpoint(url: &str) -> Option<String> {
    let normalized = if Path::new(url).is_absolute() {
        tauri::Url::from_file_path(url).ok()?.to_string()
    } else if !url.contains("://")
        && let Some((host, path)) = url.split_once(':')
    {
        format!("ssh://{host}/{path}")
    } else {
        url.to_owned()
    };
    let u = tauri::Url::parse(&normalized).ok()?;
    if u.password().is_some()
        || u.query().is_some()
        || u.fragment().is_some()
        || u.path().len() <= 1
    {
        return None;
    }
    match u.scheme() {
        "https" if u.username().is_empty() && u.host().is_some() => {}
        "ssh"
            if u.username()
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
                && !u.username().starts_with('-')
                && u.host_str().is_some_and(|h| !h.starts_with('-')) => {}
        "file" if u.host().is_none() && u.to_file_path().ok()?.is_absolute() => {}
        _ => return None,
    }
    Some(u.to_string())
}

struct Stop(Arc<AtomicBool>, Progress, PathBuf);
impl CommandObserver for Stop {
    fn observe(&self, _: &[u8]) -> Result<(), ErrorInput> {
        self.check()
    }
    fn check(&self) -> Result<(), ErrorInput> {
        self.1.read_local(&self.2);
        if self.0.load(Ordering::Acquire) {
            Err(ErrorInput::message("Transfer cancelled"))
        } else {
            Ok(())
        }
    }
}
impl Operation {
    pub(super) fn transfer_one(
        &self,
        source: &Path,
        store: &Path,
        ptr: &Pointer,
        url: &str,
        upload: bool,
        stop: Arc<AtomicBool>,
        progress: Progress,
    ) -> Result<TempDir, GitMaterialError> {
        if endpoint(url).as_deref() != Some(url) {
            return Err(unavailable("Select a verified file source"));
        }
        let runtime = self.runtime()?;
        let client = runtime.lfs_client()?;
        // macOS exposes the temp root through /var -> /private/var.
        // Canonicalize the trusted parent once, before creating the private store.
        let parent = std::env::temp_dir()
            .canonicalize()
            .map_err(cleanup_read_failure)?;
        let root = tempfile::tempdir_in(parent).map_err(cleanup_read_failure)?;
        let base = root.path().canonicalize().map_err(cleanup_read_failure)?;
        // The bundled client handles file remotes. On the network Git LFS
        // has its own redirects and object URLs, so authorize every HTTP
        // action through the Host's existing TLS client.
        if !url.starts_with("file://") {
            let stage = base.join(".git/lfs");
            fs::create_dir(base.join(".git")).map_err(cleanup_read_failure)?;
            transport::staged(store, &stage, ptr, upload, cleanup_read_failure, || {
                super::network::run(self, source, url, ptr, &stage, upload, stop, progress)
            })?;
            return Ok(root);
        }
        let observer = Arc::new(Stop(stop, progress, base.join("transfer-progress")));
        let run = |is_lfs: bool,
                   args: &[&str],
                   input: Option<Vec<u8>>|
         -> Result<Output, GitMaterialError> {
            observer.check().map_err(execution::owner_failure)?;
            let mut cmd = Command::new(if is_lfs {
                client.as_path()
            } else {
                runtime.program()
            });
            transport::isolated_environment(&mut cmd, &base, &observer.2);
            runtime.bind(&mut cmd);
            // The isolated file adapter has no need for host PATH entries.
            cmd.env(
                "PATH",
                std::env::join_paths([
                    runtime.program().parent().unwrap(),
                    client.parent().unwrap(),
                    Path::new("/usr/bin"),
                    Path::new("/bin"),
                ])
                .map_err(|_| unavailable("Invalid transfer path"))?,
            );
            cmd.args(args);
            let remaining = self
                .deadline
                .checked_duration_since(Instant::now())
                .ok_or(GitMaterialError::TimedOut("file transfer"))?;
            let output = if is_lfs {
                self.executor
                    .output_observed(cmd, input, remaining, Box::new(()), observer.clone())
            } else {
                self.executor.output(cmd, input, remaining, Box::new(()))
            }
            .map_err(execution::owner_failure)?;
            Ok(output)
        };
        let failed = |failure| {
            use transport::Failure;
            let detail = match failure {
                Failure::Denied => {
                    "Access denied. Verify access to this remote or select a local copy."
                }
                Failure::Missing => "File not found on this remote. Select a verified local copy.",
                Failure::Capacity => "Insufficient disk space. Free space and retry.",
                Failure::Unknown => {
                    "File transfer was not confirmed. Check the remote and connection, then retry."
                }
            };
            GitMaterialError::CommandFailed(detail.into())
        };
        transport::local(
            &base,
            store,
            ptr,
            url,
            upload,
            run,
            failed,
            cleanup_read_failure,
        )?;
        Ok(root)
    }
}
