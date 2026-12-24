use super::super::{
    definition_materials, definition_revision::definition_projection_target as target,
};
use sdable_core::{
    authority::{ChangeRecord, definition_revision::DefinitionRevisionProposal},
    error::ErrorInput,
};
use std::{fs, io::Write, path::Path};

#[cfg(test)]
pub(crate) fn project_fixed_documents(
    git: &crate::git::GitSession,
    workspace: &Path,
    change: &ChangeRecord,
    proposal: &DefinitionRevisionProposal,
) -> Result<(), ErrorInput> {
    project_scoped_documents(git, workspace, change, proposal, None)
}

pub(crate) fn project_scoped_documents(
    git: &crate::git::GitSession,
    workspace: &Path,
    change: &ChangeRecord,
    proposal: &DefinitionRevisionProposal,
    external_files: Option<&[Vec<String>]>,
) -> Result<(), ErrorInput> {
    project_with_steps(
        git,
        workspace,
        change,
        proposal,
        &definition_materials::DirectSteps,
        external_files,
    )
}

fn sync_directory(path: &Path) -> Result<(), ErrorInput> {
    native_filesystem::sync_directory(path)?;
    Ok(())
}

fn parent_path(path: &Path) -> Result<&Path, ErrorInput> {
    path.parent()
        .ok_or_else(|| "Definition target has no parent".into())
}

fn inspect_path(path: &Path, directory: bool) -> Result<bool, ErrorInput> {
    match fs::symlink_metadata(path) {
        Ok(info) if (directory && info.is_dir()) || (!directory && info.is_file()) => Ok(true),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error.into()),
        Ok(_) => Err(ErrorInput::message(format!(
            "Definition target changed type: {}",
            path.display()
        ))),
    }
}

fn prepare_parent(workspace: &Path, path: &Path, create: bool) -> Result<bool, ErrorInput> {
    let relative = path.strip_prefix(workspace).map_err(ErrorInput::source)?;
    let mut directory = workspace.to_owned();
    for part in relative.components() {
        if !matches!(part, std::path::Component::Normal(_)) {
            return Err("Invalid Definition target path".into());
        }
        directory.push(part);
        if !inspect_path(&directory, true)? {
            if !create {
                return Ok(false);
            }
            fs::create_dir(&directory)?;
            sync_directory(parent_path(&directory)?)?;
        }
    }
    Ok(true)
}

fn current_digest(workspace: &Path, path: &Path) -> Result<Option<String>, ErrorInput> {
    if !prepare_parent(workspace, parent_path(path)?, false)? || !inspect_path(path, false)? {
        return Ok(None);
    }
    Ok(Some(target::digest(fs::read(path)?)))
}

fn require_basis(
    path: &Path,
    actual: Option<&String>,
    original: Option<&String>,
) -> Result<(), ErrorInput> {
    if actual != original {
        return Err(ErrorInput::message(format!(
            "Definition projection target changed outside the approved projection: {}",
            path.display()
        )));
    }
    Ok(())
}

fn staged_path(path: &Path, expected: &str) -> Result<std::path::PathBuf, ErrorInput> {
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or("Invalid Definition target name")?;
    let digest = expected
        .strip_prefix("sha256:")
        .ok_or("Invalid Definition target digest")?;
    Ok(parent_path(path)?.join(format!(".sdable-definition-{name}-{digest}.tmp")))
}

pub(super) fn publish(
    workspace: &Path,
    path: &Path,
    contents: &str,
    original: Option<&String>,
    expected: &String,
) -> Result<(), ErrorInput> {
    let observed = current_digest(workspace, path)?;
    let parent = parent_path(path)?;
    let staged = staged_path(path, expected)?;
    if prepare_parent(workspace, parent, false)? && inspect_path(&staged, false)? {
        fs::remove_file(&staged)?;
        sync_directory(parent)?;
    }
    if observed.as_ref() == Some(expected) {
        return Ok(());
    }
    if !(observed.is_none()
        && path
            .file_name()
            .is_some_and(|name| name == "spec.md" || name == "context.yaml"))
    {
        require_basis(path, observed.as_ref(), original)?;
    }
    prepare_parent(workspace, parent, true)?;
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(&staged)?;
    file.write_all(contents.as_bytes())?;
    file.sync_all()?;
    drop(file);
    let actual = current_digest(workspace, path)?;
    require_basis(path, actual.as_ref(), observed.as_ref())?;
    if actual.is_some() {
        fs::rename(&staged, path)?;
    } else {
        fs::hard_link(&staged, path)?;
        fs::remove_file(&staged)?;
    }
    sync_directory(parent)
}

pub(super) fn publish_context(
    workspace: &Path,
    path: &Path,
    contents: &str,
) -> Result<(), ErrorInput> {
    let expected = target::digest(contents);
    let original = current_digest(workspace, path)?;
    publish(workspace, path, contents, original.as_ref(), &expected)
}

pub(super) fn remove_obsolete(
    workspace: &Path,
    root: &Path,
    path: &Path,
    original: &String,
) -> Result<(), ErrorInput> {
    let actual = current_digest(workspace, path)?;
    if let Some(actual) = actual.as_ref() {
        require_basis(path, Some(actual), Some(original))?;
        fs::remove_file(path)?;
        sync_directory(parent_path(path)?)?;
    }
    let mut directory = parent_path(path)?;
    while directory != root {
        if inspect_path(directory, true)? {
            if fs::read_dir(directory)?.next().is_some() {
                break;
            }
            fs::remove_dir(directory)?;
            sync_directory(parent_path(directory)?)?;
        }
        directory = parent_path(directory)?;
    }
    Ok(())
}

fn project_with_steps(
    git: &crate::git::GitSession,
    workspace: &Path,
    change: &ChangeRecord,
    proposal: &DefinitionRevisionProposal,
    steps: &impl definition_materials::DefinitionSteps,
    external_files: Option<&[Vec<String>]>,
) -> Result<(), ErrorInput> {
    let metadata = proposal
        .projection_metadata
        .as_deref()
        .ok_or("Approved Definition has no validated document metadata")?;
    let documents = proposal
        .documents
        .as_ref()
        .ok_or("Approved projection documents are missing")?;
    let mut contents = target::document_contents(documents, metadata)?;
    let observed = target::observe_targets_in_scope(workspace, change, external_files)?.files;
    let root = workspace.join(target::change_root(workspace, change)?);
    let host_original;
    let preserved_metadata;
    let scoped_original;
    let original = if let Some(original) = proposal.source_document_files.as_ref() {
        if external_files.is_some() {
            let previous = proposal
                .review
                .as_ref()
                .and_then(|review| review.previous_documents.as_ref());
            scoped_original = original
                .iter()
                .filter(|(path, _)| {
                    observed.contains_key(*path)
                        || contents.contains_key(*path)
                        || previous.is_some_and(|documents| {
                            documents.files.iter().any(|file| file.path.trim() == *path)
                        })
                })
                .map(|(path, digest)| (path.clone(), digest.clone()))
                .collect();
            &scoped_original
        } else {
            original
        }
    } else if let Some(review) = proposal.review.as_ref() {
        host_original = match review.previous_documents.as_ref() {
            Some(previous) => {
                let mut files = target::document_contents(previous, "")?
                    .into_iter()
                    .filter(|(path, _)| path != ".openspec.yaml")
                    .map(|(path, content)| (path, target::digest(content)))
                    .collect::<std::collections::BTreeMap<_, _>>();
                if let Some(digest) = observed.get(".openspec.yaml") {
                    let existing = fs::read_to_string(root.join(".openspec.yaml"))?;
                    if target::digest(&existing) != *digest {
                        return Err(
                            "Definition workspace metadata changed during consumption".into()
                        );
                    }
                    preserved_metadata =
                        super::super::definition_materialization::metadata_with_skip_specs(
                            &existing,
                            documents.specs.is_empty()
                                && documents.file_spec_documents().is_empty(),
                        );
                    contents.insert(".openspec.yaml".into(), &preserved_metadata);
                    files.insert(".openspec.yaml".into(), digest.clone());
                }
                files
            }
            None => Default::default(),
        };
        &host_original
    } else {
        return Err("Approved Definition has no observed target file basis".into());
    };
    let mut expected: std::collections::BTreeMap<String, String> = contents
        .iter()
        .map(|(path, content)| (path.clone(), target::digest(content)))
        .collect();
    let pin = sdable_core::openspec::CHANGE_GOVERNANCE_FILE;
    if let Some(digest) = original.get(pin).or_else(|| observed.get(pin)) {
        expected.insert(pin.to_owned(), digest.clone());
    }
    let external = documents.uses_files();
    target::admit_scoped_projection(
        git,
        workspace,
        change,
        false,
        external,
        contents.keys().chain(original.keys()),
    )?;
    target::check_recovery_files(original, &expected, &observed, external)?;
    for (relative, digest) in original
        .iter()
        .filter(|(path, _)| !expected.contains_key(*path))
    {
        if !target::removable_projection_path(relative, external) {
            return Err("Approved Definition contains an unsupported removal target".into());
        }
        steps.run(relative, || {
            remove_obsolete(workspace, &root, &root.join(relative), digest)
        })?;
    }
    for (relative, contents) in contents {
        steps.run(&relative, || {
            publish(
                workspace,
                &root.join(&relative),
                contents,
                original.get(&relative),
                &expected[&relative],
            )
        })?;
    }
    project_context_declarations(workspace, documents, proposal, steps)?;
    let actual = if external_files.is_some() {
        target::declared_files(&root, expected.keys().map(String::as_str))?
    } else {
        target::source_document_files(workspace, change)?
    };
    if actual != expected {
        return Err("Published Definition projection differs from the approved documents".into());
    }
    Ok(())
}

fn project_context_declarations(
    workspace: &Path,
    documents: &sdable_core::authority::DefinitionDocuments,
    proposal: &DefinitionRevisionProposal,
    steps: &impl definition_materials::DefinitionSteps,
) -> Result<(), ErrorInput> {
    let recorded = proposal.source_context_files.as_ref();
    for context in &documents.contexts {
        let id = super::super::definition_materialization::safe_context(&context.context)?;
        let key = format!("openspec/specs/{id}/context.yaml");
        let path = workspace.join(&key);
        let expected = target::digest(&context.content);
        let original = match recorded.and_then(|files| files.get(&key).cloned()) {
            Some(digest) => Some(digest),
            None => current_digest(workspace, &path)?,
        };
        steps.run(&format!("writeContext:{id}"), || {
            publish(
                workspace,
                &path,
                &context.content,
                original.as_ref(),
                &expected,
            )
        })?;
    }
    Ok(())
}

#[cfg(test)]
mod tests;
