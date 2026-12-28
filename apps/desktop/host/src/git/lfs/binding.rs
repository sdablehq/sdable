use super::*;

impl Operation {
    pub(in crate::git) fn bind_lfs(
        &self,
        command: &mut Command,
        path: &Path,
        args: &[&str],
    ) -> Result<(), GitMaterialError> {
        let mut options = args.iter().copied();
        let verb = loop {
            match options.next() {
                Some("-c") => {
                    options.next();
                }
                Some(arg) if arg.starts_with('-') => {}
                Some(arg) => break arg,
                None => return Ok(()),
            }
        };
        let checkout = matches!(
            verb,
            "reset"
                | "merge"
                | "rebase"
                | "checkout"
                | "switch"
                | "revert"
                | "cherry-pick"
                | "am"
                | "read-tree"
        ) || (verb == "worktree" && options.next() == Some("add"));
        let save = verb == "add";
        if !checkout
            && !save
            && !matches!(
                verb,
                // write-tree may refresh a racily clean index entry in the
                // same timestamp tick as add. That comparison must be read-only.
                "status"
                    | "diff"
                    | "hash-object"
                    | "commit"
                    | "merge-tree"
                    | "update-index"
                    | "write-tree"
            )
        {
            return Ok(());
        }
        if !self.runtime()?.managed() {
            return Ok(());
        }
        let exe = std::env::current_exe().map_err(cleanup_read_failure)?;
        #[cfg(test)]
        let exe = exe
            .parent()
            .and_then(Path::parent)
            .unwrap()
            .join("sdable-desktop");
        command
            .env("SDABLE_LFS_WORKER", exe)
            .env_remove("SDABLE_LFS_STORE")
            .args([
                "-c",
                if save {
                    "filter.lfs.process=\"$SDABLE_LFS_WORKER\" --sdable-lfs-filter process-save"
                } else {
                    "filter.lfs.process=\"$SDABLE_LFS_WORKER\" --sdable-lfs-filter process-probe"
                },
            ]);
        if checkout || save {
            // Unknown storage and extensions are rejected only if an actual
            // path requests conversion. Never execute a repository program.
            if let Ok(store) = self.lfs_store(path) {
                command.env("SDABLE_LFS_STORE", store);
            }
        }
        Ok(())
    }

    pub(super) fn lfs_store(&self, path: &Path) -> Result<PathBuf, GitMaterialError> {
        let config = self.configuration(path)?;
        let common = self.git_common_directory(path)?;
        let mut store = common.join("lfs");
        for (key, value) in config.values() {
            if key == "lfs.storage" && !value.is_empty() {
                store = common.join(value);
            }
            if key.starts_with("lfs.extension.")
                || (key.ends_with(".locksverify") && value == "true")
            {
                return Err(unsupported(
                    "This project requires a custom file converter or mandatory lock verification",
                ));
            }
        }
        if store.parent() != Some(&common) || store.file_name().is_none_or(|name| name != "lfs") {
            return Err(unsupported(
                "The configured file store is outside the verified project storage",
            ));
        }
        Ok(store)
    }
}
