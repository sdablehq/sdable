use crate::commands::definition_revision::definition_projection_target::is_spec_path;
use crate::git::GitSession;
use sdable_core::agent_context::{DeferredMaterialVersion, MaterialSource};
use sdable_core::error::ErrorInput;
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
