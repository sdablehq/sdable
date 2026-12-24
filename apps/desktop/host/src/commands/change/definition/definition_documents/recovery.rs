use super::super::{
    definition_materialization::{safe_capability, safe_context},
    definition_revision::definition_projection_target as target,
};
use sdable_core::{authority::ChangeRecord, error::ErrorInput};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs,
    io::Write,
    path::{Path, PathBuf},
};

pub(crate) fn confirmed_files(
    change: &ChangeRecord,
) -> Result<BTreeMap<String, String>, ErrorInput> {
    let Some(documents) = &change.definition_documents else {
        if let Some(scope) = &change.legacy_scope {
            change.verify_legacy_scope().map_err(ErrorInput::source)?;
            if change.definition_fingerprint.as_deref() != Some(scope.fingerprint().as_str()) {
                return Err("Historical definition differs from its confirmed content".into());
            }
        }
        if (change.definition_fingerprint.is_some() && change.legacy_scope.is_none())
            || change
                .requirements
                .iter()
                .any(|r| r.kind == sdable_core::authority::RequirementKind::OpenSpec)
        {
            return Err("Confirmed Definition originals are unavailable".into());
        }
        return Ok(BTreeMap::new());
    };
    if change.definition_fingerprint.as_deref()
        != Some(sdable_core::authority::definition_documents_fingerprint(documents).as_str())
    {
        return Err("Confirmed Definition originals differ from their recorded fingerprint".into());
    }
    if documents.uses_files() {
        let mut files = BTreeMap::new();
        for file in &documents.files {
            let path = file.path.trim();
            if !sdable_core::session::valid_document_file_path(path) {
                return Err(ErrorInput::message(format!(
                    "invalid confirmed Definition file path: {path}"
                )));
            }
            if files
                .insert(path.to_owned(), file.content.clone())
                .is_some()
            {
                return Err("Confirmed Definition contains duplicate file paths".into());
            }
        }
        return Ok(files);
    }
    let mut files = BTreeMap::from([
        ("proposal.md".into(), documents.proposal.clone()),
        ("design.md".into(), documents.design.clone()),
        ("tasks.md".into(), documents.tasks.clone()),
    ]);
    for spec in &documents.specs {
        let capability = safe_capability(&spec.capability)?;
        if files
            .insert(format!("specs/{capability}/spec.md"), spec.content.clone())
            .is_some()
        {
            return Err("Confirmed Definition contains duplicate capability documents".into());
        }
    }
    Ok(files)
}

pub(crate) fn inspect_commit(
    git: &crate::git::GitSession,
    source: &Path,
    commit: &str,
    change: &ChangeRecord,
) -> Result<(), ErrorInput> {
    let expected = confirmed_files(change)?;
    if expected.is_empty() {
        return Ok(());
    }
    let root = target::relative_change_root(change)?;
    let committed = git
        .read_commit_files(source, commit, &root)
        .map_err(ErrorInput::source)?;
    for (path, bytes) in committed {
        let relative = path.strip_prefix(&root).map_err(ErrorInput::source)?;
        let key = relative
            .to_string_lossy()
            .replace(std::path::MAIN_SEPARATOR, "/");
        if let Some(original) = expected.get(&key) {
            if bytes != original.as_bytes() {
                return Err(conflict(&path));
            }
        } else if target::is_spec_path(relative) {
            return Err(conflict(&path));
        } else if relative == Path::new(sdable_core::openspec::CHANGE_GOVERNANCE_FILE) {
            continue;
        }
    }
    Ok(())
}

fn conflict(path: &Path) -> ErrorInput {
    ErrorInput::message(format!(
        "Recovery would replace different confirmed-plan material at {}; preserve it and resolve the conflict",
        path.display()
    ))
}

fn validate_files(
    workspace: &Path,
    change: &ChangeRecord,
    expected: &BTreeMap<String, String>,
    require_complete: bool,
) -> Result<(), ErrorInput> {
    let actual = target::source_document_files(workspace, change)?;
    for (relative, digest) in &actual {
        match expected.get(relative) {
            Some(content) if digest != &format!("sha256:{:x}", Sha256::digest(content)) => {
                return Err(conflict(Path::new(relative)));
            }
            None if Path::new(relative).starts_with("specs")
                || relative == sdable_core::openspec::CHANGE_GOVERNANCE_FILE =>
            {
                return Err(conflict(Path::new(relative)));
            }
            _ => {}
        }
    }
    if require_complete
        && expected
            .keys()
            .any(|relative| !actual.contains_key(relative))
    {
        return Err("Restored Definition files are incomplete".into());
    }
    Ok(())
}

fn prepare_parent(workspace: &Path, relative: &Path) -> Result<PathBuf, ErrorInput> {
    let mut parent = workspace.to_path_buf();
    for component in relative
        .parent()
        .ok_or("Definition file has no parent")?
        .components()
    {
        if !matches!(component, std::path::Component::Normal(_)) {
            return Err("Definition restoration path is not relative".into());
        }
        parent.push(component);
        match fs::symlink_metadata(&parent) {
            Ok(metadata) if metadata.is_dir() && !metadata.is_symlink() => {}
            Ok(_) => return Err(conflict(&parent)),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                fs::create_dir(&parent).map_err(ErrorInput::from)?;
            }
            Err(error) => return Err(error.into()),
        }
    }
    Ok(parent)
}

pub(crate) fn restore(
    git: &crate::git::GitSession,
    workspace: &Path,
    change: &ChangeRecord,
) -> Result<(), ErrorInput> {
    let mut expected = confirmed_files(change)?;
    if expected.is_empty() {
        return Ok(());
    }
    target::admit_scoped_projection(
        git,
        workspace,
        change,
        false,
        target::external_documents(change),
        expected.keys(),
    )?;
    let root = target::change_root(workspace, change)?;
    let pin = sdable_core::openspec::CHANGE_GOVERNANCE_FILE;
    let pin_path = workspace.join(&root).join(pin);
    if pin_path.is_file() {
        expected.insert(
            pin.to_owned(),
            fs::read_to_string(pin_path).map_err(ErrorInput::from)?,
        );
    }
    validate_files(workspace, change, &expected, false)?;
    for (relative, original) in &expected {
        let relative = root.join(relative);
        let destination = workspace.join(&relative);
        match fs::symlink_metadata(&destination) {
            Ok(metadata) if metadata.is_file() && !metadata.is_symlink() => {
                if fs::read(&destination).map_err(ErrorInput::from)? == original.as_bytes() {
                    continue;
                }
                return Err(conflict(&destination));
            }
            Ok(_) => return Err(conflict(&destination)),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }
        let parent = prepare_parent(workspace, &relative)?;
        let mut staged = tempfile::NamedTempFile::new_in(&parent).map_err(ErrorInput::from)?;
        staged
            .write_all(original.as_bytes())
            .map_err(ErrorInput::from)?;
        staged.as_file().sync_all().map_err(ErrorInput::from)?;
        staged
            .persist_noclobber(&destination)
            .map_err(|error| ErrorInput::from(error.error))?;
        fs::File::open(&parent)
            .and_then(|file| file.sync_all())
            .map_err(ErrorInput::from)?;
    }
    restore_contexts(workspace, change)?;
    validate_files(workspace, change, &expected, true)
}

fn restore_contexts(workspace: &Path, change: &ChangeRecord) -> Result<(), ErrorInput> {
    let Some(documents) = change.definition_documents.as_ref() else {
        return Ok(());
    };
    for context in &documents.contexts {
        let id = safe_context(&context.context)?;
        let relative = Path::new("openspec/specs").join(id).join("context.yaml");
        let destination = workspace.join(&relative);
        match fs::symlink_metadata(&destination) {
            Ok(metadata) if metadata.is_file() && !metadata.is_symlink() => {
                if fs::read(&destination).map_err(ErrorInput::from)? == context.content.as_bytes() {
                    continue;
                }
                return Err(conflict(&destination));
            }
            Ok(_) => return Err(conflict(&destination)),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }
        let parent = prepare_parent(workspace, &relative)?;
        let mut staged = tempfile::NamedTempFile::new_in(&parent).map_err(ErrorInput::from)?;
        staged
            .write_all(context.content.as_bytes())
            .map_err(ErrorInput::from)?;
        staged.as_file().sync_all().map_err(ErrorInput::from)?;
        staged
            .persist_noclobber(&destination)
            .map_err(|error| ErrorInput::from(error.error))?;
        fs::File::open(&parent)
            .and_then(|file| file.sync_all())
            .map_err(ErrorInput::from)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests;
