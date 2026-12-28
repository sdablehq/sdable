use super::*;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct SettledRunTarget {
    scope: ResourceScope,
}
impl SettledRunTarget {
    pub(crate) fn scope(&self) -> &ResourceScope {
        &self.scope
    }
    pub(crate) fn validate_for(
        &self,
        root: &Path,
        project: &sdable_core::ProjectId,
        attempt: &sdable_core::authority::AttemptId,
    ) -> Result<(), ErrorInput> {
        self.scope.validate()?;
        let expected = root
            .join("attempts")
            .join(native_filesystem::run_component(&self.scope.run_id()));
        if self.scope.project_id != project.as_str()
            || self.scope.attempt_id != attempt.as_str()
            || self.scope.run_directory != expected
            || self.scope.record_path != expected.join("resource-owner.json")
        {
            return Err("Settled Service target does not belong to this Attempt".into());
        }
        Ok(())
    }
}

pub(crate) fn settled_run_target(
    scope: &ResourceScope,
) -> Result<Option<SettledRunTarget>, ErrorInput> {
    api::owned((|| {
        match fs::symlink_metadata(&scope.run_directory) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error.into()),
            Ok(metadata) if metadata.is_dir() && !metadata.file_type().is_symlink() => {}
            Ok(_) => return Err("Service removal target is not an owned directory".into()),
        }
        let ticket = ticket_for_scope_raw(scope)?;
        let owner = open(&ticket)?;
        let record = owner.verified_snapshot().map_err(ErrorInput::from)?.value;
        if record.phase != ResourcePhase::Stopped || !isolation_settled(&scope.run_directory)? {
            return Err("Service owner has not settled; removal target withheld".into());
        }
        for helper in protocol::helper_records(&scope.run_directory)? {
            if helper.phase != ResourcePhase::Stopped
                || helper.scope.project_id != record.scope.project_id
                || helper.scope.attempt_id != record.scope.attempt_id
                || helper.scope.service_id != record.scope.service_id
                || helper.scope.workspace != record.scope.workspace
            {
                return Err("Service helper owner has not settled in the same scope".into());
            }
        }
        Ok(Some(SettledRunTarget {
            scope: record.scope,
        }))
    })())
}

pub(crate) fn directories(root: &Path) -> Result<Vec<PathBuf>, ErrorInput> {
    let entries = match fs::read_dir(root.join("attempts")) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error.into()),
    };
    let mut paths = Vec::new();
    for entry in entries {
        let entry = entry.map_err(ErrorInput::from)?;
        if !entry.file_type().map_err(ErrorInput::from)?.is_dir() {
            return Err("Preview resource directory is redirected or unknown".into());
        }
        paths.push(entry.path());
    }
    paths.sort();
    Ok(paths)
}

fn read_scope(
    root: &Path,
    project: &sdable_core::ProjectId,
    directory: &Path,
    expected: Option<&sdable_core::authority::AttemptId>,
) -> Result<ResourceScope, ErrorInput> {
    let key = directory
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or("Invalid Service resource scope")?;
    let record = read_current::<ResourceRecord>(
        &directory.join("resource-owner.json"),
        &Identity::runtime(KIND, key, SCHEMA_VERSION),
        valid,
    )
    .map_err(ErrorInput::from)?
    .value;
    let attempt = sdable_core::authority::AttemptId::from(record.scope.attempt_id.clone());
    let target = SettledRunTarget {
        scope: record.scope,
    };
    target.validate_for(root, project, expected.unwrap_or(&attempt))?;
    if target.scope.run_directory != directory {
        return Err("Service owner record was moved from its run directory".into());
    }
    Ok(target.scope)
}

pub(crate) fn scopes_for_project(
    root: &Path,
    project: &sdable_core::ProjectId,
) -> Result<Vec<ResourceScope>, ErrorInput> {
    api::owned((|| {
        let mut scopes = Vec::new();
        for directory in directories(root)? {
            if record_path_for_run(&directory)?.is_none() {
                continue;
            }
            scopes.push(read_scope(root, project, &directory, None)?);
        }
        Ok(scopes)
    })())
}

pub(crate) fn scopes_for_attempt_outcomes(
    root: &Path,
    project: &sdable_core::ProjectId,
    attempt: &sdable_core::authority::AttemptId,
) -> Result<Vec<Result<ResourceScope, ErrorInput>>, ErrorInput> {
    api::owned((|| {
        let entries = match fs::read_dir(root.join("attempts")) {
            Ok(entries) => entries,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(error) => return Err(error.into()),
        };
        let prefix = native_filesystem::run_component(&format!("{}::", attempt.as_str()));
        let mut candidates = Vec::new();
        for entry in entries {
            let entry = entry.map_err(ErrorInput::from)?;
            if entry.file_name().to_string_lossy().starts_with(&prefix) {
                candidates.push(entry);
            }
        }
        candidates.sort_by_key(|entry| entry.path());
        Ok(candidates
            .into_iter()
            .map(|entry| {
                api::owned((|| {
                    if !entry.file_type().map_err(ErrorInput::from)?.is_dir() {
                        return Err("Service resource scope is not an owned directory".into());
                    }
                    read_scope(root, project, &entry.path(), Some(attempt))
                })())
            })
            .collect())
    })())
}

pub(crate) fn scopes_for_attempt(
    root: &Path,
    project: &sdable_core::ProjectId,
    attempt: &sdable_core::authority::AttemptId,
) -> Result<Vec<ResourceScope>, ErrorInput> {
    scopes_for_attempt_outcomes(root, project, attempt)?
        .into_iter()
        .collect()
}

pub(crate) fn cleanup_unpublished_scope(scope: &ResourceScope) -> Result<(), ErrorInput> {
    use sdable_core::managed_storage::WriterLease;
    api::owned((|| {
        scope.validate_identity()?;
        if scope.record_path != scope.run_directory.join("resource-owner.json") {
            return Err("Unpublished cleanup requires the main Service scope".into());
        }
        match fs::symlink_metadata(&scope.run_directory) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(error) => return Err(error.into()),
            Ok(metadata) if metadata.is_dir() && !metadata.file_type().is_symlink() => {}
            Ok(_) => return Err("Unpublished Service scope is not an owned directory".into()),
        }
        let lease = WriterLease::try_acquire(&scope.record_path).map_err(ErrorInput::from)?;
        let mut files = Vec::new();
        for entry in fs::read_dir(&scope.run_directory).map_err(ErrorInput::from)? {
            let entry = entry.map_err(ErrorInput::from)?;
            let name = entry.file_name();
            let name = name
                .to_str()
                .ok_or("Unknown unpublished Service material")?;
            let temporary = name
                .strip_prefix("resource-owner.json.")
                .and_then(|name| name.strip_suffix(".tmp"))
                .is_some_and(|revision| {
                    revision.len() == 48 && revision.bytes().all(|byte| byte.is_ascii_hexdigit())
                });
            let kind = entry.file_type().map_err(ErrorInput::from)?;
            if (name != "resource-owner.json.lock" && !temporary) || !kind.is_file() {
                return Err(
                    "Published or unknown Service material prevents unpublished cleanup".into(),
                );
            }
            files.push(entry.path());
        }
        drop(lease);
        for file in files {
            fs::remove_file(file).map_err(ErrorInput::from)?;
        }
        native_filesystem::sync_directory(&scope.run_directory).map_err(ErrorInput::from)?;
        fs::remove_dir(&scope.run_directory).map_err(ErrorInput::from)?;
        native_filesystem::sync_directory(
            scope
                .run_directory
                .parent()
                .ok_or("Invalid Service scope parent")?,
        )
        .map_err(ErrorInput::from)
    })())
}

#[cfg(test)]
mod tests;
