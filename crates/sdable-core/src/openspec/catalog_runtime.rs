use super::catalog_files::{
    CurrentSpecFile, OpenSpecSpecDirectory, first_heading_from_contents, scan_directory,
    scan_documents,
};
use super::gateway::OpenSpecGateway;
use super::projection::{
    OpenSpecRequirement, OpenSpecScenario, project_current_spec, projection_context_digest,
    verify_context_digest,
};
use crate::command_execution::CommandExecutor;
use crate::load_sdable_manifest;
use crate::node_runtime::{
    NodeExecutionBasis, NodeRuntimeConfiguration, NodeRuntimeResolution, NodeRuntimeStatus,
    node_execution_basis, resolve_node_runtime_checked, select_automatic_candidate,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SemanticDocument {
    pub path: PathBuf,
    pub key: String,
    pub title: String,
    pub fingerprint: String,
    pub requirements: Vec<SemanticRequirement>,
    #[serde(skip)]
    pub raw_source: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SemanticRequirement {
    pub title: String,
    pub content: String,
    pub scenarios: Vec<SemanticScenario>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SemanticScenario {
    pub title: String,
    pub content: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenSpecCatalog {
    pub cli_available: bool,
    pub cli_version: Option<String>,
    pub managed_by_sdable: bool,
    pub specs_root: PathBuf,
    pub specs: Vec<SemanticDocument>,
}

impl OpenSpecCatalog {
    pub fn capability_ids(&self) -> std::collections::BTreeSet<String> {
        self.specs
            .iter()
            .map(|spec| spec.capability_id().to_owned())
            .collect()
    }

    pub fn semantic_fingerprint(&self) -> String {
        self.catalog_fingerprint(&self.specs_root, true)
    }

    pub fn physical_fingerprint(&self) -> String {
        self.catalog_fingerprint(&self.specs_root, false)
    }

    pub fn physical_fingerprint_with_specs_root(&self, specs_root: &Path) -> String {
        self.catalog_fingerprint(specs_root, false)
    }

    fn catalog_fingerprint(&self, specs_root: &Path, include_requirements: bool) -> String {
        let basis = self
            .specs
            .iter()
            .map(|document| SemanticDocumentFingerprint {
                path: document
                    .path
                    .strip_prefix(&self.specs_root)
                    .map(|relative| specs_root.join(relative))
                    .unwrap_or_else(|_| document.path.clone()),
                key: &document.key,
                title: &document.title,
                fingerprint: &document.fingerprint,
                requirements: include_requirements
                    .then(|| {
                        document
                            .requirements
                            .iter()
                            .map(|requirement| SemanticRequirementFingerprint {
                                key: historical_requirement_digest_key(
                                    &document.key,
                                    &requirement.title,
                                ),
                                title: &requirement.title,
                                scenario_count: requirement.scenarios.len() as u32,
                            })
                            .collect()
                    })
                    .unwrap_or_default(),
            })
            .collect::<Vec<_>>();
        let bytes = serde_json::to_vec(&basis).expect("OpenSpec semantic catalog is serializable");
        let mut digest = Sha256::new();
        digest.update(bytes);
        format!("sha256:{:x}", digest.finalize())
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SemanticDocumentFingerprint<'a> {
    path: PathBuf,
    key: &'a str,
    title: &'a str,
    fingerprint: &'a str,
    requirements: Vec<SemanticRequirementFingerprint<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SemanticRequirementFingerprint<'a> {
    key: String,
    title: &'a str,
    scenario_count: u32,
}

fn historical_requirement_digest_key(document_key: &str, title: &str) -> String {
    let mut slug = String::new();
    for character in title.chars() {
        if character.is_ascii_alphanumeric() {
            slug.push(character.to_ascii_lowercase());
        } else if !slug.ends_with('-') {
            slug.push('-');
        }
    }
    format!("{document_key}#{}", slug.trim_matches('-'))
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenSpecRuntimeStatus {
    pub node: NodeRuntimeStatus,
    pub execution_basis: Option<NodeExecutionBasis>,
    pub node_candidates: Vec<NodeRuntimeStatus>,
    pub node_selection: String,
    pub cli_available: bool,
    pub cli_path: Option<PathBuf>,
    pub cli_version: Option<String>,
}

impl OpenSpecRuntimeStatus {
    pub fn node_ready(&self) -> bool {
        self.node.executable_ready()
    }

    pub fn ready(&self) -> bool {
        self.node_ready() && self.cli_available && self.cli_path.is_some()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenSpecInitResult {
    pub initialized: bool,
    pub already_present: bool,
    pub cli_version: Option<String>,
    pub files: Vec<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenSpecChangeResult {
    pub name: String,
    pub path: PathBuf,
    pub schema: String,
    pub cli_version: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum OpenSpecDeltaOperation {
    Added,
    Modified,
    Removed,
    Renamed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenSpecRequirementDelta {
    pub spec: String,
    pub operation: OpenSpecDeltaOperation,
    pub name: String,
    pub content: String,
    pub scenarios: Vec<OpenSpecScenario>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenSpecArchiveResult {
    pub name: String,
    pub archive_name: String,
    pub path: PathBuf,
    pub specs_updated: bool,
    pub already_archived: bool,
    pub cli_version: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenSpecValidationIssue {
    pub level: String,
    pub path: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenSpecValidationResult {
    pub name: String,
    pub valid: bool,
    pub issues: Vec<OpenSpecValidationIssue>,
    pub cli_version: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenSpecUninstallResult {
    pub removed_files: Vec<PathBuf>,
    pub open_spec_root_remaining: bool,
}

#[derive(Debug, Clone)]
pub enum OpenSpecRuntimeError {
    SourceMissing(PathBuf),
    NodeUnavailable(String),
    CliUnavailable(PathBuf),
    ExistingProject(PathBuf),
    ProcessFailed(String),
    CommandFailed {
        detail: String,
        issues: Vec<serde_json::Value>,
    },
    NotManaged,
    UserModified(PathBuf),
    UnsafeManagedPath(PathBuf),
    Manifest(String),
    Governance(String),
    Context(super::ContextDiagnostic),
    ReadFailed(String),
    Caused {
        failure: Box<Self>,
        cause: crate::error::ErrorInput,
    },
}

impl OpenSpecRuntimeError {
    pub(super) fn command_failed(command: &str, output: &std::process::Output) -> Self {
        #[derive(Deserialize)]
        struct FailureEnvelope {
            status: Vec<serde_json::Value>,
        }
        let issues = serde_json::from_slice::<FailureEnvelope>(&output.stdout)
            .map(|report| report.status)
            .unwrap_or_default();
        let messages = issues
            .iter()
            .filter_map(|issue| issue.get("message")?.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        let mut detail = format!("OpenSpec {command} exited with {}", output.status);
        for text in [
            if messages.is_empty() {
                stdout.trim()
            } else {
                &messages
            },
            stderr.trim(),
        ] {
            if !text.is_empty() {
                detail.push('\n');
                detail.push_str(text);
            }
        }
        Self::CommandFailed { detail, issues }
    }

    pub fn into_requirement_read_error(self) -> crate::error::ErrorInput {
        use crate::error::{ErrorInput, OperationRejection};
        if let Self::CommandFailed { issues, .. } = &self
            && !issues.is_empty()
            && issues.iter().all(|issue| {
                issue["code"] == "invalid_proposal"
                    && issue["severity"] == "error"
                    && issue["message"]
                        .as_str()
                        .is_some_and(|message| !message.is_empty())
            })
        {
            let data = serde_json::json!({"issues": issues});
            let mut rejection = OperationRejection::from_source(self);
            rejection.data = Some(data);
            return ErrorInput::source(rejection);
        }
        self.into_definition_error()
    }

    pub fn into_definition_error(self) -> crate::error::ErrorInput {
        let mut failure = &self;
        while let Self::Caused { failure: inner, .. } = failure {
            failure = inner;
        }
        if let Self::CommandFailed { issues, .. } = failure
            && !issues.is_empty()
        {
            let issues = serde_json::json!(issues);
            let mut error = crate::error::ErrorScope::named("defineChangeFailed").source(self);
            error.context["issues"] = issues;
            return error.into();
        }
        crate::error::ErrorInput::source(self)
    }

    pub(super) fn with_cause(self, cause: impl Into<crate::error::ErrorInput>) -> Self {
        Self::Caused {
            failure: Box::new(self),
            cause: cause.into(),
        }
    }

    #[cfg(test)]
    pub(super) fn root_failure(&self) -> &Self {
        match self {
            Self::Caused { failure, .. } => failure.root_failure(),
            failure => failure,
        }
    }
}

impl std::fmt::Display for OpenSpecRuntimeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::SourceMissing(path) => {
                write!(f, "project folder is unavailable: {}", path.display())
            }
            Self::NodeUnavailable(message) => write!(f, "Node runtime unavailable: {message}"),
            Self::CliUnavailable(path) => {
                write!(f, "bundled OpenSpec CLI is unavailable: {}", path.display())
            }
            Self::ExistingProject(path) => {
                write!(
                    f,
                    "OpenSpec already exists in the project: {}",
                    path.display()
                )
            }
            Self::ProcessFailed(message) => write!(f, "OpenSpec command failed: {message}"),
            Self::CommandFailed { detail, .. } => f.write_str(detail),
            Self::NotManaged => write!(f, "OpenSpec was not initialized by Sdable"),
            Self::UserModified(path) => write!(
                f,
                "OpenSpec file was modified outside Sdable and was left untouched: {}",
                path.display()
            ),
            Self::UnsafeManagedPath(path) => {
                write!(
                    f,
                    "managed OpenSpec path escapes the project: {}",
                    path.display()
                )
            }
            Self::Manifest(message) => write!(f, "Sdable manifest error: {message}"),
            Self::Governance(message) => write!(f, "Sdable governance error: {message}"),
            Self::Context(error) => write!(f, "Sdable Context governance error: {error}"),
            Self::ReadFailed(message) => write!(f, "OpenSpec file read failed: {message}"),
            Self::Caused { failure, cause } => write!(f, "{failure}: {}", cause.as_error()),
        }
    }
}

impl std::error::Error for OpenSpecRuntimeError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Caused { cause, .. } => Some(cause.as_error()),
            _ => None,
        }
    }
}

#[derive(Debug, Clone)]
pub enum OpenSpecError {
    SourceMissing(PathBuf),
    ReadFailed(String),
    Runtime(Box<OpenSpecRuntimeError>),
    Caused {
        failure: Box<Self>,
        cause: crate::error::ErrorInput,
    },
}

impl OpenSpecError {
    pub(super) fn with_cause(self, cause: impl Into<crate::error::ErrorInput>) -> Self {
        Self::Caused {
            failure: Box::new(self),
            cause: cause.into(),
        }
    }

    pub(super) fn runtime(error: OpenSpecRuntimeError) -> Self {
        Self::Runtime(Box::new(error))
    }
}

impl std::fmt::Display for OpenSpecError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::SourceMissing(path) => {
                write!(f, "project folder is unavailable: {}", path.display())
            }
            Self::ReadFailed(message) => write!(f, "OpenSpec catalog read failed: {message}"),
            Self::Runtime(error) => write!(f, "OpenSpec semantic projection failed: {error}"),
            Self::Caused { failure, cause } => write!(f, "{failure}: {}", cause.as_error()),
        }
    }
}

impl std::error::Error for OpenSpecError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Caused { cause, .. } => Some(cause.as_error()),
            Self::Runtime(error) => Some(error.as_ref()),
            _ => None,
        }
    }
}

impl OpenSpecCatalog {
    pub fn inventory(source_path: &Path) -> Result<Self, OpenSpecError> {
        if !source_path.is_dir() {
            return Err(OpenSpecError::SourceMissing(source_path.to_path_buf()));
        }
        let openspec_root = source_path.join("openspec");
        let specs_root = openspec_root.join("specs");
        let managed_by_sdable = if crate::project_sdable_path(source_path).is_dir() {
            load_sdable_manifest(source_path)
                .map_err(|error| {
                    OpenSpecError::ReadFailed(error.to_string())
                        .with_cause(crate::error::ErrorInput::source(error))
                })?
                .open_spec
                .map(|ownership| ownership.initialized_by_sdable)
                .unwrap_or(false)
        } else {
            false
        };
        Ok(Self {
            cli_available: false,
            cli_version: None,
            managed_by_sdable,
            specs_root: specs_root.clone(),
            specs: scan_documents(source_path, &specs_root)?,
        })
    }

    pub fn list_spec_ids(
        executor: &dyn CommandExecutor,
        workspace: &Path,
        resource_dir: &Path,
        node: Option<&Path>,
    ) -> Result<std::collections::BTreeSet<String>, OpenSpecRuntimeError> {
        #[derive(Deserialize)]
        struct ListedSpec {
            id: String,
        }
        #[derive(Deserialize)]
        struct SpecList {
            specs: Vec<ListedSpec>,
        }

        let gateway = OpenSpecGateway::for_resource(resource_dir, node)?;
        let result = gateway.execute_json(
            executor,
            workspace,
            super::gateway::OpenSpecCommand::ListSpecs,
            std::time::Duration::from_secs(120),
            Box::new(()),
        )?;
        if !result.output.status.success() {
            return Err(OpenSpecRuntimeError::command_failed(
                "list --specs",
                &result.output,
            ));
        }
        let list: SpecList = serde_json::from_value(result.value).map_err(|error| {
            OpenSpecRuntimeError::ProcessFailed("Invalid OpenSpec spec list".into())
                .with_cause(crate::error::ErrorInput::source(error))
        })?;
        Ok(list.specs.into_iter().map(|spec| spec.id).collect())
    }

    pub fn inspect(
        executor: &dyn CommandExecutor,
        source_path: &Path,
        resource_dir: &Path,
        selected_node_command: Option<&Path>,
    ) -> Result<Self, OpenSpecError> {
        let mut catalog = Self::inventory(source_path)?;
        if catalog.specs.is_empty() {
            return Ok(catalog);
        }
        let gateway = OpenSpecGateway::for_resource(resource_dir, selected_node_command)
            .map_err(OpenSpecError::runtime)?;
        project_catalog_documents(executor, source_path, &gateway, &mut catalog)?;
        Ok(catalog)
    }

    #[cfg(test)]
    pub(super) fn inspect_with_paths(
        executor: &dyn CommandExecutor,
        source_path: &Path,
        node_command: &Path,
        cli_path: &Path,
    ) -> Result<Self, OpenSpecError> {
        let mut catalog = Self::inventory(source_path)?;
        if catalog.specs.is_empty() {
            return Ok(catalog);
        }
        let gateway =
            OpenSpecGateway::from_paths(node_command, cli_path).map_err(OpenSpecError::runtime)?;
        project_catalog_documents(executor, source_path, &gateway, &mut catalog)?;
        Ok(catalog)
    }

    pub fn directory(source_path: &Path) -> Result<OpenSpecSpecDirectory, OpenSpecError> {
        if !source_path.is_dir() {
            return Err(OpenSpecError::SourceMissing(source_path.to_path_buf()));
        }
        let specs_root = source_path.join("openspec/specs");
        Ok(OpenSpecSpecDirectory {
            entries: scan_directory(source_path, &specs_root)?,
            specs_root,
        })
    }

    pub fn read_document(
        executor: &dyn CommandExecutor,
        source_path: &Path,
        key: &str,
        resource_dir: &Path,
        selected_node_command: Option<&Path>,
    ) -> Result<SemanticDocument, OpenSpecError> {
        let file = Self::locate_document(source_path, key)?;
        let gateway = OpenSpecGateway::for_resource(resource_dir, selected_node_command)
            .map_err(OpenSpecError::runtime)?;
        project_document(executor, source_path, &file, key, &gateway)
    }

    #[cfg(test)]
    pub(super) fn read_document_with_paths(
        executor: &dyn CommandExecutor,
        source_path: &Path,
        key: &str,
        node_command: &Path,
        cli_path: &Path,
    ) -> Result<SemanticDocument, OpenSpecError> {
        let file = Self::locate_document(source_path, key)?;
        let gateway =
            OpenSpecGateway::from_paths(node_command, cli_path).map_err(OpenSpecError::runtime)?;
        project_document(executor, source_path, &file, key, &gateway)
    }
}

fn project_catalog_documents(
    executor: &dyn CommandExecutor,
    source_path: &Path,
    gateway: &OpenSpecGateway,
    catalog: &mut OpenSpecCatalog,
) -> Result<(), OpenSpecError> {
    catalog.cli_available = true;
    catalog.cli_version = Some(gateway.version().to_string());
    let context_digest = projection_context_digest(source_path).map_err(OpenSpecError::runtime)?;
    for document in &mut catalog.specs {
        let requirements = project_current_spec(
            executor,
            source_path,
            gateway,
            document.capability_id(),
            &document.fingerprint,
            &context_digest,
            &document.path,
        )
        .map_err(OpenSpecError::runtime)?;
        document.requirements = semantic_requirements(requirements);
    }
    let observed = OpenSpecCatalog::inventory(source_path)?;
    if catalog_snapshot(&observed) != catalog_snapshot(catalog) {
        return Err(OpenSpecError::runtime(OpenSpecRuntimeError::ProcessFailed(
            "OpenSpec Spec inventory changed during projection".into(),
        )));
    }
    verify_context_digest(source_path, &context_digest).map_err(OpenSpecError::runtime)?;
    Ok(())
}

fn project_document(
    executor: &dyn CommandExecutor,
    source_path: &Path,
    file: &CurrentSpecFile,
    key: &str,
    gateway: &OpenSpecGateway,
) -> Result<SemanticDocument, OpenSpecError> {
    let source = file.read_source()?;
    let fingerprint = format!("sha256:{:x}", Sha256::digest(source.as_bytes()));
    let context_digest = projection_context_digest(source_path).map_err(OpenSpecError::runtime)?;
    let capability = key
        .strip_suffix("/spec")
        .ok_or_else(|| OpenSpecError::ReadFailed(format!("Current Spec is unavailable: {key}")))?;
    let requirements = project_current_spec(
        executor,
        source_path,
        gateway,
        capability,
        &fingerprint,
        &context_digest,
        &file.path,
    )
    .map_err(OpenSpecError::runtime)?;
    Ok(SemanticDocument {
        path: file.path.clone(),
        key: key.to_owned(),
        title: first_heading_from_contents(&source, &file.path),
        fingerprint,
        requirements: semantic_requirements(requirements),
        raw_source: source,
    })
}

fn semantic_requirements(requirements: Vec<OpenSpecRequirement>) -> Vec<SemanticRequirement> {
    requirements
        .into_iter()
        .map(|requirement| SemanticRequirement {
            title: requirement.name,
            content: requirement.text,
            scenarios: requirement
                .scenarios
                .into_iter()
                .map(|scenario| {
                    let content = scenario.body().to_string();
                    SemanticScenario {
                        title: scenario.name,
                        content,
                    }
                })
                .collect(),
        })
        .collect()
}

fn catalog_snapshot(catalog: &OpenSpecCatalog) -> Vec<(PathBuf, String, String)> {
    catalog
        .specs
        .iter()
        .map(|document| {
            (
                document.path.clone(),
                document.key.clone(),
                document.fingerprint.clone(),
            )
        })
        .collect()
}

impl SemanticDocument {
    pub fn capability_id(&self) -> &str {
        self.key.strip_suffix("/spec").unwrap_or(&self.key)
    }
}

pub fn read_runtime(
    resource_dir: &Path,
    configuration: &NodeRuntimeConfiguration,
) -> OpenSpecRuntimeStatus {
    let node = configuration.execution_status().unwrap_or_else(|_| {
        crate::node_runtime::unchecked_node_status(configuration.selected_command())
    });
    let resolution = NodeRuntimeResolution {
        candidates: node
            .command
            .is_some()
            .then(|| node.clone())
            .into_iter()
            .collect(),
        node,
        selection: if configuration.selected_command().is_some() {
            "selected"
        } else {
            "automatic"
        }
        .into(),
    };
    runtime_from_node_resolution(resource_dir, resolution.clone())
        .unwrap_or_else(|_| runtime_status(resolution, None, None, false))
}

pub fn probe_runtime_checked(
    executor: &dyn CommandExecutor,
    resource_dir: &Path,
    configuration: &NodeRuntimeConfiguration,
) -> Result<OpenSpecRuntimeStatus, crate::error::ErrorInput> {
    runtime_from_node_resolution(
        resource_dir,
        resolve_node_runtime_checked(executor, configuration)?,
    )
}

fn runtime_from_node_resolution(
    resource_dir: &Path,
    mut resolution: NodeRuntimeResolution,
) -> Result<OpenSpecRuntimeStatus, crate::error::ErrorInput> {
    let manifest = super::read_runtime_manifest(resource_dir)
        .map_err(OpenSpecRuntimeError::into_definition_error)?;
    let minimum = manifest
        .minimum_node_version()
        .map_err(OpenSpecRuntimeError::into_definition_error)?;
    apply_node_minimum(&mut resolution.node, minimum);
    for candidate in &mut resolution.candidates {
        apply_node_minimum(candidate, minimum);
    }
    if resolution.selection == "automatic" {
        resolution.node =
            select_automatic_candidate(&resolution.candidates).unwrap_or(resolution.node);
    }
    let cli_path = super::runtime_manifest::verify_runtime_files(resource_dir, &manifest)
        .map_err(OpenSpecRuntimeError::into_definition_error)?;
    Ok(runtime_status(
        resolution,
        Some(cli_path),
        Some(manifest.version),
        true,
    ))
}

fn apply_node_minimum(node: &mut NodeRuntimeStatus, minimum: (u64, u64, u64)) {
    node.minimum_version = format!("{}.{}.{}", minimum.0, minimum.1, minimum.2);
    node.supported = node.satisfies_minimum(minimum);
}

fn runtime_status(
    resolution: NodeRuntimeResolution,
    cli_path: Option<PathBuf>,
    cli_version: Option<String>,
    cli_available: bool,
) -> OpenSpecRuntimeStatus {
    let node = resolution.node;
    let execution_basis = node_execution_basis(&node);
    OpenSpecRuntimeStatus {
        cli_available,
        cli_path,
        cli_version,
        node,
        execution_basis,
        node_candidates: resolution.candidates,
        node_selection: resolution.selection,
    }
}

#[cfg(test)]
mod tests;
