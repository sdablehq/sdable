use super::{
    ContextDiagnostic, contained_directory, diagnostic, optional_project_file, path_diagnostic,
    valid_spec_key,
};
use serde::Deserialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};

#[derive(Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct LocalContext {
    pub name: String,
    pub owns: String,
    pub boundary: String,
    #[serde(default)]
    pub outgoing: Vec<LocalContextEdge>,
}

#[derive(Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct LocalContextEdge {
    pub to: String,
    pub contract: String,
    #[serde(default)]
    pub deferred: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub struct LocalContextMap {
    pub contexts: BTreeMap<String, LocalContext>,
    pub spec_keys: BTreeSet<String>,
}

impl LocalContextMap {
    pub fn from_material(
        declarations: BTreeMap<String, Option<Vec<u8>>>,
        spec_keys: BTreeSet<String>,
    ) -> Result<Self, ContextDiagnostic> {
        let mut contexts = BTreeMap::new();
        for (id, bytes) in declarations {
            if id.contains('/') || !valid_spec_key(&id) {
                return Err(diagnostic(
                    "contextMapInvalid",
                    format!("invalid Context id: {id}"),
                ));
            }
            let path = Path::new("openspec/specs").join(&id).join("context.yaml");
            let bytes = bytes.ok_or_else(|| {
                path_diagnostic("contextMapInvalid", "missing Context declaration", &path)
            })?;
            let mut context: LocalContext = serde_yaml::from_slice(&bytes)
                .map_err(|error| path_diagnostic("contextMapInvalid", error.to_string(), &path))?;
            if [&context.name, &context.owns, &context.boundary]
                .iter()
                .any(|text| text.trim().is_empty())
            {
                return Err(path_diagnostic(
                    "contextMapInvalid",
                    "Context name, owns and boundary must be nonempty",
                    path,
                ));
            }
            context.outgoing.sort_by(|a, b| a.to.cmp(&b.to));
            if let Some(pair) = context
                .outgoing
                .windows(2)
                .find(|pair| pair[0].to == pair[1].to)
            {
                return Err(path_diagnostic(
                    "contextMapInvalid",
                    format!("duplicate relationship {id} -> {}", pair[0].to),
                    path,
                ));
            }
            contexts.insert(id, context);
        }
        for (from, context) in &contexts {
            for edge in &context.outgoing {
                if !contexts.contains_key(&edge.to) {
                    return Err(diagnostic(
                        "contextMapInvalid",
                        format!(
                            "invalid relationship {from} -> {}: missing Context {}; add its declaration",
                            edge.to, edge.to
                        ),
                    ));
                }
                if edge.contract.trim().is_empty() {
                    return Err(diagnostic(
                        "contextMapInvalid",
                        format!(
                            "invalid relationship {from} -> {}: missing contract",
                            edge.to
                        ),
                    ));
                }
            }
        }
        for key in &spec_keys {
            let owner = key.split('/').next().unwrap_or_default();
            if !contexts.contains_key(owner) {
                let path = Path::new("openspec/specs").join(owner).join("context.yaml");
                return Err(path_diagnostic(
                    "contextMapInvalid",
                    format!("Spec {key} has no Context declaration"),
                    path,
                ));
            }
        }
        Ok(Self {
            contexts,
            spec_keys,
        })
    }
}

pub fn read_local_context_map(
    root: &Path,
    keys: BTreeSet<String>,
) -> Result<LocalContextMap, ContextDiagnostic> {
    let specs_path = root.join("openspec/specs");
    // Git omits empty directories when it materializes a fixed commit.
    if keys.is_empty()
        && fs::symlink_metadata(&specs_path)
            .is_err_and(|error| error.kind() == std::io::ErrorKind::NotFound)
    {
        contained_directory(root, &root.join("openspec"), "contextMapUnsafePath")?;
        return LocalContextMap::from_material(BTreeMap::new(), keys);
    }
    let specs = contained_directory(root, &specs_path, "contextMapUnsafePath")?;
    let read_error =
        |error: std::io::Error| path_diagnostic("contextMapReadFailed", error.to_string(), &specs);
    let mut declarations = BTreeMap::new();
    for entry in fs::read_dir(&specs).map_err(read_error)? {
        let entry = entry.map_err(read_error)?;
        let name = entry.file_name();
        let id = name
            .to_str()
            .ok_or_else(|| diagnostic("contextMapInvalid", "invalid UTF-8 Context name"))?;
        if id.starts_with('.') {
            continue;
        }
        let kind = entry.file_type().map_err(read_error)?;
        if kind.is_symlink() {
            return Err(path_diagnostic(
                "contextMapUnsafePath",
                "symlinked Context entry",
                entry.path(),
            ));
        }
        if kind.is_dir() {
            let path = optional_project_file(
                root,
                &Path::new("openspec/specs").join(id).join("context.yaml"),
            )?;
            let bytes = path
                .map(|path| {
                    fs::read(&path).map_err(|error| {
                        path_diagnostic("contextMapReadFailed", error.to_string(), path)
                    })
                })
                .transpose()?;
            declarations.insert(id.to_owned(), bytes);
        }
    }
    LocalContextMap::from_material(declarations, keys)
}

pub fn inspect_local_context_map(
    root: &Path,
) -> Result<LocalContextMap, crate::openspec::OpenSpecRuntimeError> {
    use crate::openspec::{OpenSpecCatalog, OpenSpecRuntimeError};
    let keys = OpenSpecCatalog::list_spec_ids(root).map_err(|error| {
        OpenSpecRuntimeError::ReadFailed(error.to_string())
            .with_cause(crate::error::ErrorInput::source(error))
    })?;
    read_local_context_map(root, keys).map_err(OpenSpecRuntimeError::Context)
}
