use super::*;
use sdable_core::authority::FileRestoration;
use std::io;

fn changed() -> GitMaterialError {
    GitMaterialError::BasisChanged("The restoration source or target changed. Review the version in Storage & resources and create a new draft.".into())
}

impl Operation {
    fn restoration_file(
        &self,
        source: &Path,
        target: &str,
        plan: &FileRestoration,
    ) -> Result<Resource, GitMaterialError> {
        let path = Path::new(&plan.path);
        if !valid_oid(target)
            || !valid_oid(&plan.commit)
            || target != plan.target
            || !self.is_ancestor(source, &plan.commit, target)?
            || path.components().any(|part| {
                !matches!(part, std::path::Component::Normal(_))
                    || part.as_os_str().eq_ignore_ascii_case(".git")
                    || part.as_os_str().eq_ignore_ascii_case(".sdable")
            })
            || !self.lfs_attributes(source, Some(target), &[path])?[0]
        {
            return Err(changed());
        }
        let tree = self.entries_at_paths(source, &plan.commit, [plan.path.as_str()])?;
        self.tree_resources(source, &plan.commit, &tree)?
            .into_iter()
            .find(|f| f.path == path && f.oid == plan.oid && f.available)
            .ok_or_else(changed)
    }
}

impl GitSession {
    pub(crate) fn check_restoration(
        &self,
        source: &Path,
        target: &str,
        plan: &FileRestoration,
    ) -> Result<(), GitMaterialError> {
        self.read().restoration_file(source, target, plan).map(drop)
    }

    // Invoked exclusively on a freshly allocated, identity-checked execution
    // worktree, never the registered source or a resumed working directory.
    pub(crate) fn restore_workspace_file(
        &self,
        workspace: &Path,
        target: &str,
        plan: &FileRestoration,
    ) -> Result<(), GitMaterialError> {
        self.with_write(workspace, |op| {
            if !workspace.join(".git").is_file() || op.resolve_ref(workspace, "HEAD")? != target {
                return Err(changed());
            }
            let item = op.restoration_file(workspace, target, plan)?;
            let dest = workspace.join(&item.path);
            let parent = dest.parent().ok_or_else(changed)?;
            if parent.canonicalize().map_err(cleanup_read_failure)? != parent
                || !op.lfs_attributes(workspace, None, &[&item.path])?[0]
            {
                return Err(changed());
            }
            let source = item
                .pointer()
                .verified(&op.lfs_store(workspace)?)
                .map_err(cleanup_read_failure)?;
            let mut tmp = tempfile::NamedTempFile::new_in(parent).map_err(cleanup_read_failure)?;
            if copy_digest(source, &mut tmp).map_err(cleanup_read_failure)? != item.pointer() {
                return Err(changed());
            }
            tmp.as_file().sync_all().map_err(cleanup_read_failure)?;
            let tree = op.entries_at_paths(workspace, target, [plan.path.as_str()])?;
            let tracked = tree.iter().any(|e| e.path == item.path);
            if op.resolve_ref(workspace, "HEAD")? != target {
                return Err(changed());
            }
            if tracked {
                let live = safe_file(workspace, &item.path).map_err(cleanup_read_failure)?;
                let expected = op
                    .tree_resources(workspace, target, &tree)?
                    .into_iter()
                    .find(|f| f.path == item.path)
                    .ok_or_else(changed)?;
                let mode = live.metadata().map_err(cleanup_read_failure)?.permissions();
                if copy_digest(live, io::sink()).map_err(cleanup_read_failure)?
                    != expected.pointer()
                {
                    return Err(changed());
                }
                tmp.as_file()
                    .set_permissions(mode)
                    .map_err(cleanup_read_failure)?;
                tmp.persist(&dest)
                    .map_err(|e| cleanup_read_failure(e.error))?;
            } else {
                tmp.persist_noclobber(&dest)
                    .map_err(|e| cleanup_read_failure(e.error))?;
            }
            let result = safe_file(workspace, &item.path).map_err(cleanup_read_failure)?;
            if copy_digest(result, io::sink()).map_err(cleanup_read_failure)? != item.pointer() {
                return Err(changed());
            }
            Ok(())
        })
    }
}
