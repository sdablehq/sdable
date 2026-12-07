use super::{
    OpenSpecRuntimeError,
    change_name::validate_change_name,
    gateway::{OpenSpecCommand, OpenSpecGateway},
};
use crate::command_execution::CommandExecutor;
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    io::Write,
    path::{Path, PathBuf},
    time::Duration,
};

mod context;
mod schema;
use context::{HistoricalContextPin, read_optional_pin};
pub use context::{
    change_governance_binding_digest, change_model_from_bytes, is_local_context_model,
    read_change_model,
};
use schema::SchemaWhichOutput;
pub use schema::{
    SchemaArtifact, parse_project_schema, project_context_mode, project_default_schema,
    read_schema_artifacts,
};

pub const SDABLE_SCHEMA_NAME: &str = "sdable-schema-v1";
pub const PURE_OPEN_SPEC_SCHEMA: &str = "spec-driven";
pub const CHANGE_GOVERNANCE_FILE: &str = ".sdable-governance.yaml";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GovernanceModelIdentity {
    pub name: String,
    pub version: u64,
    pub digest: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GovernanceAssetIdentity {
    pub source: String,
    pub version: u64,
    pub digest: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model: Option<GovernanceModelIdentity>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SchemaBinding {
    pub schema: String,
    pub identity: GovernanceAssetIdentity,
}

impl SchemaBinding {
    pub fn from_resolution(resolution: &GovernanceResolution) -> Self {
        Self {
            schema: resolution.schema.clone(),
            identity: resolution.identity.clone(),
        }
    }

    pub fn matches(&self, resolution: &GovernanceResolution) -> bool {
        self.schema == resolution.schema && self.identity == resolution.identity
    }

    pub fn supports_contexts(&self) -> bool {
        self.schema == SDABLE_SCHEMA_NAME && is_local_context_model(self.identity.model.as_ref())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GovernanceResolution {
    pub schema: String,
    pub path: PathBuf,
    pub identity: GovernanceAssetIdentity,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<super::OpenSpecValidationIssue>,
}

impl GovernanceResolution {
    pub fn uses_local_context(&self) -> bool {
        self.schema == SDABLE_SCHEMA_NAME && is_local_context_model(self.identity.model.as_ref())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ProjectGovernanceMode {
    Pure,
    Sdable,
    External,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectGovernanceSelection {
    pub schema: String,
    pub mode: ProjectGovernanceMode,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<super::OpenSpecValidationIssue>,
}

#[derive(Debug, Deserialize)]
struct SchemaValidateOutput {
    valid: bool,
    #[serde(default)]
    issues: Vec<super::OpenSpecValidationIssue>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ChangeGovernanceDocument {
    schema: GovernanceSchemaPin,
    #[serde(skip_serializing_if = "Option::is_none")]
    model: Option<GovernanceModelIdentity>,
    #[serde(skip_serializing_if = "Option::is_none")]
    context: Option<HistoricalContextPin>,
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct GovernanceSchemaPin {
    source: String,
    version: u64,
    digest: String,
}

pub fn governance_selection(
    project_root: &Path,
) -> Result<ProjectGovernanceSelection, OpenSpecRuntimeError> {
    let schema =
        project_default_schema(project_root)?.unwrap_or_else(|| PURE_OPEN_SPEC_SCHEMA.into());
    Ok(ProjectGovernanceSelection::new(schema, Vec::new()))
}

impl ProjectGovernanceSelection {
    fn new(schema: String, warnings: Vec<super::OpenSpecValidationIssue>) -> Self {
        let mode = if schema == PURE_OPEN_SPEC_SCHEMA {
            ProjectGovernanceMode::Pure
        } else if schema.starts_with("sdable-") {
            ProjectGovernanceMode::Sdable
        } else {
            ProjectGovernanceMode::External
        };
        Self {
            schema,
            mode,
            warnings,
        }
    }
}

impl From<GovernanceResolution> for ProjectGovernanceSelection {
    fn from(result: GovernanceResolution) -> Self {
        Self::new(result.schema, result.warnings)
    }
}

pub fn select_project_schema(
    executor: &dyn CommandExecutor,
    project_root: &Path,
    resource_dir: &Path,
    selected_node_command: Option<&Path>,
    schema: &str,
) -> Result<GovernanceResolution, OpenSpecRuntimeError> {
    let gateway = OpenSpecGateway::for_resource(resource_dir, selected_node_command)?;
    select_project_schema_with_gateway(executor, project_root, &gateway, schema)
}

pub(super) fn select_project_schema_with_gateway(
    executor: &dyn CommandExecutor,
    project_root: &Path,
    gateway: &OpenSpecGateway,
    schema: &str,
) -> Result<GovernanceResolution, OpenSpecRuntimeError> {
    let resolution = resolve_schema_with_gateway(executor, project_root, gateway, schema)?;
    if resolution.uses_local_context() {
        super::context::inspect_local_context_map(project_root)?;
    }
    write_project_schema(project_root, schema)?;
    if project_default_schema(project_root)?.as_deref() != Some(schema) {
        return Err(OpenSpecRuntimeError::Governance(format!(
            "Project config did not retain schema {schema}"
        )));
    }
    Ok(resolution)
}

pub fn resolve_schema(
    executor: &dyn CommandExecutor,
    project_root: &Path,
    resource_dir: &Path,
    selected_node_command: Option<&Path>,
    schema: &str,
) -> Result<GovernanceResolution, OpenSpecRuntimeError> {
    let gateway = OpenSpecGateway::for_resource(resource_dir, selected_node_command)?;
    resolve_schema_with_gateway(executor, project_root, &gateway, schema)
}

pub(super) fn resolve_schema_with_gateway(
    executor: &dyn CommandExecutor,
    project_root: &Path,
    gateway: &OpenSpecGateway,
    schema: &str,
) -> Result<GovernanceResolution, OpenSpecRuntimeError> {
    if !valid_schema_name(schema) {
        return Err(OpenSpecRuntimeError::Governance(format!(
            "invalid OpenSpec schema name: {schema}"
        )));
    }
    require_available_workflow(schema)?;
    let which = execute_schema_json(
        executor,
        project_root,
        gateway,
        OpenSpecCommand::SchemaWhich { name: schema },
        "schema which",
    )?;
    let which: SchemaWhichOutput = serde_json::from_value(which).map_err(|error| {
        OpenSpecRuntimeError::Governance(format!(
            "OpenSpec schema which returned an unsupported shape: {error}"
        ))
        .with_cause(crate::error::ErrorInput::source(error))
    })?;
    if which.name != schema {
        return Err(OpenSpecRuntimeError::Governance(format!(
            "OpenSpec schema {schema} resolved as {}",
            which.name,
        )));
    }
    let validate = execute_schema_json(
        executor,
        project_root,
        gateway,
        OpenSpecCommand::SchemaValidate { name: schema },
        "schema validate",
    )?;
    let validate: SchemaValidateOutput = serde_json::from_value(validate).map_err(|error| {
        OpenSpecRuntimeError::Governance(format!(
            "OpenSpec schema validate returned an unsupported shape: {error}"
        ))
        .with_cause(crate::error::ErrorInput::source(error))
    })?;
    if !validate.valid {
        return Err(OpenSpecRuntimeError::CommandFailed {
            detail: format!("OpenSpec schema {schema} failed validation"),
            issues: validate
                .issues
                .iter()
                .map(|issue| serde_json::json!(issue))
                .collect(),
        });
    }
    let identity = schema::verify_source_and_identity(project_root, gateway, schema, &which)?;
    Ok(GovernanceResolution {
        schema: schema.into(),
        path: which.path,
        identity,
        warnings: validate
            .issues
            .into_iter()
            .filter(|issue| issue.level == "warning")
            .collect(),
    })
}

/// Read the schema a Change was created with. A Change keeps that fixed
/// identity even after the Project selects another workflow.
pub fn read_change_schema(
    project_root: &Path,
    change_name: &str,
) -> Result<String, OpenSpecRuntimeError> {
    let change_name = validate_change_name(change_name)?;
    let change_root = project_root.join("openspec/changes").join(&change_name);
    ensure_contained_project_directory(project_root, &change_root, &change_name)?;
    let metadata = read_change_metadata(&change_root, &change_name)?;
    metadata
        .get(serde_yaml::Value::String("schema".into()))
        .and_then(serde_yaml::Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| {
            OpenSpecRuntimeError::Governance(format!(
                "Change {change_name} has no native schema metadata"
            ))
        })
}

pub(super) fn bind_change_governance(
    project_root: &Path,
    change_name: &str,
    resolution: &GovernanceResolution,
) -> Result<(), OpenSpecRuntimeError> {
    let change_name = validate_change_name(change_name)?;
    let change_root = project_root.join("openspec/changes").join(&change_name);
    ensure_contained_project_directory(project_root, &change_root, &change_name)?;
    let metadata = read_change_metadata(&change_root, &change_name)?;
    let native_schema = metadata
        .get(serde_yaml::Value::String("schema".into()))
        .and_then(serde_yaml::Value::as_str)
        .ok_or_else(|| {
            OpenSpecRuntimeError::Governance(format!(
                "Change {change_name} has no native schema metadata"
            ))
        })?;
    if native_schema != resolution.schema {
        return Err(OpenSpecRuntimeError::Governance(format!(
            "Change {change_name} native schema {native_schema} does not match resolved schema {}",
            resolution.schema
        )));
    }
    let pin_path = change_root.join(CHANGE_GOVERNANCE_FILE);
    if governance_pin_state(&pin_path, &change_name)? {
        return Err(OpenSpecRuntimeError::Governance(format!(
            "Change {change_name} already has a governance binding"
        )));
    }
    atomic_create(
        &pin_path,
        governance_pin_yaml(&resolution.identity)?.as_bytes(),
    )
}

pub fn formal_package_pin(resources: &Path) -> Result<String, OpenSpecRuntimeError> {
    let package = resources.join("openspec/package");
    let schema = package.join("schemas").join(SDABLE_SCHEMA_NAME);
    let canonical = schema.canonicalize().map_err(|error| {
        OpenSpecRuntimeError::ReadFailed(format!("Cannot read {}: {error}", schema.display()))
            .with_cause(crate::error::ErrorInput::from(error))
    })?;
    if !canonical.starts_with(
        resources
            .canonicalize()
            .map_err(|error| {
                OpenSpecRuntimeError::ReadFailed(error.to_string())
                    .with_cause(crate::error::ErrorInput::from(error))
            })?
            .join("openspec/package/schemas"),
    ) {
        return Err(OpenSpecRuntimeError::UnsafeManagedPath(canonical));
    }
    governance_pin_yaml(&schema::schema_identity(
        &canonical,
        "package",
        SDABLE_SCHEMA_NAME,
    )?)
}

pub fn governance_pin_yaml(
    identity: &GovernanceAssetIdentity,
) -> Result<String, OpenSpecRuntimeError> {
    let document = ChangeGovernanceDocument {
        schema: GovernanceSchemaPin {
            source: identity.source.clone(),
            version: identity.version,
            digest: identity.digest.clone(),
        },
        model: identity.model.clone(),
        context: None,
    };
    serde_yaml::to_string(&document).map_err(|error| {
        OpenSpecRuntimeError::Governance(format!(
            "could not serialize Change governance pin: {error}"
        ))
        .with_cause(crate::error::ErrorInput::source(error))
    })
}

pub fn verify_change_governance(
    executor: &dyn CommandExecutor,
    project_root: &Path,
    resource_dir: &Path,
    selected_node_command: Option<&Path>,
    change_name: &str,
) -> Result<GovernanceResolution, OpenSpecRuntimeError> {
    let change_name = validate_change_name(change_name)?;
    let gateway = OpenSpecGateway::for_resource(resource_dir, selected_node_command)?;
    verify_change_governance_with_gateway(executor, project_root, &gateway, &change_name)
}

pub(super) fn verify_change_governance_with_gateway(
    executor: &dyn CommandExecutor,
    project_root: &Path,
    gateway: &OpenSpecGateway,
    change_name: &str,
) -> Result<GovernanceResolution, OpenSpecRuntimeError> {
    let change_name = validate_change_name(change_name)?;
    let change_root = project_root.join("openspec/changes").join(&change_name);
    verify_change_governance_at_with_gateway(
        executor,
        project_root,
        gateway,
        &change_root,
        &change_name,
    )
}

pub(super) fn verify_change_governance_at_with_gateway(
    executor: &dyn CommandExecutor,
    project_root: &Path,
    gateway: &OpenSpecGateway,
    change_root: &Path,
    change_name: &str,
) -> Result<GovernanceResolution, OpenSpecRuntimeError> {
    ensure_contained_project_directory(project_root, change_root, change_name)?;
    let metadata = read_change_metadata(change_root, change_name)?;
    let schema = metadata
        .get(serde_yaml::Value::String("schema".into()))
        .and_then(serde_yaml::Value::as_str)
        .ok_or_else(|| {
            OpenSpecRuntimeError::Governance(format!(
                "Change {change_name} has no native schema metadata"
            ))
        })?
        .to_owned();
    let pin = read_optional_pin(change_root)?.ok_or_else(|| {
        OpenSpecRuntimeError::Governance(format!(
            "Change {change_name} requires an explicit governance binding"
        ))
    })?;
    let resolution = resolve_schema_with_gateway(executor, project_root, gateway, &schema)?;
    if pin.context.is_some()
        || pin.schema.source != resolution.identity.source
        || pin.schema.version != resolution.identity.version
        || pin.schema.digest != resolution.identity.digest
        || pin.model != resolution.identity.model
    {
        return Err(OpenSpecRuntimeError::Governance(format!(
            "Change {change_name} governance identity no longer matches its schema"
        )));
    }
    Ok(resolution)
}

fn governance_pin_state(pin_path: &Path, change_name: &str) -> Result<bool, OpenSpecRuntimeError> {
    match fs::symlink_metadata(pin_path) {
        Ok(metadata) if metadata.file_type().is_symlink() || !metadata.is_file() => {
            Err(OpenSpecRuntimeError::Governance(format!(
                "Change {change_name} governance binding must be a regular file"
            )))
        }
        Ok(_) => Ok(true),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(OpenSpecRuntimeError::ReadFailed(error.to_string())
            .with_cause(crate::error::ErrorInput::from(error))),
    }
}

fn read_change_metadata(
    change_root: &Path,
    change_name: &str,
) -> Result<serde_yaml::Mapping, OpenSpecRuntimeError> {
    let path = change_root.join(".openspec.yaml");
    match fs::symlink_metadata(&path) {
        Ok(metadata) if metadata.file_type().is_symlink() || !metadata.is_file() => {
            Err(OpenSpecRuntimeError::Governance(format!(
                "Change {change_name} native metadata must be a regular file"
            )))
        }
        Ok(_) => read_yaml_mapping(&path),
        Err(error) => Err(OpenSpecRuntimeError::ReadFailed(error.to_string())
            .with_cause(crate::error::ErrorInput::from(error))),
    }
}

fn execute_schema_json(
    executor: &dyn CommandExecutor,
    project_root: &Path,
    gateway: &OpenSpecGateway,
    command: OpenSpecCommand<'_>,
    label: &str,
) -> Result<serde_json::Value, OpenSpecRuntimeError> {
    let result = gateway.execute_json(
        executor,
        project_root,
        command,
        Duration::from_secs(60),
        Box::new(()),
    )?;
    if !result.output.status.success() {
        return Err(OpenSpecRuntimeError::command_failed(label, &result.output));
    }
    Ok(result.value)
}

fn ensure_project_openspec_root(project_root: &Path) -> Result<(), OpenSpecRuntimeError> {
    let canonical_project = project_root.canonicalize().map_err(|error| {
        OpenSpecRuntimeError::ReadFailed(format!(
            "Project root is unreadable at {}: {error}",
            project_root.display()
        ))
        .with_cause(crate::error::ErrorInput::from(error))
    })?;
    let openspec = canonical_project.join("openspec");
    match fs::symlink_metadata(&openspec) {
        Ok(metadata) if metadata.file_type().is_symlink() || !metadata.is_dir() => {
            return Err(OpenSpecRuntimeError::UnsafeManagedPath(openspec));
        }
        Ok(_) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            fs::create_dir_all(&openspec).map_err(|error| {
                OpenSpecRuntimeError::ReadFailed(error.to_string())
                    .with_cause(crate::error::ErrorInput::from(error))
            })?;
        }
        Err(error) => {
            return Err(OpenSpecRuntimeError::ReadFailed(error.to_string())
                .with_cause(crate::error::ErrorInput::from(error)));
        }
    }
    let metadata = fs::symlink_metadata(&openspec).map_err(|error| {
        OpenSpecRuntimeError::ReadFailed(error.to_string())
            .with_cause(crate::error::ErrorInput::from(error))
    })?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err(OpenSpecRuntimeError::UnsafeManagedPath(openspec));
    }
    let canonical_openspec = openspec.canonicalize().map_err(|error| {
        OpenSpecRuntimeError::ReadFailed(error.to_string())
            .with_cause(crate::error::ErrorInput::from(error))
    })?;
    if !canonical_openspec.starts_with(&canonical_project) {
        return Err(OpenSpecRuntimeError::UnsafeManagedPath(canonical_openspec));
    }
    Ok(())
}

fn ensure_contained_project_directory(
    project_root: &Path,
    directory: &Path,
    label: &str,
) -> Result<(), OpenSpecRuntimeError> {
    let canonical_project = project_root.canonicalize().map_err(|error| {
        OpenSpecRuntimeError::ReadFailed(format!(
            "Project root is unreadable at {}: {error}",
            project_root.display()
        ))
        .with_cause(crate::error::ErrorInput::from(error))
    })?;
    let metadata = fs::symlink_metadata(directory).map_err(|error| {
        OpenSpecRuntimeError::ReadFailed(format!(
            "Change directory is unreadable at {}: {error}",
            directory.display()
        ))
        .with_cause(crate::error::ErrorInput::from(error))
    })?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err(OpenSpecRuntimeError::UnsafeManagedPath(
            directory.to_path_buf(),
        ));
    }
    let canonical = directory.canonicalize().map_err(|error| {
        OpenSpecRuntimeError::ReadFailed(error.to_string())
            .with_cause(crate::error::ErrorInput::from(error))
    })?;
    if !canonical.starts_with(&canonical_project) {
        return Err(OpenSpecRuntimeError::Governance(format!(
            "Change {label} escapes its Project"
        )));
    }
    Ok(())
}

fn write_project_schema(project_root: &Path, schema: &str) -> Result<(), OpenSpecRuntimeError> {
    ensure_project_openspec_root(project_root)?;
    let path = project_config_path(project_root)?;
    let mut value = match fs::symlink_metadata(&path) {
        Ok(metadata) if metadata.file_type().is_symlink() || !metadata.is_file() => {
            return Err(OpenSpecRuntimeError::Governance(format!(
                "Project config must be a regular file at {}",
                path.display()
            )));
        }
        Ok(_) => read_yaml_mapping(&path)?,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => serde_yaml::Mapping::new(),
        Err(error) => {
            return Err(OpenSpecRuntimeError::ReadFailed(error.to_string())
                .with_cause(crate::error::ErrorInput::from(error)));
        }
    };
    value.insert(
        serde_yaml::Value::String("schema".into()),
        serde_yaml::Value::String(schema.into()),
    );
    let bytes = serde_yaml::to_string(&value).map_err(|error| {
        OpenSpecRuntimeError::Governance(format!(
            "could not serialize Project configuration: {error}"
        ))
        .with_cause(crate::error::ErrorInput::source(error))
    })?;
    atomic_write(&path, bytes.as_bytes())?;
    let written = read_yaml_mapping(&path)?;
    if written
        .get(serde_yaml::Value::String("schema".into()))
        .and_then(serde_yaml::Value::as_str)
        != Some(schema)
    {
        return Err(OpenSpecRuntimeError::Governance(format!(
            "Project config did not retain schema {schema}"
        )));
    }
    Ok(())
}

pub const PROJECT_CONFIG_FILE_NAMES: [&str; 2] = ["config.yaml", "config.yml"];

pub fn project_config_relative_paths() -> [PathBuf; 2] {
    PROJECT_CONFIG_FILE_NAMES.map(|name| Path::new("openspec").join(name))
}

pub fn select_committed_project_config(
    files: &BTreeMap<PathBuf, Vec<u8>>,
) -> Option<(&Path, &[u8])> {
    project_config_relative_paths().iter().find_map(|path| {
        files
            .get_key_value(path)
            .map(|(path, bytes)| (path.as_path(), bytes.as_slice()))
    })
}

fn project_config_path(project_root: &Path) -> Result<PathBuf, OpenSpecRuntimeError> {
    let candidates = project_config_relative_paths();
    for relative in &candidates {
        let path = project_root.join(relative);
        match fs::symlink_metadata(&path) {
            Ok(_) => return Ok(path),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => {
                return Err(OpenSpecRuntimeError::ReadFailed(error.to_string())
                    .with_cause(crate::error::ErrorInput::from(error)));
            }
        }
    }
    Ok(project_root.join(&candidates[0]))
}

fn read_yaml_mapping(path: &Path) -> Result<serde_yaml::Mapping, OpenSpecRuntimeError> {
    let bytes = fs::read(path).map_err(|error| {
        OpenSpecRuntimeError::ReadFailed(error.to_string())
            .with_cause(crate::error::ErrorInput::from(error))
    })?;
    parse_yaml_mapping(&bytes, path)
}

fn parse_yaml_mapping(
    bytes: &[u8],
    path: &Path,
) -> Result<serde_yaml::Mapping, OpenSpecRuntimeError> {
    let value: serde_yaml::Value = serde_yaml::from_slice(bytes).map_err(|error| {
        OpenSpecRuntimeError::Governance(format!(
            "YAML mapping is invalid at {}: {error}",
            path.display()
        ))
        .with_cause(crate::error::ErrorInput::source(error))
    })?;
    match value {
        serde_yaml::Value::Mapping(value) => Ok(value),
        serde_yaml::Value::Null => Ok(serde_yaml::Mapping::new()),
        _ => Err(OpenSpecRuntimeError::Governance(format!(
            "YAML root must be an object at {}",
            path.display()
        ))),
    }
}

fn atomic_write(path: &Path, bytes: &[u8]) -> Result<(), OpenSpecRuntimeError> {
    let parent = path.parent().ok_or_else(|| {
        OpenSpecRuntimeError::Governance(format!("path has no parent: {}", path.display()))
    })?;
    fs::create_dir_all(parent).map_err(|error| {
        OpenSpecRuntimeError::ReadFailed(error.to_string())
            .with_cause(crate::error::ErrorInput::from(error))
    })?;
    let permissions = match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.file_type().is_symlink() || !metadata.is_file() => {
            return Err(OpenSpecRuntimeError::Governance(format!(
                "Refusing to replace a non-regular file at {}",
                path.display()
            )));
        }
        Ok(metadata) => Some(metadata.permissions()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => {
            return Err(OpenSpecRuntimeError::ReadFailed(error.to_string())
                .with_cause(crate::error::ErrorInput::from(error)));
        }
    };
    let mut temporary = tempfile::NamedTempFile::new_in(parent).map_err(|error| {
        OpenSpecRuntimeError::ReadFailed(error.to_string())
            .with_cause(crate::error::ErrorInput::from(error))
    })?;
    if let Some(permissions) = permissions {
        temporary
            .as_file()
            .set_permissions(permissions)
            .map_err(|error| {
                OpenSpecRuntimeError::ReadFailed(error.to_string())
                    .with_cause(crate::error::ErrorInput::from(error))
            })?;
    }
    temporary.write_all(bytes).map_err(|error| {
        OpenSpecRuntimeError::ReadFailed(error.to_string())
            .with_cause(crate::error::ErrorInput::from(error))
    })?;
    temporary.as_file().sync_all().map_err(|error| {
        OpenSpecRuntimeError::ReadFailed(error.to_string())
            .with_cause(crate::error::ErrorInput::from(error))
    })?;
    temporary.persist(path).map_err(|error| {
        OpenSpecRuntimeError::ReadFailed(error.to_string())
            .with_cause(crate::error::ErrorInput::from(error.error))
    })?;
    Ok(())
}

fn atomic_create(path: &Path, bytes: &[u8]) -> Result<(), OpenSpecRuntimeError> {
    let parent = path.parent().ok_or_else(|| {
        OpenSpecRuntimeError::Governance(format!("path has no parent: {}", path.display()))
    })?;
    let mut temporary = tempfile::NamedTempFile::new_in(parent).map_err(|error| {
        OpenSpecRuntimeError::ReadFailed(error.to_string())
            .with_cause(crate::error::ErrorInput::from(error))
    })?;
    temporary.write_all(bytes).map_err(|error| {
        OpenSpecRuntimeError::ReadFailed(error.to_string())
            .with_cause(crate::error::ErrorInput::from(error))
    })?;
    temporary.as_file().sync_all().map_err(|error| {
        OpenSpecRuntimeError::ReadFailed(error.to_string())
            .with_cause(crate::error::ErrorInput::from(error))
    })?;
    temporary.persist_noclobber(path).map_err(|error| {
        OpenSpecRuntimeError::Governance(format!(
            "Could not publish Change governance binding at {}: {}",
            path.display(),
            error.error
        ))
        .with_cause(crate::error::ErrorInput::from(error.error))
    })?;
    Ok(())
}

pub fn is_external_schema(schema: &str) -> bool {
    schema != PURE_OPEN_SPEC_SCHEMA && !schema.starts_with("sdable-")
}

pub fn require_available_workflow(schema: &str) -> Result<(), OpenSpecRuntimeError> {
    if schema.starts_with("sdable-") && schema != SDABLE_SCHEMA_NAME {
        return Err(OpenSpecRuntimeError::Governance(format!(
            "Sdable workflow {schema} is unavailable; select {SDABLE_SCHEMA_NAME} explicitly"
        )));
    }
    Ok(())
}

pub fn valid_schema_name(value: &str) -> bool {
    let mut parts = value.split('-');
    let Some(first) = parts.next() else {
        return false;
    };
    !first.is_empty()
        && first
            .bytes()
            .next()
            .is_some_and(|byte| byte.is_ascii_lowercase())
        && value
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
        && !value.starts_with('-')
        && !value.ends_with('-')
        && !value.contains("--")
}

#[cfg(test)]
mod binding_tests {
    use super::*;
    use crate::openspec::{CONTEXT_GOVERNANCE_MODEL_NAME, CONTEXT_GOVERNANCE_MODEL_VERSION};

    fn resolution(schema: &str, digest: &str, local_model: bool) -> GovernanceResolution {
        GovernanceResolution {
            schema: schema.into(),
            path: PathBuf::from("/schema"),
            identity: GovernanceAssetIdentity {
                source: "package".into(),
                version: 1,
                digest: digest.into(),
                model: local_model.then(|| GovernanceModelIdentity {
                    name: CONTEXT_GOVERNANCE_MODEL_NAME.into(),
                    version: CONTEXT_GOVERNANCE_MODEL_VERSION,
                    digest: format!("{digest}:model"),
                }),
            },
            warnings: Vec::new(),
        }
    }

    #[test]
    fn a_change_reads_its_fixed_native_schema() {
        let root = tempfile::tempdir().unwrap();
        let change = root.path().join("openspec/changes/custom");
        std::fs::create_dir_all(&change).unwrap();
        std::fs::write(change.join(".openspec.yaml"), "schema: workflow-a\n").unwrap();
        assert_eq!(
            read_change_schema(root.path(), "custom").unwrap(),
            "workflow-a"
        );
        std::fs::write(change.join(".openspec.yaml"), "goal: no schema\n").unwrap();
        assert!(read_change_schema(root.path(), "custom").is_err());
    }

    #[test]
    fn schema_binding_requires_exact_identity_and_local_model_for_contexts() {
        let sdable = resolution(SDABLE_SCHEMA_NAME, "sha256:a", true);
        let binding = SchemaBinding::from_resolution(&sdable);
        assert!(binding.supports_contexts());
        assert!(binding.matches(&sdable));
        assert!(!binding.matches(&resolution(SDABLE_SCHEMA_NAME, "sha256:b", true)));
        assert!(!binding.matches(&resolution(PURE_OPEN_SPEC_SCHEMA, "sha256:a", false)));
        let official =
            SchemaBinding::from_resolution(&resolution(PURE_OPEN_SPEC_SCHEMA, "sha256:a", false));
        assert!(!official.supports_contexts());
    }
}
