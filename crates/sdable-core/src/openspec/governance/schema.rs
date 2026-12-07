use super::super::{OpenSpecRuntimeError, gateway::OpenSpecGateway};
use super::{GovernanceAssetIdentity, GovernanceModelIdentity, SDABLE_SCHEMA_NAME};
use crate::openspec::context::{
    CONTEXT_GOVERNANCE_MODEL_NAME, CONTEXT_GOVERNANCE_MODEL_VERSION, ContextGovernanceMode,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, HashSet},
    fs,
    path::{Path, PathBuf},
};

const GOVERNANCE_MODEL_FILE: &str = "governance-model.yaml";
const DEVELOPMENT_V1_SCHEMA_DIGEST: &str =
    "sha256:ca1186489e99ab5f039a4970cff0a39802d463399a8a3b95b86f474b6cbe70f7";

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct SchemaWhichOutput {
    pub(super) name: String,
    pub(super) source: String,
    pub(super) path: PathBuf,
}

#[derive(Debug, Deserialize)]
struct SchemaDocumentIdentity {
    name: String,
    version: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SchemaArtifact {
    pub id: String,
    pub generates: String,
    #[serde(default)]
    pub requires: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct SchemaArtifactsDocument {
    #[serde(default)]
    artifacts: Vec<SchemaArtifact>,
}

pub fn read_schema_artifacts(
    schema_path: &Path,
) -> Result<Vec<SchemaArtifact>, OpenSpecRuntimeError> {
    let bytes = read_contained_schema_file(schema_path, "schema.yaml")?;
    let document: SchemaArtifactsDocument = serde_yaml::from_slice(&bytes).map_err(|error| {
        OpenSpecRuntimeError::Governance(format!(
            "OpenSpec schema artifacts are invalid at {}: {error}",
            schema_path.display()
        ))
        .with_cause(crate::error::ErrorInput::source(error))
    })?;
    for artifact in &document.artifacts {
        if artifact.id.trim().is_empty() || artifact.generates.trim().is_empty() {
            return Err(OpenSpecRuntimeError::Governance(format!(
                "OpenSpec schema {} declares an artifact without an id or output path",
                schema_path.display()
            )));
        }
    }
    Ok(document.artifacts)
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct GovernanceModelDocument {
    name: String,
    version: u64,
    compatible_schema: String,
}

pub(super) fn verify_source_and_identity(
    project_root: &Path,
    gateway: &OpenSpecGateway,
    schema: &str,
    which: &SchemaWhichOutput,
) -> Result<GovernanceAssetIdentity, OpenSpecRuntimeError> {
    verify_schema_source(project_root, gateway, schema, which)?;
    schema_identity(&which.path, &which.source, schema)
}

pub(super) fn schema_identity(
    schema_path: &Path,
    source: &str,
    schema: &str,
) -> Result<GovernanceAssetIdentity, OpenSpecRuntimeError> {
    let schema_path = schema_path.canonicalize().map_err(|error| {
        OpenSpecRuntimeError::ReadFailed(format!(
            "OpenSpec schema path is unreadable at {}: {error}",
            schema_path.display()
        ))
        .with_cause(crate::error::ErrorInput::from(error))
    })?;
    if !fs::metadata(&schema_path).is_ok_and(|metadata| metadata.is_dir()) {
        return Err(OpenSpecRuntimeError::ReadFailed(format!(
            "OpenSpec schema root is not a directory: {}",
            schema_path.display()
        )));
    }
    let document_bytes = read_contained_schema_file(&schema_path, "schema.yaml")?;
    let document: SchemaDocumentIdentity =
        serde_yaml::from_slice(&document_bytes).map_err(|error| {
            OpenSpecRuntimeError::Governance(format!(
                "OpenSpec schema identity is invalid at {}: {error}",
                schema_path.display()
            ))
            .with_cause(crate::error::ErrorInput::source(error))
        })?;
    if document.name != schema {
        return Err(OpenSpecRuntimeError::Governance(format!(
            "OpenSpec schema directory {schema} declares name {}",
            document.name
        )));
    }
    if document.version == 0 {
        return Err(OpenSpecRuntimeError::Governance(format!(
            "OpenSpec schema {schema} declares a non-positive version"
        )));
    }
    let schema_digest = digest_schema_tree(&schema_path)?;
    if schema == SDABLE_SCHEMA_NAME && schema_digest == DEVELOPMENT_V1_SCHEMA_DIGEST {
        return Err(OpenSpecRuntimeError::Governance(format!(
            "Development workflow {schema} is unavailable"
        )));
    }
    let model = schema_model(&schema_path, schema)?;
    if schema == SDABLE_SCHEMA_NAME && (document.version != 1 || model.is_none()) {
        return Err(OpenSpecRuntimeError::Governance(format!(
            "Sdable schema {schema} requires schema version 1 and its local governance model"
        )));
    }
    Ok(GovernanceAssetIdentity {
        source: source.into(),
        version: document.version,
        digest: schema_digest,
        model,
    })
}

fn schema_model(
    schema_path: &Path,
    schema: &str,
) -> Result<Option<GovernanceModelIdentity>, OpenSpecRuntimeError> {
    let model_path = schema_path.join(GOVERNANCE_MODEL_FILE);
    match fs::symlink_metadata(&model_path) {
        Ok(_) => {
            let bytes = read_contained_schema_file(&schema_path, GOVERNANCE_MODEL_FILE)?;
            decode_model(&bytes, schema, &model_path).map(Some)
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => {
            return Err(OpenSpecRuntimeError::ReadFailed(error.to_string())
                .with_cause(crate::error::ErrorInput::from(error)));
        }
    }
}

fn decode_model(
    bytes: &[u8],
    schema: &str,
    model_path: &Path,
) -> Result<GovernanceModelIdentity, OpenSpecRuntimeError> {
    let document: GovernanceModelDocument = serde_yaml::from_slice(bytes).map_err(|error| {
        OpenSpecRuntimeError::Governance(format!(
            "Governance model identity is invalid at {}: {error}",
            model_path.display()
        ))
        .with_cause(crate::error::ErrorInput::source(error))
    })?;
    if document.compatible_schema != schema {
        return Err(OpenSpecRuntimeError::Governance(format!(
            "Governance model {} is incompatible with {schema}",
            document.name
        )));
    }
    let supported_model = if schema == SDABLE_SCHEMA_NAME {
        document.version == CONTEXT_GOVERNANCE_MODEL_VERSION
    } else {
        matches!(document.version, 1..=3)
    };
    if document.name != CONTEXT_GOVERNANCE_MODEL_NAME || !supported_model {
        return Err(OpenSpecRuntimeError::Governance(format!(
            "Governance model {}@{} is unavailable for {schema}",
            document.name, document.version
        )));
    }
    Ok(GovernanceModelIdentity {
        name: document.name,
        version: document.version,
        digest: format!("sha256:{:x}", Sha256::digest(bytes)),
    })
}

pub fn project_context_mode(root: &Path) -> Result<ContextGovernanceMode, OpenSpecRuntimeError> {
    let schema = super::project_default_schema(root)?;
    Ok(if schema.as_deref() == Some(SDABLE_SCHEMA_NAME) {
        ContextGovernanceMode::Local
    } else {
        ContextGovernanceMode::Other
    })
}

fn verify_schema_source(
    project_root: &Path,
    gateway: &OpenSpecGateway,
    schema: &str,
    which: &SchemaWhichOutput,
) -> Result<(), OpenSpecRuntimeError> {
    let expected = if schema == super::PURE_OPEN_SPEC_SCHEMA || schema.starts_with("sdable-") {
        "package"
    } else {
        "project"
    };
    if which.source != expected {
        return Err(OpenSpecRuntimeError::Governance(format!(
            "OpenSpec schema {schema} must resolve from {expected}, not {}",
            which.source
        )));
    }
    let expected_root = if expected == "project" {
        project_root.canonicalize().map_err(|error| {
            OpenSpecRuntimeError::ReadFailed(error.to_string())
                .with_cause(crate::error::ErrorInput::from(error))
        })?
    } else {
        let package_root = gateway
            .cli_path()
            .parent()
            .and_then(Path::parent)
            .ok_or_else(|| {
                OpenSpecRuntimeError::Governance("CLI package root is unavailable".into())
            })?;
        let canonical_package = package_root.canonicalize().map_err(|error| {
            OpenSpecRuntimeError::ReadFailed(error.to_string())
                .with_cause(crate::error::ErrorInput::from(error))
        })?;
        let canonical_schemas = package_root
            .join("schemas")
            .canonicalize()
            .map_err(|error| {
                OpenSpecRuntimeError::ReadFailed(error.to_string())
                    .with_cause(crate::error::ErrorInput::from(error))
            })?;
        if !canonical_schemas.starts_with(&canonical_package) {
            return Err(OpenSpecRuntimeError::UnsafeManagedPath(canonical_schemas));
        }
        canonical_schemas
    };
    let actual = which.path.canonicalize().map_err(|error| {
        OpenSpecRuntimeError::ReadFailed(error.to_string())
            .with_cause(crate::error::ErrorInput::from(error))
    })?;
    if !actual.starts_with(&expected_root) {
        return Err(OpenSpecRuntimeError::UnsafeManagedPath(actual));
    }
    Ok(())
}

fn read_contained_schema_file(
    schema_root: &Path,
    name: &str,
) -> Result<Vec<u8>, OpenSpecRuntimeError> {
    let path = read_contained_schema_file_path(schema_root, name)?;
    fs::read(&path).map_err(|error| {
        OpenSpecRuntimeError::ReadFailed(error.to_string())
            .with_cause(crate::error::ErrorInput::from(error))
    })
}

fn read_contained_schema_file_path(
    schema_root: &Path,
    name: &str,
) -> Result<PathBuf, OpenSpecRuntimeError> {
    let logical = schema_root.join(name);
    let canonical = logical.canonicalize().map_err(|error| {
        OpenSpecRuntimeError::ReadFailed(format!(
            "OpenSpec schema file is unreadable at {}: {error}",
            logical.display()
        ))
        .with_cause(crate::error::ErrorInput::from(error))
    })?;
    if !canonical.starts_with(schema_root)
        || !fs::metadata(&canonical).is_ok_and(|metadata| metadata.is_file())
    {
        return Err(OpenSpecRuntimeError::UnsafeManagedPath(canonical));
    }
    Ok(canonical)
}

fn digest_schema_tree(schema_root: &Path) -> Result<String, OpenSpecRuntimeError> {
    let schema_root = schema_root.canonicalize().map_err(|error| {
        OpenSpecRuntimeError::ReadFailed(error.to_string())
            .with_cause(crate::error::ErrorInput::from(error))
    })?;
    let mut files = BTreeMap::<String, PathBuf>::new();
    files.insert(
        "schema.yaml".into(),
        read_contained_schema_file_path(&schema_root, "schema.yaml")?,
    );
    let templates = schema_root.join("templates");
    let canonical_templates = templates.canonicalize().map_err(|error| {
        OpenSpecRuntimeError::ReadFailed(format!(
            "OpenSpec schema templates are unreadable at {}: {error}",
            templates.display()
        ))
        .with_cause(crate::error::ErrorInput::from(error))
    })?;
    if !canonical_templates.starts_with(&schema_root)
        || !fs::metadata(&canonical_templates).is_ok_and(|metadata| metadata.is_dir())
    {
        return Err(OpenSpecRuntimeError::UnsafeManagedPath(canonical_templates));
    }
    collect_template_files(
        &templates,
        &schema_root,
        &canonical_templates,
        &mut HashSet::new(),
        &mut files,
    )?;
    let mut digest = Sha256::new();
    digest.update(b"sdable-openspec-schema-tree-v1\0");
    for (relative, path) in files {
        let bytes = fs::read(&path).map_err(|error| {
            OpenSpecRuntimeError::ReadFailed(error.to_string())
                .with_cause(crate::error::ErrorInput::from(error))
        })?;
        digest.update((relative.len() as u64).to_be_bytes());
        digest.update(relative.as_bytes());
        digest.update((bytes.len() as u64).to_be_bytes());
        digest.update(bytes);
    }
    Ok(format!("sha256:{:x}", digest.finalize()))
}

fn collect_template_files(
    directory: &Path,
    schema_root: &Path,
    canonical_templates: &Path,
    active_directories: &mut HashSet<PathBuf>,
    files: &mut BTreeMap<String, PathBuf>,
) -> Result<(), OpenSpecRuntimeError> {
    let canonical_directory = directory.canonicalize().map_err(|error| {
        OpenSpecRuntimeError::ReadFailed(error.to_string())
            .with_cause(crate::error::ErrorInput::from(error))
    })?;
    if !canonical_directory.starts_with(canonical_templates) {
        return Err(OpenSpecRuntimeError::UnsafeManagedPath(canonical_directory));
    }
    if !active_directories.insert(canonical_directory.clone()) {
        return Err(OpenSpecRuntimeError::ReadFailed(format!(
            "OpenSpec schema template cycle at {}",
            directory.display()
        )));
    }
    for entry in fs::read_dir(directory).map_err(|error| {
        OpenSpecRuntimeError::ReadFailed(error.to_string())
            .with_cause(crate::error::ErrorInput::from(error))
    })? {
        let entry = entry.map_err(|error| {
            OpenSpecRuntimeError::ReadFailed(error.to_string())
                .with_cause(crate::error::ErrorInput::from(error))
        })?;
        let path = entry.path();
        let canonical = path.canonicalize().map_err(|error| {
            OpenSpecRuntimeError::ReadFailed(error.to_string())
                .with_cause(crate::error::ErrorInput::from(error))
        })?;
        if !canonical.starts_with(canonical_templates) {
            return Err(OpenSpecRuntimeError::UnsafeManagedPath(canonical));
        }
        let metadata = fs::metadata(&canonical).map_err(|error| {
            OpenSpecRuntimeError::ReadFailed(error.to_string())
                .with_cause(crate::error::ErrorInput::from(error))
        })?;
        if metadata.is_dir() {
            collect_template_files(
                &path,
                schema_root,
                canonical_templates,
                active_directories,
                files,
            )?;
        } else if metadata.is_file() {
            let relative = path
                .strip_prefix(schema_root)
                .map_err(|error| {
                    OpenSpecRuntimeError::ReadFailed(error.to_string())
                        .with_cause(crate::error::ErrorInput::source(error))
                })?
                .to_str()
                .ok_or_else(|| {
                    OpenSpecRuntimeError::ReadFailed(format!(
                        "OpenSpec schema template path is not UTF-8: {}",
                        path.display()
                    ))
                })?
                .replace(std::path::MAIN_SEPARATOR, "/");
            files.insert(relative, canonical);
        } else {
            return Err(OpenSpecRuntimeError::ReadFailed(format!(
                "Unsupported OpenSpec schema template entry: {}",
                path.display()
            )));
        }
    }
    active_directories.remove(&canonical_directory);
    Ok(())
}

pub fn project_default_schema(project_root: &Path) -> Result<Option<String>, OpenSpecRuntimeError> {
    let path = super::project_config_path(project_root)?;
    match fs::symlink_metadata(&path) {
        Ok(_) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => {
            return Err(OpenSpecRuntimeError::ReadFailed(error.to_string())
                .with_cause(crate::error::ErrorInput::from(error)));
        }
    }
    if !fs::metadata(&path).is_ok_and(|metadata| metadata.is_file()) {
        return Err(OpenSpecRuntimeError::Governance(format!(
            "Project config must be a file at {}",
            path.display()
        )));
    }
    let bytes = fs::read(&path).map_err(|error| {
        OpenSpecRuntimeError::ReadFailed(error.to_string())
            .with_cause(crate::error::ErrorInput::from(error))
    })?;
    parse_project_schema(&bytes, &path)
}

pub fn parse_project_schema(
    bytes: &[u8],
    path: &Path,
) -> Result<Option<String>, OpenSpecRuntimeError> {
    let value = super::parse_yaml_mapping(bytes, path)?;
    value
        .get(serde_yaml::Value::String("schema".into()))
        .map(|value| {
            value.as_str().map(str::to_owned).ok_or_else(|| {
                OpenSpecRuntimeError::Governance(format!(
                    "Project schema must be a string in {}",
                    path.display()
                ))
            })
        })
        .transpose()
}
