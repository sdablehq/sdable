use sdable_core::{authority::ChangeRecord, error::ErrorInput};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    path::{Component, Path, PathBuf},
};

pub(crate) const MANAGED_FILES: [&str; 2] = [
    ".openspec.yaml",
    sdable_core::openspec::CHANGE_GOVERNANCE_FILE,
];
pub(crate) const BUILTIN_FILES: [&str; 3] = ["proposal.md", "design.md", "tasks.md"];

pub(crate) fn change_root(workspace: &Path, change: &ChangeRecord) -> Result<PathBuf, ErrorInput> {
    let relative = relative_change_root(change)?;
    let mut path = workspace.to_path_buf();
    for part in relative.components() {
        path.push(part);
        match std::fs::symlink_metadata(&path) {
            Ok(metadata) if metadata.is_symlink() || !metadata.is_dir() => {
                return Err(ErrorInput::message(format!(
                    "Definition projection target is not a regular directory: {}",
                    path.display()
                )));
            }
            Ok(_) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => break,
            Err(error) => return Err(error.into()),
        }
    }
    Ok(relative)
}

pub(crate) fn relative_change_root(change: &ChangeRecord) -> Result<PathBuf, ErrorInput> {
    let name = change
        .open_spec_change_name
        .as_deref()
        .ok_or("OpenSpec Change name is unavailable")?;
    if !matches!(
        Path::new(name).components().collect::<Vec<_>>().as_slice(),
        [Component::Normal(_)]
    ) {
        return Err("OpenSpec Change name is not a single path component".into());
    }
    Ok(Path::new("openspec/changes").join(name))
}

#[cfg(test)]
pub(crate) fn admit_projection<'a>(
    git: &crate::git::GitSession,
    workspace: &Path,
    change: &ChangeRecord,
    legacy_creation: bool,
    document_paths: impl Iterator<Item = &'a String>,
) -> Result<(), ErrorInput> {
    admit_scoped_projection(
        git,
        workspace,
        change,
        legacy_creation,
        false,
        document_paths,
    )
}

pub(crate) fn admit_scoped_projection<'a>(
    git: &crate::git::GitSession,
    workspace: &Path,
    change: &ChangeRecord,
    legacy_creation: bool,
    external: bool,
    document_paths: impl Iterator<Item = &'a String>,
) -> Result<(), ErrorInput> {
    git.ensure_workspace_writer_admission(workspace)
        .map_err(ErrorInput::source)?;
    let root = change_root(workspace, change)?;
    let mut files = MANAGED_FILES.to_vec();
    if !external {
        files.extend(BUILTIN_FILES);
    }
    if legacy_creation && !workspace.join(&root).is_dir() {
        files.push("README.md");
    }
    let mut targets = files
        .into_iter()
        .map(|file| root.join(file))
        .collect::<Vec<_>>();
    targets.extend(document_paths.map(|relative| root.join(relative)));
    let specs = (!external).then(|| root.join("specs"));
    let paths = targets
        .iter()
        .chain(specs.iter())
        .map(|path| path.to_str().ok_or("Definition target path is not UTF-8"))
        .collect::<Result<Vec<_>, _>>()?;
    let conflicts = git
        .unmerged_paths(workspace, &paths)
        .map_err(ErrorInput::source)?;
    let conflicts = conflicts
        .into_iter()
        .filter(|path| {
            targets
                .iter()
                .any(|target| path == target || target.starts_with(path))
                || specs.as_ref().is_some_and(|specs| {
                    specs.starts_with(path) || path.strip_prefix(&root).is_ok_and(is_spec_path)
                })
        })
        .collect::<Vec<_>>();
    if !conflicts.is_empty() {
        return Err(ErrorInput::message(format!(
            "Definition projection targets have unresolved Git conflicts: {}",
            conflicts
                .iter()
                .map(|path| path.display().to_string())
                .collect::<Vec<_>>()
                .join(", ")
        )));
    }
    Ok(())
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct ObservedTargets {
    pub directory_exists: bool,
    pub files: BTreeMap<String, String>,
}

pub(crate) fn external_documents(change: &ChangeRecord) -> bool {
    change
        .definition_documents
        .as_ref()
        .is_some_and(|documents| documents.uses_files())
}

pub(crate) fn document_files(root: &Path) -> Result<BTreeMap<String, String>, ErrorInput> {
    fn visit(
        root: &Path,
        directory: &Path,
        files: &mut BTreeMap<String, String>,
    ) -> Result<(), ErrorInput> {
        for entry in std::fs::read_dir(directory)? {
            let entry = entry?;
            if entry.file_name().to_string_lossy().starts_with('.') {
                continue;
            }
            let path = entry.path();
            let kind = entry.file_type()?;
            if kind.is_symlink() {
                return Err(ErrorInput::message(format!(
                    "Definition target must not be a symlink: {}",
                    path.display()
                )));
            }
            if kind.is_dir() {
                visit(root, &path, files)?;
            } else if kind.is_file() {
                let relative = path.strip_prefix(root).map_err(ErrorInput::source)?;
                let key = relative
                    .to_str()
                    .ok_or("Definition file path is not UTF-8")?;
                if key == "README.md" {
                    continue;
                }
                files.insert(
                    key.replace(std::path::MAIN_SEPARATOR, "/"),
                    digest(std::fs::read(&path)?),
                );
            }
        }
        Ok(())
    }
    let mut files = BTreeMap::new();
    if directory_exists_at(root)? {
        visit(root, root, &mut files)?;
    }
    Ok(files)
}

pub(crate) fn observe_targets(
    workspace: &Path,
    change: &ChangeRecord,
) -> Result<ObservedTargets, ErrorInput> {
    observe_targets_in_scope(workspace, change, None)
}

pub(crate) fn observe_targets_in_scope(
    workspace: &Path,
    change: &ChangeRecord,
    external_files: Option<&[Vec<String>]>,
) -> Result<ObservedTargets, ErrorInput> {
    let root = workspace.join(change_root(workspace, change)?);
    let directory_exists = match std::fs::symlink_metadata(&root) {
        Ok(metadata) if metadata.is_dir() => true,
        Ok(_) => {
            return Err(rejection(
                "definition",
                "Definition target is not a regular directory",
            ));
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => false,
        Err(error) => return Err(error.into()),
    };
    let mut files = BTreeMap::new();
    for file in MANAGED_FILES.into_iter().chain(
        external_files
            .is_none()
            .then_some(BUILTIN_FILES)
            .into_iter()
            .flatten(),
    ) {
        collect_file(&root.join(file), &root, &mut files)?;
    }
    if let Some(external_files) = external_files {
        files.extend(declared_files(
            &root,
            external_files.iter().flatten().map(String::as_str),
        )?);
    } else if external_documents(change) {
        files.extend(document_files(&root)?);
    } else {
        files.extend(spec_files(&root)?);
    }
    Ok(ObservedTargets {
        directory_exists,
        files,
    })
}

pub(crate) fn declared_files<'a>(
    root: &Path,
    paths: impl IntoIterator<Item = &'a str>,
) -> Result<BTreeMap<String, String>, ErrorInput> {
    let mut files = BTreeMap::new();
    for relative in paths {
        if !sdable_core::session::valid_document_file_path(relative) {
            return Err("Invalid external Definition target".into());
        }
        if relative == "README.md" {
            continue;
        }
        let path = root.join(relative);
        let mut directory = root.to_path_buf();
        for part in Path::new(relative)
            .parent()
            .into_iter()
            .flat_map(Path::components)
        {
            directory.push(part);
            if !directory_exists_at(&directory)? {
                break;
            }
        }
        collect_file(&path, root, &mut files)?;
    }
    Ok(files)
}

pub(crate) fn external_outputs(
    executor: &dyn sdable_core::command_execution::CommandExecutor,
    workspace: &Path,
    resources: &Path,
    node: Option<&Path>,
    root: &Path,
    artifacts: &[sdable_core::openspec::SchemaArtifact],
) -> Result<Vec<Vec<String>>, ErrorInput> {
    if !directory_exists_at(root)? {
        return Ok(Vec::new());
    }
    sdable_core::openspec::resolve_artifact_outputs(
        executor, workspace, resources, node, root, artifacts,
    )
    .map_err(ErrorInput::source)
}

pub(crate) fn source_document_files(
    workspace: &Path,
    change: &ChangeRecord,
) -> Result<BTreeMap<String, String>, ErrorInput> {
    Ok(observe_targets(workspace, change)?.files)
}

pub(crate) fn observe_context_files(
    workspace: &Path,
) -> Result<BTreeMap<String, String>, ErrorInput> {
    Ok(
        sdable_core::openspec::local_context_document_bytes(workspace)
            .map_err(ErrorInput::source)?
            .into_iter()
            .map(|(path, bytes)| (path, digest(bytes)))
            .collect(),
    )
}

pub(crate) fn is_spec_path(path: &Path) -> bool {
    let components = path.components().collect::<Vec<_>>();
    components.len() >= 3
        && matches!(
            components.first(),
            Some(Component::Normal(first)) if *first == "specs"
        )
        && components[1..components.len() - 1].iter().all(|component| {
            matches!(
                component,
                Component::Normal(name) if !name.to_string_lossy().starts_with('.')
            )
        })
        && matches!(
            components.last(),
            Some(Component::Normal(last)) if *last == "spec.md"
        )
}

pub(crate) fn spec_files(root: &Path) -> Result<BTreeMap<String, String>, ErrorInput> {
    fn visit(
        root: &Path,
        directory: &Path,
        files: &mut BTreeMap<String, String>,
    ) -> Result<(), ErrorInput> {
        for entry in std::fs::read_dir(directory)? {
            let entry = entry?;
            if entry.file_name().to_string_lossy().starts_with('.') {
                continue;
            }
            let path = entry.path();
            let kind = entry.file_type()?;
            if is_spec_path(path.strip_prefix(root).map_err(ErrorInput::source)?) {
                collect_file(&path, root, files)?;
            } else if kind.is_dir() {
                visit(root, &path, files)?;
            }
        }
        Ok(())
    }
    let mut files = BTreeMap::new();
    let specs = root.join("specs");
    if directory_exists_at(&specs)? {
        visit(root, &specs, &mut files)?;
    }
    Ok(files)
}

fn directory_exists_at(path: &Path) -> Result<bool, ErrorInput> {
    match std::fs::symlink_metadata(path) {
        Ok(metadata) if metadata.is_dir() => Ok(true),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error.into()),
        Ok(_) => Err(ErrorInput::message(format!(
            "Definition target is not a regular directory: {}",
            path.display()
        ))),
    }
}

fn collect_file(
    path: &Path,
    root: &Path,
    files: &mut BTreeMap<String, String>,
) -> Result<(), ErrorInput> {
    match std::fs::symlink_metadata(path) {
        Ok(metadata) if metadata.is_file() => {
            let relative = path.strip_prefix(root).map_err(ErrorInput::source)?;
            let key = relative
                .to_str()
                .ok_or("Definition file path is not UTF-8")?;
            files.insert(
                key.replace(std::path::MAIN_SEPARATOR, "/"),
                digest(std::fs::read(path)?),
            );
            Ok(())
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error.into()),
        Ok(_) => Err(ErrorInput::message(format!(
            "Definition target is not a regular file: {}",
            path.display()
        ))),
    }
}

fn rejection(path: &str, message: impl Into<String>) -> ErrorInput {
    let message = message.into();
    crate::agents::tool_rejection_data(
        message.clone(),
        serde_json::json!({"issues":[{"path":path,"message":message}]}),
    )
}

#[cfg(test)]
pub(super) fn check_confirmation(
    workspace: &Path,
    change: &ChangeRecord,
    proposal: &sdable_core::authority::definition_revision::DefinitionRevisionProposal,
) -> Result<(), ErrorInput> {
    let original = proposal.source_document_files.as_ref().ok_or_else(|| rejection(
        "definition", "Historical Definition proposal has no observed target file basis; prepare and submit again",
    ))?;
    let directory_exists = proposal.source_directory_exists
        .or_else(|| (!original.is_empty()).then_some(true))
        .ok_or_else(|| rejection(
            "definition", "Historical Definition proposal has no observed target directory basis; prepare and submit again",
        ))?;
    let current = observe_targets(workspace, change)?;
    if current.directory_exists != directory_exists {
        return Err(rejection(
            "definition",
            "Definition target directory changed after proposal; ask the Agent to submit a fresh proposal",
        ));
    }
    if &current.files != original {
        let path = original
            .keys()
            .chain(current.files.keys())
            .find(|path| original.get(*path) != current.files.get(*path))
            .map(String::as_str)
            .unwrap_or("definition");
        return Err(rejection(
            path,
            format!(
                "Definition projection target changed after proposal: {path}; ask the Agent to submit a fresh proposal"
            ),
        ));
    }
    Ok(())
}

pub(crate) fn digest(bytes: impl AsRef<[u8]>) -> String {
    format!("sha256:{:x}", Sha256::digest(bytes.as_ref()))
}

#[cfg(test)]
pub(crate) fn expected_document_files(
    documents: &sdable_core::authority::DefinitionDocuments,
    metadata: &str,
) -> Result<BTreeMap<String, String>, ErrorInput> {
    Ok(document_contents(documents, metadata)?
        .into_iter()
        .map(|(path, content)| (path, digest(content)))
        .collect())
}

pub(crate) fn document_contents<'a>(
    documents: &'a sdable_core::authority::DefinitionDocuments,
    metadata: &'a str,
) -> Result<BTreeMap<String, &'a str>, ErrorInput> {
    let mut files = BTreeMap::from([(".openspec.yaml".to_owned(), metadata)]);
    if documents.uses_files() {
        for file in &documents.files {
            let path = file.path.trim();
            if !sdable_core::session::valid_document_file_path(path) {
                return Err(ErrorInput::message(format!(
                    "invalid Definition file path: {path}"
                )));
            }
            if files
                .insert(path.to_owned(), file.content.as_str())
                .is_some()
            {
                return Err("Duplicate approved Definition document target".into());
            }
        }
        return Ok(files);
    }
    files.extend([
        ("proposal.md".into(), documents.proposal.as_str()),
        ("design.md".into(), documents.design.as_str()),
        ("tasks.md".into(), documents.tasks.as_str()),
    ]);
    for spec in &documents.specs {
        let capability =
            super::super::definition_materialization::safe_capability(&spec.capability)?;
        if files
            .insert(format!("specs/{capability}/spec.md"), &spec.content)
            .is_some()
        {
            return Err("Duplicate approved Definition document target".into());
        }
    }
    Ok(files)
}

#[cfg(test)]
pub(crate) fn check_recovery(
    workspace: &Path,
    change: &ChangeRecord,
    proposal: &sdable_core::authority::definition_revision::DefinitionRevisionProposal,
) -> Result<(), ErrorInput> {
    let Some(metadata) = proposal.projection_metadata.as_deref() else {
        return Err("Approved Definition has no validated document metadata".into());
    };
    let original = proposal
        .source_document_files
        .as_ref()
        .ok_or("Approved Definition projection has no observed target file basis")?;
    let documents = proposal
        .documents
        .as_ref()
        .ok_or("Approved projection documents are missing")?;
    let expected = expected_document_files(documents, metadata)?;
    let current = source_document_files(workspace, change)?;
    check_recovery_files(original, &expected, &current, documents.uses_files())
}

pub(crate) fn check_recovery_files(
    original: &BTreeMap<String, String>,
    expected: &BTreeMap<String, String>,
    current: &BTreeMap<String, String>,
    external: bool,
) -> Result<(), ErrorInput> {
    for (path, digest) in current {
        if original.get(path) != Some(digest) && expected.get(path) != Some(digest) {
            return Err(ErrorInput::message(format!(
                "Definition projection target changed outside the approved projection: {path}"
            )));
        }
    }
    for path in original.keys() {
        if current.contains_key(path) || is_spec_path(Path::new(path)) {
            continue;
        }
        // An external workflow may approve the removal of an ordinary file.
        if external && !expected.contains_key(path) && removable_projection_path(path, external) {
            continue;
        }
        return Err(ErrorInput::message(format!(
            "Definition projection target was removed outside the approved projection: {path}"
        )));
    }
    Ok(())
}

/// Whether an approved projection may delete this path. Spec deltas are
/// replaceable for every workflow; ordinary files only for external
/// workflows, and never the archive-managed paths.
pub(crate) fn removable_projection_path(path: &str, external: bool) -> bool {
    is_spec_path(Path::new(path))
        || (external
            && sdable_core::session::valid_document_file_path(path)
            && path != "README.md"
            && path != sdable_core::openspec::CHANGE_GOVERNANCE_FILE
            && path != ".openspec.yaml")
}

#[cfg(test)]
#[path = "tests.rs"]
pub(crate) mod tests;

#[cfg(all(test, unix))]
mod nested_archive_tests;
