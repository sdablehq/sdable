use super::*;
use crate::resource_owner;

#[cfg(test)]
pub(super) fn recover(execution: &Execution, git: &GitSession) -> Result<(), ErrorInput> {
    let source = execution.snapshot()?.source;
    git.with_workspace_cleanup(&source, |operation| recover_scoped(execution, operation))
}

pub(super) fn recover_scoped(
    execution: &Execution,
    git: &crate::git::Operation,
) -> Result<(), ErrorInput> {
    let mut record = execution.snapshot()?;
    let proof = use_lease::UseLease::acquire(
        &execution.scope,
        record.launch_pending || record.process.is_some(),
    )
    .map_err(|error| {
        let occupied = error
            .find_source::<std::io::Error>()
            .is_some_and(|cause| cause.kind() == std::io::ErrorKind::WouldBlock);
        let error = execution.resource_failure(error, "recoveryAcquire", "materialCleanup");
        if occupied {
            recovery::in_use(error)
        } else {
            error
        }
    })?;
    let observed = settle_released(execution);
    let release = proof.release().map_err(|error| {
        execution.resource_failure(error, "recoveryProofClose", "materialCleanup")
    });
    match (observed, release) {
        (Err(error), Ok(())) | (Ok(()), Err(error)) => return Err(error),
        (Err(primary), Err(error)) => return Err(with_cleanup(primary, error)),
        (Ok(()), Ok(())) => {}
    }
    let common = git
        .common_directory(&record.source)
        .map_err(ErrorInput::source)?;
    if common != record.common {
        return Err(retained(
            execution,
            "Source repository common directory changed",
        ));
    }
    let basis = sdable_core::git_material::WorkspaceCleanupBasis {
        workspace_id: record.workspace_id.clone(),
        common_directory: record.common.clone(),
        commit: record.commit.clone(),
    };
    git.remove_workspace_with_basis(&record.source, &basis)
        .map_err(|error| retained_cause(execution, ErrorInput::source(error)))?;
    cleanup_io(&execution.scope.io).map_err(|error| retained_cause(execution, error))?;
    record = execution.snapshot()?;
    record.cleanup_complete = true;
    execution.replace(record)
}

pub(super) fn settle_released(execution: &Execution) -> Result<(), ErrorInput> {
    let mut record = execution.snapshot()?;
    if let Some(identity) = &record.process {
        if !resource_owner::owned_group_members(identity)?.is_empty() {
            return Err(recovery::in_use(retained(
                execution,
                "Registered command group is still active",
            )));
        }
    }
    if record.launch_pending || record.process.is_some() {
        record.launch_pending = false;
        record.process = None;
        execution.replace(record)?;
    }
    Ok(())
}

pub(super) fn cleanup_io(path: &Path) -> Result<(), ErrorInput> {
    match fs::symlink_metadata(path) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error.into()),
        Ok(metadata) if metadata.is_dir() && !metadata.file_type().is_symlink() => {}
        Ok(_) => {
            return Err(failure(
                "Definition command capture directory is redirected; retaining it",
            ));
        }
    }
    let mut files = Vec::new();
    let mut xdg = None;
    for entry in fs::read_dir(path).map_err(ErrorInput::from)? {
        let entry = entry.map_err(ErrorInput::from)?;
        let kind = entry.file_type().map_err(ErrorInput::from)?;
        if entry.file_name() == "xdg" && kind.is_dir() {
            super::super::super::definition_validation::regular_tree(
                &entry.path(),
                path,
                &mut Vec::new(),
            )?;
            xdg = Some(entry.path());
            continue;
        }
        if !kind.is_file()
            || !matches!(
                entry.file_name().to_str(),
                Some("stdin" | "stdout" | "stderr")
            )
        {
            return Err(failure(
                "Definition captures contain unknown material; retaining the owner for inspection",
            ));
        }
        files.push(entry.path());
    }
    if let Some(path) = xdg {
        fs::remove_dir_all(path).map_err(ErrorInput::from)?;
    }
    for path in files {
        fs::remove_file(path).map_err(ErrorInput::from)?;
    }
    fs::remove_dir(path).map_err(ErrorInput::from)?;
    if fs::symlink_metadata(path).is_ok() {
        return Err(failure("Definition capture cleanup remains incomplete"));
    }
    Ok(())
}

fn retained(execution: &Execution, message: &str) -> ErrorInput {
    retained_cause(execution, failure(message))
}

fn retained_cause(execution: &Execution, error: ErrorInput) -> ErrorInput {
    let mut error = ErrorScope::named("errorHandlingFailed").capture(error);
    error.context["ownerRecord"] = serde_json::json!(execution.scope.record);
    error.context["retryable"] = serde_json::json!(true);
    error.into()
}
