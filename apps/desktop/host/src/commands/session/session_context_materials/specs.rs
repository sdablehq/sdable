use sdable_core::{
    authority::ChangeRecord,
    error::ErrorInput,
    openspec::{CurrentSpecFile, OpenSpecCatalog},
    session::SessionSubject,
    session_context::ContextDocument,
};
use std::{collections::BTreeSet, path::Path};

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
            Ok(vec![read_spec_material(key.clone(), file)?])
        }
        None => Ok(OpenSpecCatalog::read_baseline(source)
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

pub(crate) fn read_change_materials(
    source: &Path,
    change: &ChangeRecord,
) -> Result<Vec<ContextDocument>, ErrorInput> {
    let keys: BTreeSet<_> = change
        .spec_keys
        .iter()
        .cloned()
        .chain(
            change
                .requirements
                .iter()
                .map(|requirement| format!("{}/spec", requirement.spec)),
        )
        .collect();
    let mut materials = Vec::new();
    for key in keys {
        if let Some(file) =
            OpenSpecCatalog::find_document(source, &key).map_err(ErrorInput::source)?
        {
            materials.push(read_spec_material(key, file)?);
        }
    }
    Ok(materials)
}

fn read_spec_material(key: String, file: CurrentSpecFile) -> Result<ContextDocument, ErrorInput> {
    Ok(ContextDocument {
        kind: "spec".into(),
        key,
        path: file.path.to_string_lossy().into_owned(),
        content: file.read_source().map_err(ErrorInput::source)?,
    })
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

    #[test]
    fn change_materials_read_only_linked_current_documents() {
        let project = tempfile::tempdir().unwrap();
        std::fs::create_dir(project.path().join(".sdable")).unwrap();
        for (capability, content) in [("selected", &b"# Selected"[..]), ("unrelated", &[0xff])] {
            let path = project.path().join("openspec/specs").join(capability);
            std::fs::create_dir_all(&path).unwrap();
            std::fs::write(path.join("spec.md"), content).unwrap();
        }
        let change = serde_json::from_value(serde_json::json!({
            "id": "change:specs",
            "projectId": "project:specs",
            "title": "Selected specs",
            "description": "Read selected material.",
            "stage": "Running",
            "revision": 2,
            "specKeys": ["selected/spec", "new/spec"],
        }))
        .unwrap();

        let materials = read_change_materials(project.path(), &change).unwrap();
        assert_eq!(materials.len(), 1);
        assert_eq!(materials[0].key, "selected/spec");
        assert_eq!(materials[0].content, "# Selected");
    }
}
