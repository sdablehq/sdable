use crate::{
    ProjectId,
    authority::{AttemptId, ChangeId},
    runtime_instance::RuntimePresentationKind,
};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(transparent)]
pub struct ServiceId(String);

impl<'de> Deserialize<'de> for ServiceId {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Self::parse(String::deserialize(deserializer)?).map_err(serde::de::Error::custom)
    }
}

impl ServiceId {
    pub fn parse(value: impl Into<String>) -> Result<Self, String> {
        let value = value.into();
        if value.is_empty()
            || value.len() > 64
            || !value.chars().all(|character| {
                character.is_ascii_alphanumeric() || matches!(character, '-' | '_')
            })
        {
            return Err("service id must contain only letters, digits, '-' or '_'".into());
        }
        Ok(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for ServiceId {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ServiceBundleReference {
    pub id: String,
    pub version: String,
    pub digest: String,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectServiceConfiguration {
    pub format_version: u32,
    pub name: String,
    pub bundle: ServiceBundleReference,
    pub configuration: serde_json::Value,
    #[serde(default)]
    pub depends_on_service_ids: Vec<ServiceId>,
    pub presentation: Option<RuntimePresentationKind>,
    #[serde(default)]
    pub timeout_seconds: u32,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectServiceDefinition {
    pub id: ServiceId,
    pub revision: u64,
    #[serde(flatten)]
    pub configuration: ProjectServiceConfiguration,
}
impl std::ops::Deref for ProjectServiceDefinition {
    type Target = ProjectServiceConfiguration;
    fn deref(&self) -> &Self::Target {
        &self.configuration
    }
}
impl std::ops::DerefMut for ProjectServiceDefinition {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.configuration
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangeRuntimeSelection {
    #[serde(default)]
    pub inherit_project_defaults: bool,
    pub project_id: ProjectId,
    pub change_id: ChangeId,
    #[serde(default)]
    pub selected_service_ids: Vec<ServiceId>,
    pub revision: u64,
    pub updated_at_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AttemptRuntimeBasis {
    pub project_id: ProjectId,
    pub change_id: ChangeId,
    pub attempt_id: AttemptId,
    pub runtime_revision: u64,
    pub selection_revision: u64,
    pub selected_service_ids: Vec<ServiceId>,
    pub effective_services: Vec<ProjectServiceDefinition>,
    pub node_runtime_basis: Option<String>,
    pub digest: String,
    pub created_at_ms: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SetupTestStatus {
    Running,
    Passed,
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SetupTestPhase {
    AllocateWorkspace,
    Setup,
    Start,
    Readiness,
    Preview,
    Cleanup,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectSetupQualification {
    pub project_id: ProjectId,
    pub service_id: ServiceId,
    pub target_ref: String,
    pub service_digest: String,
    pub setup_basis: String,
    #[serde(default)]
    pub node_runtime_basis: String,
    pub test_run_id: String,
    pub passed_at_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectStartupTestRun {
    pub id: String,
    pub project_id: ProjectId,
    pub selected_service_ids: Vec<ServiceId>,
    pub target_ref: String,
    pub workspace_command: String,
    pub node_runtime_basis: String,
    pub nodes: Vec<StartupTestNode>,
    pub status: SetupTestStatus,
    pub phase: SetupTestPhase,
    pub setup_stdout: String,
    pub setup_stderr: String,
    pub error: Option<String>,
    #[serde(default)]
    pub diagnostic: Option<serde_json::Value>,
    pub workspace_path: Option<PathBuf>,
    pub workspace_cleanup: Option<crate::git_material::WorkspaceCleanupBasis>,
    pub cleanup_complete: bool,
    pub started_at_ms: u64,
    pub finished_at_ms: Option<u64>,
    pub revision: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartupTestNode {
    pub service: ProjectServiceDefinition,
    pub status: Option<SetupTestStatus>,
    pub phase: SetupTestPhase,
    pub endpoint: Option<String>,
    pub error: Option<String>,
    #[serde(default)]
    pub diagnostic: Option<serde_json::Value>,
    pub logs: String,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ServiceRuntimeState {
    Pending,
    Starting,
    Ready,
    Failed,
    Stopping,
    Stopped,
    #[default]
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ServiceRuntimePhase {
    Prepare,
    Setup,
    Start,
    Readiness,
    Preview,
    Stop,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PreviewServiceState {
    Created,
    Running,
    Exited,
    Failed,
    #[default]
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewServiceObservation {
    pub service: String,
    pub state: PreviewServiceState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub health: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exit_code: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(default)]
    pub diagnostic: Option<serde_json::Value>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewCapture {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_observation: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window_state_error: Option<String>,

    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verification_basis: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image_sha256: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub webview_window_state: Option<PreviewWindowState>,
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_turn_id: Option<crate::session::TurnId>,
    pub route: String,
    pub file_path: PathBuf,
    pub created_at_ms: u64,
    #[serde(default)]
    pub requirement_keys: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub evidence_rationale: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub observation_revision: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RegisteredPreviewCapture {
    pub project_id: ProjectId,
    pub change_id: ChangeId,
    pub attempt_id: AttemptId,
    pub source_service_id: ServiceId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_runtime_revision: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_runtime_basis_digest: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_bundle: Option<ServiceBundleReference>,
    pub capture: PreviewCapture,
}

#[cfg(test)]
mod capture_identity_tests;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewWindowState {
    pub label: String,
    pub is_fullscreen: bool,
    pub observed_at_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runtime_identity: Option<PreviewNativeRuntimeIdentity>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewNativeRuntimeIdentity {
    pub instance_key: String,
    pub pid: u32,
    pub started_at: String,
    pub supervisor_pid: u32,
    pub supervisor_started_at: String,
    pub executable_path: String,
    pub application_identifier: String,
    pub app_data_directory: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AttemptPreviewStateKind {
    Web,
    Tauri,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AttemptPreviewStatus {
    Preparing,
    Ready,
    Failed,
    Stopped,
}

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PreviewCapabilities {
    pub expand: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AttemptPreviewState {
    #[serde(default)]
    pub capabilities: PreviewCapabilities,
    pub kind: AttemptPreviewStateKind,
    pub state: AttemptPreviewStatus,
    pub presentation: RuntimePresentationKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub endpoint: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub native_surface_ref: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(default)]
    pub diagnostic: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ServiceFailureKind {
    StartFailed,
    ProcessExited,
    DependencyFailed,
    OrchestratorFailed,
    ReadinessFailed,
    CleanupFailed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AttemptServiceBinding {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub failure_kind: Option<ServiceFailureKind>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub orchestration_directory: Option<PathBuf>,
    pub project_id: ProjectId,
    pub change_id: ChangeId,
    pub attempt_id: AttemptId,
    pub service_id: ServiceId,
    pub runtime_revision: u64,
    pub runtime_basis_digest: String,
    pub runtime_instance_name: String,
    pub worktree_path: PathBuf,
    pub state: ServiceRuntimeState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phase: Option<ServiceRuntimePhase>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resource_ref: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub endpoint: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_error: Option<String>,
    #[serde(default)]
    pub diagnostic: Option<serde_json::Value>,
    #[serde(default)]
    pub observations: Vec<PreviewServiceObservation>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preview: Option<AttemptPreviewState>,
}
