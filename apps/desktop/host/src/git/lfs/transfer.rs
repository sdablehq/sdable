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
            if upload {
                ptr.save(&stage, ptr.verified(store).map_err(cleanup_read_failure)?)
                    .map_err(cleanup_read_failure)?;
            }
            super::network::run(self, source, url, ptr, &stage, upload, stop, progress)?;
            if !upload {
                ptr.verified(&stage).map_err(cleanup_read_failure)?;
            }
            return Ok(root);
        }
        let observer = Arc::new(Stop(stop, progress, base.join("transfer-progress")));
        let run = |args: &[&str], input: Option<Vec<u8>>| -> Result<String, GitMaterialError> {
            observer.check().map_err(execution::owner_failure)?;
            let is_lfs = args[0] == "lfs";
            let mut cmd = Command::new(if is_lfs {
                client.as_path()
            } else {
                runtime.program()
            });
            cmd.env_clear()
                .current_dir(&base)
                .env("GIT_CONFIG_GLOBAL", "/dev/null")
                .env("GIT_CONFIG_NOSYSTEM", "1")
                .env("GIT_TERMINAL_PROMPT", "0")
                .env("GIT_LFS_SKIP_SMUDGE", "0")
                .env("HOME", &base)
                .env("LANG", "C");
            cmd.env("GIT_LFS_PROGRESS", &observer.2);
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
            cmd.args(if is_lfs { &args[1..] } else { args });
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
            if !output.status.success() {
                // Network error text can contain authorization headers and signed URLs.
                let stderr = String::from_utf8_lossy(&output.stderr).to_lowercase();
                let detail = if stderr.contains("401")
                    || stderr.contains("403")
                    || stderr.contains("permission denied")
                    || stderr.contains("authentication")
                {
                    "Access denied. Verify access to this remote or select a local copy."
                } else if stderr.contains("404") || stderr.contains("not found") {
                    "File not found on this remote. Select a verified local copy."
                } else if stderr.contains("no space") {
                    "Insufficient disk space. Free space and retry."
                } else {
                    "File transfer was not confirmed. Check the remote and connection, then retry."
                };
                return Err(GitMaterialError::CommandFailed(detail.into()));
            }
            Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
        };
        run(&["init", "-q", "-b", "main"], None)?;
        for (k, v) in [
            ("remote.origin.url", url),
            ("lfs.concurrenttransfers", "1"),
            ("lfs.transfer.maxretries", "1"),
            ("http.followRedirects", "false"),
            ("lfs.fetchrecentalways", "false"),
        ] {
            run(&["config", "--local", k, v], None)?;
        }
        let temp_store = base.join(".git/lfs");
        if upload {
            ptr.save(
                &temp_store,
                ptr.verified(store).map_err(cleanup_read_failure)?,
            )
            .map_err(cleanup_read_failure)?;
            run(&["lfs", "push", "--object-id", "origin", &ptr.oid], None)?;
        } else {
            run(
                &["lfs", "smudge", "--", "content"],
                Some(ptr.encode().into_bytes()),
            )?;
            ptr.verified(&temp_store).map_err(cleanup_read_failure)?;
        }
        Ok(root)
    }
}
