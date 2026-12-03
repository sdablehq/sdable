use crate::commands::definition_revision::definition_projection_target::is_spec_path;
use crate::git::GitSession;
use sdable_core::error::ErrorInput;
use sdable_core::session_context::ContextDocument;
use std::path::Path;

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
        let checked = ["openspec/config.yaml", "openspec/schemas", "openspec/specs"]
            .iter()
            .any(|root| relative.starts_with(root));
        if relative == Path::new("openspec") {
            if mode != "040000" || kind != "tree" {
                return Err(ErrorInput::message(format!(
                    "Definition material directory must be regular and must not follow symlinks: git:{commit}:{}",
                    relative.display()
                )));
            }
            continue;
        }
        if !checked {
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
        let Ok(spec_path) = relative.strip_prefix("openspec/specs") else {
            continue;
        };
        if !is_spec_path(&Path::new("specs").join(spec_path)) {
            continue;
        }
        let bytes = git.read_blob(source, object).map_err(ErrorInput::source)?;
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
