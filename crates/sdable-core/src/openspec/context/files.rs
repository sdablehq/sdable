use super::{ContextDiagnostic, diagnostic, path_diagnostic};
use std::{
    fs,
    path::{Component, Path, PathBuf},
};

pub(super) fn contained_directory(
    root: &Path,
    directory: &Path,
    code: &str,
) -> Result<PathBuf, ContextDiagnostic> {
    let canonical_root = root
        .canonicalize()
        .map_err(|error| path_diagnostic(code, error.to_string(), root.to_path_buf()))?;
    let (walk_root, relative) = if let Ok(relative) = directory.strip_prefix(root) {
        (root.to_path_buf(), relative.to_path_buf())
    } else {
        let relative = directory.strip_prefix(&canonical_root).map_err(|_| {
            diagnostic(
                code,
                format!("directory is not contained: {}", directory.display()),
            )
        })?;
        (canonical_root.clone(), relative.to_path_buf())
    };
    if relative.is_absolute()
        || relative
            .components()
            .any(|component| !matches!(component, Component::Normal(_)))
    {
        return Err(diagnostic(
            code,
            format!("directory path is invalid: {}", directory.display()),
        ));
    }
    let mut current = walk_root;
    for component in relative.components() {
        let Component::Normal(part) = component else {
            return Err(diagnostic(code, "invalid contained directory"));
        };
        current.push(part);
        let metadata = fs::symlink_metadata(&current)
            .map_err(|error| path_diagnostic(code, error.to_string(), current.clone()))?;
        if metadata.file_type().is_symlink() || !metadata.is_dir() {
            return Err(path_diagnostic(
                code,
                "Context governance directory must be regular",
                current,
            ));
        }
    }
    let canonical = directory
        .canonicalize()
        .map_err(|error| path_diagnostic(code, error.to_string(), directory.to_path_buf()))?;
    if !canonical.starts_with(&canonical_root) {
        return Err(path_diagnostic(
            code,
            "Context governance directory escapes its owner",
            canonical,
        ));
    }
    Ok(canonical)
}

pub(super) fn optional_project_file(
    root: &Path,
    relative: &Path,
) -> Result<Option<PathBuf>, ContextDiagnostic> {
    let code = "contextMapUnsafePath";
    if relative.is_absolute()
        || relative
            .components()
            .any(|component| !matches!(component, Component::Normal(_)))
    {
        return Err(diagnostic(
            code,
            format!(
                "path must be relative and contained: {}",
                relative.display()
            ),
        ));
    }
    let canonical_root = root
        .canonicalize()
        .map_err(|error| path_diagnostic(code, error.to_string(), root.to_path_buf()))?;
    let mut current = canonical_root.clone();
    let mut components = relative.components().peekable();
    while let Some(component) = components.next() {
        let Component::Normal(part) = component else {
            return Err(diagnostic(code, "invalid contained path"));
        };
        current.push(part);
        let metadata = match fs::symlink_metadata(&current) {
            Ok(metadata) => metadata,
            Err(error)
                if error.kind() == std::io::ErrorKind::NotFound && components.peek().is_none() =>
            {
                return Ok(None);
            }
            Err(error) => return Err(path_diagnostic(code, error.to_string(), current)),
        };
        if metadata.file_type().is_symlink() {
            return Err(path_diagnostic(
                code,
                "symlinked Context governance path is not allowed",
                current,
            ));
        }
    }
    let canonical = current
        .canonicalize()
        .map_err(|error| path_diagnostic(code, error.to_string(), current.clone()))?;
    if !canonical.starts_with(&canonical_root)
        || !fs::metadata(&canonical).is_ok_and(|metadata| metadata.is_file())
    {
        return Err(path_diagnostic(
            code,
            "Context governance path must be a contained regular file",
            canonical,
        ));
    }
    Ok(Some(canonical))
}
