use crate::{resource_owner::SettledRunTarget, workspace_tilt::SettledTiltTarget};
use sdable_core::{
    ProjectId,
    authority::AttemptId,
    error::{ErrorInput, ErrorScope},
    managed_storage::{Identity, ManagedJson, WriterLease, read_current_typed as read_current},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeSet,
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
};
mod storage;
pub(crate) use storage::{format_manifest, inspect, prepare_project};
const KIND: &str = "attempt-runtime-removal";
const VERSION: u32 = 1;
const SCOPE: ErrorScope = ErrorScope::named("previewResourceManagementFailed");
pub(crate) type RemovalStore = ManagedJson<AttemptRemovalReceipt>;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    content = "settled",
    rename_all = "camelCase",
    deny_unknown_fields
)]
enum OwnerTarget {
    Service(SettledRunTarget),
    Tilt(SettledTiltTarget),
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RetirementTarget {
    source: PathBuf,
    retired: PathBuf,
    owner: OwnerTarget,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct AttemptRemovalReceipt {
    pub(crate) project_id: ProjectId,
    pub(crate) attempt_id: AttemptId,
    targets: Vec<RetirementTarget>,
}

fn scope_directory(root: &Path, project: &ProjectId, attempt: &AttemptId) -> PathBuf {
    root.join("removals")
        .join(crate::workspace_tilt::attempt_scope(project, attempt))
}
fn receipt_path(root: &Path, project: &ProjectId, attempt: &AttemptId) -> PathBuf {
    scope_directory(root, project, attempt).join("receipt.json")
}
fn identity(project: &ProjectId, attempt: &AttemptId) -> Identity {
    Identity::runtime(
        KIND,
        crate::workspace_tilt::attempt_scope(project, attempt),
        VERSION,
    )
}
fn expected_paths(
    root: &Path,
    project: &ProjectId,
    attempt: &AttemptId,
    owner: &OwnerTarget,
) -> Result<(PathBuf, PathBuf), ErrorInput> {
    let (source, name) = match owner {
        OwnerTarget::Service(target) => {
            target.validate_for(root, project, attempt)?;
            (
                target.scope().run_directory.clone(),
                format!("retired-service-{}", target.scope().service_id),
            )
        }
        OwnerTarget::Tilt(target) => {
            target.validate_for(root, project, attempt)?;
            (target.directory(root), "retired-tilt".to_owned())
        }
    };
    Ok((source, scope_directory(root, project, attempt).join(name)))
}
fn validate(root: &Path, receipt: &AttemptRemovalReceipt) -> Result<(), ErrorInput> {
    if !root.is_absolute()
        || receipt.project_id.as_str().is_empty()
        || receipt.attempt_id.as_str().is_empty()
    {
        return Err("Invalid Attempt removal scope".into());
    }
    let mut sources = BTreeSet::new();
    for target in &receipt.targets {
        let expected = expected_paths(
            root,
            &receipt.project_id,
            &receipt.attempt_id,
            &target.owner,
        )?;
        if (target.source.clone(), target.retired.clone()) != expected
            || !sources.insert(target.source.clone())
        {
            return Err("Attempt removal targets do not match their exact owners".into());
        }
    }
    Ok(())
}
fn validator(
    root: PathBuf,
    project: ProjectId,
    attempt: AttemptId,
) -> impl Fn(&AttemptRemovalReceipt) -> Result<(), ErrorInput> + Send + Sync + 'static {
    move |receipt| {
        if receipt.project_id != project || receipt.attempt_id != attempt {
            return Err("Attempt removal receipt belongs to another scope".into());
        }
        validate(&root, receipt)
    }
}
fn owned<T>(result: Result<T, ErrorInput>) -> Result<T, ErrorInput> {
    result.map_err(|error| SCOPE.capture(error).into())
}
fn directory_exists(path: &Path) -> Result<bool, ErrorInput> {
    match fs::symlink_metadata(path) {
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error.into()),
        Ok(metadata) if metadata.is_dir() && !metadata.file_type().is_symlink() => Ok(true),
        Ok(_) => Err("Attempt removal target is not a regular directory".into()),
    }
}
fn read_receipt(
    root: &Path,
    project: &ProjectId,
    attempt: &AttemptId,
) -> Result<Option<AttemptRemovalReceipt>, ErrorInput> {
    let path = receipt_path(root, project, attempt);
    match fs::symlink_metadata(&path) {
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.into()),
        Ok(metadata) if metadata.is_file() && !metadata.file_type().is_symlink() => {}
        Ok(_) => return Err("Attempt removal receipt is not a regular file".into()),
    }
    read_current(
        &path,
        &identity(project, attempt),
        validator(root.into(), project.clone(), attempt.clone()),
    )
    .map(|snapshot| Some(snapshot.value))
    .map_err(ErrorInput::from)
}

pub(crate) fn load(
    root: &Path,
    project: &ProjectId,
    attempt: &AttemptId,
) -> Result<Option<RemovalStore>, ErrorInput> {
    owned((|| {
        if read_receipt(root, project, attempt)?.is_none() {
            return Ok(None);
        }
        ManagedJson::open_typed(
            receipt_path(root, project, attempt),
            identity(project, attempt),
            validator(root.into(), project.clone(), attempt.clone()),
        )
        .map(Some)
        .map_err(ErrorInput::from)
    })())
}
pub(crate) fn ensure_not_removing(
    root: &Path,
    project: &ProjectId,
    attempt: &AttemptId,
) -> Result<(), ErrorInput> {
    owned((|| match read_receipt(root, project, attempt)? {
        Some(_) => Err(
            "Attempt runtime removal is pending; retry its original Cleanup/Accept operation"
                .into(),
        ),
        None => Ok(()),
    })())
}
pub(crate) fn publish_settled(
    root: &Path,
    project: &ProjectId,
    attempt: &AttemptId,
    services: Vec<SettledRunTarget>,
    tilt: Option<SettledTiltTarget>,
) -> Result<RemovalStore, ErrorInput> {
    owned((|| {
        let registered = crate::resource_owner::scopes_for_attempt(root, project, attempt)?;
        if registered.len() != services.len()
            || registered
                .iter()
                .any(|scope| !services.iter().any(|target| target.scope() == scope))
        {
            return Err("Attempt removal does not include every registered Service owner".into());
        }
        if crate::workspace_tilt::settled_attempt_target(root, project, attempt)? != tilt {
            return Err("Attempt removal does not include its exact settled Tilt owner".into());
        }
        let mut targets = Vec::new();
        for owner in services
            .into_iter()
            .map(OwnerTarget::Service)
            .chain(tilt.into_iter().map(OwnerTarget::Tilt))
        {
            let (source, retired) = expected_paths(root, project, attempt, &owner)?;
            let current = match &owner {
                OwnerTarget::Service(target) => {
                    crate::resource_owner::settled_run_target(target.scope())?
                        .map(OwnerTarget::Service)
                }
                OwnerTarget::Tilt(_) => {
                    crate::workspace_tilt::settled_attempt_target(root, project, attempt)?
                        .map(OwnerTarget::Tilt)
                }
            };
            if current.as_ref() != Some(&owner) {
                return Err("Settled owner changed before removal publication".into());
            }
            targets.push(RetirementTarget {
                source,
                retired,
                owner,
            });
        }
        let receipt = AttemptRemovalReceipt {
            project_id: project.clone(),
            attempt_id: attempt.clone(),
            targets,
        };
        validate(root, &receipt)?;
        ManagedJson::create_typed(
            receipt_path(root, project, attempt),
            identity(project, attempt),
            receipt,
            validator(root.into(), project.clone(), attempt.clone()),
        )
        .map_err(ErrorInput::from)
    })())
}
fn store_root(store: &RemovalStore) -> Result<&Path, ErrorInput> {
    store
        .path()
        .parent()
        .and_then(Path::parent)
        .and_then(Path::parent)
        .ok_or_else(|| "Invalid Attempt removal store path".into())
}
fn sync_directory(path: &Path) -> Result<(), ErrorInput> {
    fs::File::open(path)
        .and_then(|file| file.sync_all())
        .map_err(ErrorInput::from)
}
fn retire(target: &RetirementTarget) -> Result<(), ErrorInput> {
    match (
        directory_exists(&target.source)?,
        directory_exists(&target.retired)?,
    ) {
        (true, true) => {
            Err("Attempt retirement has conflicting source and retired identities".into())
        }
        (true, false) => {
            fs::rename(&target.source, &target.retired).map_err(ErrorInput::from)?;
            sync_directory(target.source.parent().ok_or("Invalid source parent")?)?;
            sync_directory(target.retired.parent().ok_or("Invalid retired parent")?)
        }
        (false, _) => Ok(()),
    }
}
pub(crate) fn retire_and_remove_targets(store: &RemovalStore) -> Result<(), ErrorInput> {
    owned((|| {
        let receipt = store.verified_snapshot().map_err(ErrorInput::from)?.value;
        validate(store_root(store)?, &receipt)?;
        for target in &receipt.targets {
            retire(target)?;
            if directory_exists(&target.retired)? {
                fs::remove_dir_all(&target.retired).map_err(ErrorInput::from)?;
                sync_directory(target.retired.parent().ok_or("Invalid retired parent")?)?;
            }
        }
        Ok(())
    })())
}
fn transient_files(directory: &Path, allow_receipt: bool) -> Result<Vec<PathBuf>, ErrorInput> {
    let mut files = Vec::new();
    for entry in fs::read_dir(directory).map_err(ErrorInput::from)? {
        let entry = entry.map_err(ErrorInput::from)?;
        let name = entry.file_name();
        let name = name.to_str().ok_or("Unknown Attempt removal material")?;
        let temporary = name
            .strip_prefix("receipt.json.")
            .and_then(|name| name.strip_suffix(".tmp"))
            .is_some_and(|revision| {
                revision.len() == 48 && revision.bytes().all(|byte| byte.is_ascii_hexdigit())
            });
        if (name == "receipt.json" && allow_receipt) || name == "receipt.json.lock" || temporary {
            let metadata = entry.file_type().map_err(ErrorInput::from)?;
            if !metadata.is_file() || metadata.is_symlink() {
                return Err("Attempt removal staging material is not a regular file".into());
            }
            if name != "receipt.json" {
                files.push(entry.path());
            }
        } else {
            return Err("Unknown material remains in the exact Attempt removal scope".into());
        }
    }
    Ok(files)
}

pub(crate) fn finish(store: RemovalStore) -> Result<(), ErrorInput> {
    owned((|| {
        let receipt = store.verified_snapshot().map_err(ErrorInput::from)?.value;
        let root = store_root(&store)?.to_owned();
        validate(&root, &receipt)?;
        for target in &receipt.targets {
            if directory_exists(&target.source)? || directory_exists(&target.retired)? {
                return Err("Attempt removal still has private target material".into());
            }
        }
        let parent = store.path().parent().ok_or("Invalid receipt parent")?;
        transient_files(parent, true)?;
        fs::remove_file(store.path()).map_err(ErrorInput::from)?;
        sync_directory(parent)?;
        drop(store);
        finish_empty_scope(&root, &receipt.project_id, &receipt.attempt_id)
    })())
}

pub(crate) fn finish_empty_scope(
    root: &Path,
    project: &ProjectId,
    attempt: &AttemptId,
) -> Result<(), ErrorInput> {
    owned((|| {
        let directory = scope_directory(root, project, attempt);
        if !directory_exists(&directory)? {
            return Ok(());
        }
        let path = directory.join("receipt.json");
        let lease = WriterLease::try_acquire(&path).map_err(ErrorInput::from)?;
        let files = transient_files(&directory, false)?;
        drop(lease);
        for file in files {
            fs::remove_file(file).map_err(ErrorInput::from)?;
        }
        sync_directory(&directory)?;
        fs::remove_dir(&directory).map_err(ErrorInput::from)?;
        sync_directory(directory.parent().ok_or("Invalid removal scope parent")?)
    })())
}

#[cfg(test)]
mod tests;
