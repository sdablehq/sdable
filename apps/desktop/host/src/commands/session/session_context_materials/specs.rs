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
