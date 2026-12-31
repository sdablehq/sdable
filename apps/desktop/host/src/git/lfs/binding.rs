use super::*;

impl Operation {
    pub(in crate::git) fn bind_native_filters(
        &self,
        cmd: &mut Command,
        path: &Path,
        verb: &str,
    ) -> Result<Option<tempfile::TempDir>, GitMaterialError> {
        let runtime = self.runtime()?;
        filters::bind(
            self,
            cmd,
            path,
            verb,
            filters::FilterPolicy {
                manage_lfs: runtime.managed(),
                allow_custom: self.permit.is_some(),
                has_lfs: self.lfs_material.load(std::sync::atomic::Ordering::Relaxed),
            },
            || runtime.lfs_client().is_ok(),
            || {
                tempfile::Builder::new()
                    .prefix("sdable-lfs-")
                    .tempdir()
                    .map_err(cleanup_read_failure)
            },
            || self.lfs_store(path),
            || self.git_common_directory(path),
        )
    }

    pub(super) fn lfs_store(&self, path: &Path) -> Result<PathBuf, GitMaterialError> {
        if self.runtime()?.managed() {
            self.runtime()?.lfs_client()?;
            return discovery::client_store(self, path, unavailable);
        }
        discovery::configured_store(
            &self.git_common_directory(path)?,
            |args| self.git_output(path, args),
            |out| command_failure(&out),
        )
        .map_err(Into::into)
    }
}
