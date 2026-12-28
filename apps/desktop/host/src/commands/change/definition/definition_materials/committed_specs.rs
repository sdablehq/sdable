use crate::commands::definition_revision::definition_projection_target::is_spec_path;
use crate::git::GitSession;
use sdable_core::agent_context::{DeferredMaterialVersion, MaterialSource};
use sdable_core::error::ErrorInput;
#[cfg(test)]
use sdable_core::session_context::ContextDocument;
use sha2::{Digest, Sha256};
use std::path::Path;

pub(crate) fn directory(
    git: &GitSession,
    source: &Path,
    commit: &str,
) -> Result<Vec<(MaterialSource, DeferredMaterialVersion)>, ErrorInput> {
    let mut documents = Vec::new();
    for entry in git
        .read_openspec_tree(source, commit)
        .map_err(ErrorInput::source)?
    {
        if matches!(entry.path.to_str(), Some("openspec" | "openspec/specs"))
            && entry.mode != "040000"
        {
            return Err("Prepared Current Spec root must be a regular directory".into());
        }
        let Ok(relative) = entry.path.strip_prefix("openspec/specs") else {
            continue;
        };
        if !is_spec_path(&Path::new("specs").join(relative)) || entry.kind == "tree" {
            continue;
        }
        let version = if entry.kind == "blob" && matches!(entry.mode.as_str(), "100644" | "100755")
        {
            DeferredMaterialVersion::GitBlob(entry.object)
        } else {
            DeferredMaterialVersion::Opaque(format!(
                "{:x}",
                Sha256::digest(format!(
                    "{}:{}:{}",
                    entry.mode,
                    entry.object,
                    entry.path.display()
                ))
            ))
        };
        documents.push((
            MaterialSource {
                kind: "spec".into(),
                key: relative
                    .with_extension("")
                    .to_str()
                    .ok_or("Prepared Spec key is not UTF-8")?
                    .into(),
                path: format!("git:{commit}:{}", entry.path.display()),
            },
            version,
        ));
    }
    Ok(documents)
}

pub(crate) fn read_key(
    git: &GitSession,
    source: &Path,
    commit: &str,
    key: &str,
) -> Result<String, ErrorInput> {
    let relative = format!("specs/{key}.md");
    if !is_spec_path(Path::new(&relative)) {
        return Err("Prepared Current Spec key is invalid".into());
    }
    let path = format!("openspec/{relative}");
    let mut files = git
        .read_selected_commit_files(source, commit, std::slice::from_ref(&path))
        .map_err(ErrorInput::source)?;
    let bytes = files
        .remove(Path::new(&path))
        .ok_or("Prepared Current Spec is unavailable")?;
    String::from_utf8(bytes).map_err(ErrorInput::source)
}

#[cfg(test)]
pub(crate) fn read(
    git: &GitSession,
    source: &Path,
    commit: &str,
) -> Result<Vec<ContextDocument>, ErrorInput> {
    let mut documents = Vec::new();
    for entry in git
        .read_openspec_tree(source, commit)
        .map_err(ErrorInput::source)?
    {
        let (mode, kind, object) = (
            entry.mode.as_str(),
            entry.kind.as_str(),
            entry.object.as_str(),
        );
        let relative = entry.path.as_path();
        if relative == Path::new("openspec") {
            if mode != "040000" || kind != "tree" {
                return Err(ErrorInput::message(format!(
                    "Definition material directory must be regular and must not follow symlinks: git:{commit}:{}",
                    relative.display()
                )));
            }
            continue;
        }
        let Ok(spec_path) = relative.strip_prefix("openspec/specs") else {
            continue;
        };
        if !spec_path.as_os_str().is_empty()
            && kind != "commit"
            && !is_spec_path(&Path::new("specs").join(spec_path))
        {
            continue;
        }
        match (mode, kind) {
            ("040000", "tree") => continue,
            ("100644" | "100755", "blob") => {}
            ("120000", _) => {
                return Err(ErrorInput::message(format!(
                    "Definition validation does not follow symlinks: git:{commit}:{}",
                    relative.display()
                )));
            }
            _ => return Err("Definition contains a non-regular file".into()),
        }
        if spec_path.as_os_str().is_empty() {
            return Err("Current Spec root must be a regular directory".into());
        }
        let bytes = git.committed_document(source, commit, relative, object).map_err(ErrorInput::source)?;
        let content = String::from_utf8(bytes).map_err(ErrorInput::source)?;
        documents.push((
            relative.to_path_buf(),
            ContextDocument {
                kind: "spec".into(),
                key: spec_path
                    .with_extension("")
                    .to_string_lossy()
                    .replace(std::path::MAIN_SEPARATOR, "/"),
                path: format!("git:{commit}:{}", relative.display()),
                content,
            },
        ));
    }
    documents.sort_by(|left, right| left.0.cmp(&right.0));
    Ok(documents
        .into_iter()
        .map(|(_, document)| document)
        .collect())
}

#[cfg(test)]
#[path = "committed_specs/tests.rs"]
mod tests;
