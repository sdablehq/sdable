use super::*;
use worktree_git::query;

impl GitSession {
    pub(crate) fn initialize(
        &self,
        target: &Path,
        allow_create: bool,
    ) -> Result<sdable_core::GitStatus, GitMaterialError> {
        self.with_operation("initialize")
            .initialize_inner(target, allow_create, false)
            .map_err(GitMaterialError::classified)
    }

    pub(crate) fn initialize_for_registration(
        &self,
        target: &Path,
        allow_create: bool,
    ) -> Result<sdable_core::GitStatus, GitMaterialError> {
        self.with_operation("initialize")
            .initialize_inner(target, allow_create, true)
            .map_err(GitMaterialError::classified)
    }

    fn initialize_inner(
        &self,
        target: &Path,
        allow_create: bool,
        exclude_project_control: bool,
    ) -> Result<sdable_core::GitStatus, GitMaterialError> {
        let target = target.canonicalize().map_err(cleanup_read_failure)?;
        if !target.is_dir() {
            return Err(GitMaterialError::SourceMissing(target));
        }
        let mut operation = self.read();
        operation.permit = Some(self.acquire_write(&target, operation.deadline)?);
        let initialized = query::initialize(&target, None, false, allow_create, true, |args| {
            self.git.provider_resources.invalidate(&target)?;
            operation.run_git(&target, args).map(drop)
        })?;
        drop(operation);
        self.with_write(&target, |operation| {
            let actual = operation.repository_path(&target, query::Directory::Root)?;
            if actual != target {
                return Err(GitMaterialError::WorkspaceIdentityMismatch(
                    "registered source must be the actual Git top level".into(),
                ));
            }
            if exclude_project_control {
                operation.exclude_project_control(&target)?;
            }
            // Intake and rebind need readable repository metadata, not a
            // clean checkout. A full status may run clean filters on user files.
            query::unmerged_records(&worktree::Runner(operation), &target, &[])?;
            operation.branch_refs(&target)?;
            Ok(if initialized {
                sdable_core::GitStatus::Initialized
            } else {
                sdable_core::GitStatus::Existing
            })
        })
    }
}

impl Operation {
    fn exclude_project_control(&self, target: &Path) -> Result<(), GitMaterialError> {
        use sdable_core::managed_storage::{PublicationMode, WriterLease, publish_bytes};

        const RULE: &str = "/.sdable/";
        let info = self.git_common_directory(target)?.join("info");
        match fs::symlink_metadata(&info) {
            Ok(metadata) if metadata.is_dir() => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Ok(_) => return Err(GitMaterialError::UnsafeMaterialPath(info)),
            Err(error) => return Err(cleanup_read_failure(error)),
        }

        let path = info.join("exclude");
        let lease = WriterLease::try_acquire(&path)
            .map_err(|error| execution::owner_failure(ErrorInput::from(error)))?;
        let (mut bytes, mode) = match fs::symlink_metadata(&path) {
            Ok(metadata) if metadata.is_file() => (
                fs::read(&path).map_err(cleanup_read_failure)?,
                PublicationMode::Replace,
            ),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                (Vec::new(), PublicationMode::CreateNew)
            }
            Ok(_) => return Err(GitMaterialError::UnsafeMaterialPath(path)),
            Err(error) => return Err(cleanup_read_failure(error)),
        };
        if query::append_rule::<GitMaterialError>(&mut bytes, RULE)? {
            publish_bytes(&lease, &path, &bytes, mode)
                .map_err(|error| execution::owner_failure(ErrorInput::from(error)))?;
        }

        let ignored = query::ignored(
            &[".sdable/"],
            true,
            |args, input| self.execute_git(target, args, None, Some(input), None, || {}),
            |out| command_failure(&out),
        )?;
        if ignored.is_empty() {
            return Err(GitMaterialError::ReadFailed(
                "Git ignore rules leave the Sdable control directory exposed".into(),
            ));
        }
        Ok(())
    }
}
