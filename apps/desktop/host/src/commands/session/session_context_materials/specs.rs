use sdable_core::{
    error::ErrorInput,
    openspec::{CurrentSpecFile, OpenSpecCatalog},
    session::SessionSubject,
    session_context::ContextDocument,
};
use std::path::Path;

pub(in crate::commands) fn require_spec_target(
    source: &Path,
    key: &str,
) -> Result<CurrentSpecFile, ErrorInput> {
    if key.contains('\\') {
        return Err("Invalid Session target Spec key".into());
    }
    let file = OpenSpecCatalog::locate_document(source, key).map_err(ErrorInput::source)?;
    let root = source
        .join("openspec/specs")
        .canonicalize()
        .map_err(ErrorInput::source)?;
    if !file
        .target()
        .canonicalize()
        .map_err(ErrorInput::source)?
        .starts_with(root)
    {
        return Err("Session target Spec is unavailable".into());
    }
    Ok(file)
}

pub(super) fn read_materials(
    source: &Path,
    subject: Option<&SessionSubject>,
) -> Result<Vec<ContextDocument>, ErrorInput> {
    match subject {
        Some(SessionSubject::Spec { key }) => {
            let file = require_spec_target(source, key)?;
            Ok(vec![ContextDocument {
                kind: "spec".into(),
                key: key.clone(),
                path: file.path.to_string_lossy().into_owned(),
                content: file.read_source().map_err(ErrorInput::source)?,
            }])
        }
        None => Ok(OpenSpecCatalog::inventory(source)
            .map_err(ErrorInput::source)?
            .specs
            .into_iter()
            .map(|document| ContextDocument {
                kind: "spec".into(),
                key: document.key,
                path: document.path.to_string_lossy().into_owned(),
                content: document.raw_source,
            })
            .collect()),
        Some(_) => Err("bound Spec is unavailable".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn spec_target_uses_only_the_selected_markdown_path() {
        let project = tempfile::tempdir().unwrap();
        let specs = project.path().join("openspec/specs");
        std::fs::create_dir_all(specs.join("selected")).unwrap();
        std::fs::write(specs.join("selected/spec.md"), b"# Selected").unwrap();
        std::fs::create_dir_all(specs.join("unrelated")).unwrap();
        std::fs::write(specs.join("unrelated/spec.md"), [0xff]).unwrap();
        std::fs::write(specs.join("notes.md"), b"notes").unwrap();
        let subject = SessionSubject::Spec {
            key: "selected/spec".into(),
        };
        let read = || {
            read_materials(project.path(), Some(&subject))
                .unwrap()
                .remove(0)
                .content
        };
        assert_eq!(read(), "# Selected");
        std::fs::write(specs.join("selected/spec.md"), b"# Updated").unwrap();
        assert_eq!(read(), "# Updated");
        std::fs::remove_file(specs.join("selected/spec.md")).unwrap();
        assert!(read_materials(project.path(), Some(&subject)).is_err());
        std::fs::write(specs.join("selected/spec.md"), b"# Restored").unwrap();
        assert_eq!(read(), "# Restored");
        assert!(require_spec_target(project.path(), "notes").is_err());
        assert!(require_spec_target(project.path(), "SELECTED/spec").is_err());
        std::fs::create_dir(specs.join("other")).unwrap();
        std::fs::write(specs.join("other/SPEC.MD"), b"notes").unwrap();
        assert!(require_spec_target(project.path(), "other/spec").is_err());
        #[cfg(unix)]
        {
            let linked = specs.join("linked");
            std::fs::create_dir(&linked).unwrap();
            let source = project.path().join("shared.md");
            std::fs::write(&source, b"# Shared").unwrap();
            std::os::unix::fs::symlink(&source, linked.join("spec.md")).unwrap();
            let document = sdable_core::openspec::OpenSpecCatalog::locate_document(
                project.path(),
                "linked/spec",
            )
            .unwrap();
            assert_eq!(document.read_source().unwrap(), "# Shared");
            assert!(require_spec_target(project.path(), "linked/spec").is_err());
        }
        assert!(require_spec_target(project.path(), "missing/spec").is_err());
        assert!(require_spec_target(project.path(), "../unreadable").is_err());
        assert!(require_spec_target(project.path(), "selected//spec").is_err());
    }
}
