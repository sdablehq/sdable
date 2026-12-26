#![deny(unused_must_use, clippy::disallowed_methods)]

use sdable_core::{
    Project, ProjectId, ProjectRegistry,
    authority::ChangeRecord,
    principle::{PrincipleApplication, PrincipleRecord, PrincipleScope, PrincipleStore},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
    process::Command,
    sync::{Arc, Mutex, atomic::AtomicU64, mpsc},
    time::Duration,
};
use tauri::{Emitter, Manager, State};
use tauri_plugin_dialog::DialogExt;

// Link Tauri's compiled Windows resources for the unit-test executable only.
// The application binary already receives them from tauri-build.
#[cfg(all(test, windows, target_env = "msvc"))]
#[link(name = "resource")]
unsafe extern "C" {}

mod application_http;
mod application_storage;
pub use application_storage::definition::validate_current_application;
mod attempt_runtime_removal;
mod config_store;
mod file_publication;
mod preview_capture_files;
mod preview_captures;
#[cfg(target_os = "macos")]
mod process_observation;
mod startup_preparation;
mod storage_maintenance;
mod storage_upgrade;
use config_store::ConfigurationStore;

const MAIN_WINDOW_LABEL: &str = "main";

fn minimizes_instead_of_closing(label: &str) -> bool {
    label == MAIN_WINDOW_LABEL
}

fn restores_main_window_on_reopen(has_visible_windows: bool) -> bool {
    !has_visible_windows
}

fn restore_main_window<R: tauri::Runtime>(app_handle: &tauri::AppHandle<R>) {
    if let Some(window) = app_handle.get_webview_window(MAIN_WINDOW_LABEL) {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

pub(crate) fn configure_managed_agent_command(command: &mut Command) {
    command.env("CI", "true");
}

mod agent_connectors;
mod agent_history;
pub use agent_history::{
    AgentContentField, AgentContentRange, AgentContentRangeRef, AgentEventPage, AgentHistoryStatus,
    AgentMessageContextPreparation, AgentMessageInternalRetry, AgentMessagePartUpdate,
    AgentMessageUpdatePayload, AgentPartPage, AgentPartWindow, AgentSteeringBoundary,
    AgentSteeringPartBoundary, AgentTurnEventPage, DISPLAY_FIELD_INLINE_BYTES,
    DISPLAY_IMAGE_INLINE_BYTES, DISPLAY_PAGE_MAX_BYTES, DISPLAY_PAGE_MAX_PARTS,
    DISPLAY_RANGE_MAX_BYTES,
};
mod agent_runtime;
mod agents;
mod application_configuration;
mod control_plane;
mod git;
mod resource_owner;
#[cfg(windows)]
pub use resource_owner::isolate_standard_pipes;
pub use resource_owner::run_if_requested as run_resource_owner;
#[cfg(all(debug_assertions, feature = "service-contract-test-support"))]
pub use service_bundle::run_web_contract;
mod i18n;
mod managed_component_delivery;
pub mod managed_git;
mod managed_cua;
mod managed_tilt;
mod managed_tools;
mod preview_browser;
mod preview_bundle;
mod preview_integration;
mod preview_provider;
mod preview_startup;
mod runtime_log;
mod service_bundle;
mod workspace_metrics;
mod workspace_tilt;
mod workspace_worker;
pub use git::cleanup_worker::run_if_requested as run_cleanup_worker;
pub use storage_maintenance::run_manifest_if_requested as run_storage_manifest;
pub use workspace_worker::run_if_requested as run_workspace_worker;
mod check_projection;
mod native_preview;
mod response;
pub(crate) use response::native as ipc;
mod sdable_preview;
mod startup;

use control_plane::{
    behavior::BehaviorController,
    change::ChangeController,
    exit::ExitCoordinator,
    guide::GuideController,
    preview::{PreviewCaptureLease, PreviewController},
    projection_events::emit_domain_projection_invalidation,
};

#[cfg(test)]
#[path = "../../../../quality/cases/rust/desktop/lib/window_lifecycle_tests.rs"]
mod window_lifecycle_tests;

pub struct RegistryState {
    pub(crate) git: Arc<git::Git>,
    _application_lease: sdable_core::managed_storage::WriterLease,
    pub app_handle: tauri::AppHandle,
    pub(crate) application_configuration: application_configuration::ApplicationConfiguration,
    pub(crate) registry: ConfigurationStore<ProjectRegistry>,
    pub registry_path: PathBuf,
    pub management_root: PathBuf,
    pub resource_dir: PathBuf,
    pub agent_connector_root: PathBuf,
    pub(crate) connector_updates: Mutex<agent_connectors::updates::ConnectorUpdateOwner>,
    pub(crate) connector_update_checking: std::sync::atomic::AtomicBool,
    pub(crate) node_runtime_configuration:
        ConfigurationStore<sdable_core::node_runtime::NodeRuntimeConfiguration>,
    pub node_runtime_path: PathBuf,
    pub node_runtime_operation_revision: Mutex<u64>,
    pub(crate) change: ChangeController,
    pub(crate) accept_executions: commands::acceptance_execution::AcceptanceExecutions,
    pub(crate) accept_preparations: Mutex<commands::acceptance_preparation::AcceptPreparationOwner>,
    pub sessions: Arc<agent_runtime::SessionController>,
    pub(crate) agent_configuration: ConfigurationStore<agents::AgentConfiguration>,
    pub agent_configuration_path: PathBuf,
    pub(crate) agent_intents: ConfigurationStore<agents::intents::AgentIntentConfiguration>,
    pub agent_intents_path: PathBuf,
    pub agent_metadata: Mutex<agents::AgentMetadataCache>,
    pub agent_metadata_path: PathBuf,
    pub(crate) workspace_agent_discovery_started: std::sync::atomic::AtomicBool,
    pub(crate) agent_preparations: Mutex<commands::agent_preparation::AgentPreparations>,
    pub(crate) agent_availability_confirmations: commands::agent_availability::RuntimeEntryStore,
    pub(crate) agent_availability_observation:
        Mutex<commands::agent_availability::AgentAvailabilityObservation>,
    pub(crate) agent_connection_first_discovery:
        Mutex<Option<commands::agent_availability::FirstDiscoveryRecord>>,
    pub agent_connection_first_discovery_path: PathBuf,
    pub agent_availability_refreshing: std::sync::atomic::AtomicBool,
    pub agent_availability_generation: std::sync::atomic::AtomicU64,
    pub(crate) preferences: ConfigurationStore<sdable_core::preferences::PreferenceStore>,
    pub preferences_path: PathBuf,
    pub(crate) runtime: Arc<PreviewController>,
    pub(crate) guide: GuideController,
    pub preview_providers: preview_provider::PreviewProviderRegistry,
    pub execution_registry: Arc<Mutex<ExecutionRegistry>>,
    pub(crate) exit_coordinator: Arc<ExitCoordinator>,
    pub projection_revision: AtomicU64,
    pub projection_invalidation_revision: AtomicU64,
    pub(crate) board_summaries: control_plane::board_summaries::BoardSummaryPublisher,
    pub(crate) session_realtime: control_plane::session_realtime::SessionRealtime,
    pub action_sequence: AtomicU64,
    pub(crate) orchestration_drivers:
        Mutex<BTreeMap<ProjectId, commands::orchestration::DriverSlot>>,
    pub(crate) work_round_observers:
        Mutex<BTreeMap<ProjectId, commands::work_round::observation::Slot>>,
    pub(crate) work_round_executor_waits:
        Mutex<BTreeMap<String, BTreeSet<(ProjectId, sdable_core::authority::ChangeId)>>>,
    pub(crate) startup_executor_resumes:
        Mutex<BTreeMap<String, BTreeMap<(ProjectId, sdable_core::authority::ChangeId), u64>>>,
    pub(crate) startup_resume_in_flight:
        Mutex<BTreeSet<(ProjectId, sdable_core::authority::ChangeId)>>,
    pub(crate) orchestration_executor_waiters:
        Mutex<BTreeMap<(ProjectId, sdable_core::authority::ChangeId), Arc<tokio::sync::Notify>>>,
    pub(crate) action_journal: project_data::ProjectJournals,
    pub(crate) project_data: Mutex<BTreeMap<ProjectId, project_data::ActiveProjectData>>,
    pub(crate) project_removals: Mutex<sdable_core::project_storage::ProjectRemovalStore>,
}

pub(crate) fn next_projection_revision(order: &AtomicU64) -> u64 {
    order
        .fetch_add(1, std::sync::atomic::Ordering::SeqCst)
        .wrapping_add(1)
        .max(1)
}

impl RegistryState {
    pub(crate) fn next_projection_revision(&self) -> u64 {
        next_projection_revision(&self.projection_revision)
    }

    pub(crate) fn publish_change_summaries(
        &self,
        project_id: &ProjectId,
        change_ids: &[sdable_core::authority::ChangeId],
    ) {
        #[cfg(any(test, debug_assertions))]
        crate::control_plane::change::assert_publish_has_no_authority_guard();
        self.board_summaries.publish(self, project_id, change_ids);
    }
}

fn begin_preview_capture(
    app: &tauri::AppHandle,
    project_id: &ProjectId,
    attempt_id: &sdable_core::authority::AttemptId,
    service_id: &sdable_core::runtime::ServiceId,
) -> Result<PreviewCaptureLease, sdable_core::error::ErrorInput> {
    let state = app.state::<RegistryState>();
    Arc::clone(&state.runtime).begin_capture(
        app.clone(),
        project_id.clone(),
        attempt_id.clone(),
        service_id.clone(),
    )
}

fn emit_change_projection_invalidation(state: &RegistryState, project_id: &ProjectId) {
    emit_domain_projection_invalidation(
        state,
        sdable_core::action::ActionDomain::Change,
        project_id.clone(),
        None,
    );
}

fn emit_change_resource_projection_invalidation(
    state: &RegistryState,
    project_id: &ProjectId,
    change_id: &sdable_core::authority::ChangeId,
) {
    emit_domain_projection_invalidation(
        state,
        sdable_core::action::ActionDomain::Change,
        project_id.clone(),
        Some(change_id.as_str().to_owned()),
    );
}

fn emit_session_projection_invalidation(state: &RegistryState, project_id: &ProjectId) {
    emit_domain_projection_invalidation(
        state,
        sdable_core::action::ActionDomain::Session,
        project_id.clone(),
        None,
    );
}

fn emit_preview_projection_invalidation(state: &RegistryState, project_id: &ProjectId) {
    emit_domain_projection_invalidation(
        state,
        sdable_core::action::ActionDomain::Preview,
        project_id.clone(),
        None,
    );
}

#[derive(Debug, Default)]
pub struct ExecutionRegistry {
    pub stopping_projects: BTreeSet<ProjectId>,
    pub(crate) closing_projects: BTreeSet<ProjectId>,
    pub removing_projects: BTreeSet<ProjectId>,
    pub(crate) revising_changes: BTreeSet<(ProjectId, sdable_core::authority::ChangeId)>,
    pub(crate) closing_accepts: BTreeSet<(ProjectId, sdable_core::authority::ChangeId)>,
    pub(crate) cleaning_changes: BTreeSet<(ProjectId, sdable_core::authority::ChangeId)>,
    pub(crate) approved_definitions: BTreeSet<(ProjectId, sdable_core::authority::ChangeId)>,
    pub(crate) project_plan_generations:
        BTreeMap<(ProjectId, sdable_core::session::SessionId), usize>,
    pub(crate) definition_save_owners: BTreeMap<(ProjectId, String), Arc<std::sync::OnceLock<()>>>,
    pub starting_projects: BTreeMap<ProjectId, u32>,
    stopping_changes: BTreeSet<(ProjectId, sdable_core::authority::ChangeId)>,
    starting_changes: BTreeMap<(ProjectId, sdable_core::authority::ChangeId), u32>,
    start_changed: Arc<std::sync::Condvar>,
    start_changed_async: Arc<tokio::sync::Notify>,
}

fn project_admission_conflict(
    project_id: &ProjectId,
    detail: &'static str,
) -> sdable_core::error::ErrorInput {
    let mut error = sdable_core::error::ErrorScope::named("projectControlConflict").message(detail);
    error.context = serde_json::json!({
        "projectId": project_id.as_str(),
        "admissionScope": "project",
    });
    error.into()
}

fn change_admission_conflict(
    project_id: &ProjectId,
    change_id: &sdable_core::authority::ChangeId,
    detail: &'static str,
) -> sdable_core::error::ErrorInput {
    let mut error =
        sdable_core::error::ErrorScope::named("changeAuthorityRejected").message(detail);
    error.context = serde_json::json!({
        "projectId": project_id.as_str(),
        "changeId": change_id.as_str(),
        "admissionScope": "change",
    });
    error.into()
}

impl ExecutionRegistry {
    fn blocks_project_starts(&self, project_id: &ProjectId) -> bool {
        self.stopping_projects.contains(project_id)
            || self.removing_projects.contains(project_id)
            || self.closing_projects.contains(project_id)
    }

    #[cfg(test)]
    fn begin_start(
        &mut self,
        project_id: &ProjectId,
    ) -> Result<(), sdable_core::error::ErrorInput> {
        self.begin_scoped_start(project_id, None)
    }

    fn begin_scoped_start(
        &mut self,
        project_id: &ProjectId,
        change_id: Option<&sdable_core::authority::ChangeId>,
    ) -> Result<(), sdable_core::error::ErrorInput> {
        if self.blocks_project_starts(project_id) {
            return Err(project_admission_conflict(
                project_id,
                "project execution is stopping",
            ));
        }
        if let Some(change_id) = change_id {
            if self
                .revising_changes
                .contains(&(project_id.clone(), change_id.clone()))
            {
                return Err(change_admission_conflict(
                    project_id,
                    change_id,
                    "Definition projection is in progress",
                ));
            }
            if self.is_change_stopping(project_id, change_id) {
                return Err(change_admission_conflict(
                    project_id,
                    change_id,
                    "change execution is stopping",
                ));
            }
            if self
                .cleaning_changes
                .contains(&(project_id.clone(), change_id.clone()))
            {
                return Err(change_admission_conflict(
                    project_id,
                    change_id,
                    "Change cleanup is in progress",
                ));
            }
            *self
                .starting_changes
                .entry((project_id.clone(), change_id.clone()))
                .or_default() += 1;
        }
        *self
            .starting_projects
            .entry(project_id.clone())
            .or_default() += 1;
        Ok(())
    }

    #[cfg(test)]
    fn finish_start(&mut self, project_id: &ProjectId) {
        self.finish_scoped_start(project_id, None);
    }

    fn finish_scoped_start(
        &mut self,
        project_id: &ProjectId,
        change_id: Option<&sdable_core::authority::ChangeId>,
    ) {
        if let Some(change_id) = change_id {
            let key = (project_id.clone(), change_id.clone());
            if let Some(count) = self.starting_changes.get_mut(&key) {
                *count = count.saturating_sub(1);
                if *count == 0 {
                    self.starting_changes.remove(&key);
                }
            }
        }
        if let Some(count) = self.starting_projects.get_mut(project_id) {
            *count = count.saturating_sub(1);
            if *count == 0 {
                self.starting_projects.remove(project_id);
            }
        }
        self.start_changed.notify_all();
        self.start_changed_async.notify_waiters();
    }

    fn project_stop_admission(
        &self,
        project_id: &ProjectId,
    ) -> Result<(), sdable_core::error::ErrorInput> {
        if self.closing_projects.contains(project_id)
            && !self.removing_projects.contains(project_id)
        {
            return Err("project close is already in progress".into());
        }
        if self
            .revising_changes
            .iter()
            .any(|(project, _)| project == project_id)
        {
            return Err("a Definition revision is being applied".into());
        }
        if self
            .stopping_changes
            .iter()
            .any(|(project, _)| project == project_id)
        {
            return Err("a Change execution is already stopping".into());
        }
        if self.stopping_projects.contains(project_id) {
            return Err("project execution is already stopping".into());
        }
        Ok(())
    }

    fn begin_stop(&mut self, project_id: &ProjectId) -> Result<(), sdable_core::error::ErrorInput> {
        self.project_stop_admission(project_id)?;
        self.stopping_projects.insert(project_id.clone());
        Ok(())
    }

    fn finish_stop(&mut self, project_id: &ProjectId) {
        self.stopping_projects.remove(project_id);
    }

    pub(crate) fn is_removing(&self, project_id: &ProjectId) -> bool {
        self.removing_projects.contains(project_id)
    }

    pub(crate) fn mark_removing(&mut self, project_id: &ProjectId) {
        self.removing_projects.insert(project_id.clone());
    }

    pub(crate) fn finish_removing(&mut self, project_id: &ProjectId) {
        self.removing_projects.remove(project_id);
    }

    fn has_starts(&self, project_id: &ProjectId) -> bool {
        self.starting_projects
            .get(project_id)
            .is_some_and(|count| *count > 0)
    }

    fn is_change_stopping(
        &self,
        project: &ProjectId,
        change: &sdable_core::authority::ChangeId,
    ) -> bool {
        self.stopping_changes
            .contains(&(project.clone(), change.clone()))
    }

    fn begin_change_stop(
        &mut self,
        project: &ProjectId,
        change: &sdable_core::authority::ChangeId,
    ) -> Result<(), sdable_core::error::ErrorInput> {
        self.begin_change_stop_for(project, change, false)
    }

    fn begin_change_cleanup_stop(
        &mut self,
        project: &ProjectId,
        change: &sdable_core::authority::ChangeId,
    ) -> Result<(), sdable_core::error::ErrorInput> {
        self.begin_change_stop_for(project, change, true)
    }

    fn begin_change_stop_for(
        &mut self,
        project: &ProjectId,
        change: &sdable_core::authority::ChangeId,
        resume_cleanup: bool,
    ) -> Result<(), sdable_core::error::ErrorInput> {
        if self
            .revising_changes
            .contains(&(project.clone(), change.clone()))
        {
            return Err(change_admission_conflict(
                project,
                change,
                "a Definition revision is being applied",
            ));
        }
        if !resume_cleanup
            && self
                .cleaning_changes
                .contains(&(project.clone(), change.clone()))
        {
            return Err(change_admission_conflict(
                project,
                change,
                "Change cleanup is already in progress",
            ));
        }
        if self.blocks_project_starts(project) {
            return Err(project_admission_conflict(
                project,
                "project execution is stopping",
            ));
        }
        if !self
            .stopping_changes
            .insert((project.clone(), change.clone()))
        {
            return Err(change_admission_conflict(
                project,
                change,
                "change execution is already stopping",
            ));
        }
        Ok(())
    }

    fn finish_change_stop(
        &mut self,
        project: &ProjectId,
        change: &sdable_core::authority::ChangeId,
    ) {
        self.stopping_changes
            .remove(&(project.clone(), change.clone()));
    }

    fn has_change_starts(
        &self,
        project: &ProjectId,
        change: &sdable_core::authority::ChangeId,
    ) -> bool {
        self.starting_changes
            .get(&(project.clone(), change.clone()))
            .is_some_and(|n| *n > 0)
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectView {
    pub id: sdable_core::ProjectId,
    pub name: String,
    pub source_path: PathBuf,
    pub sdable_path: PathBuf,
    pub management_path: PathBuf,
    pub git_status: sdable_core::GitStatus,
    pub available: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectDropPayload {
    pub path: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentTurnResult {
    pub turn: sdable_core::session::AgentTurn,
    pub session: sdable_core::session::AgentSession,
    pub transcript: AgentEventPage,
    pub event_count: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentTurnStartedPayload {
    pub stream_session_id: String,
    pub session_id: String,
    pub started_at_ms: u64,
    pub session: sdable_core::session::AgentSession,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentTurnFinishedPayload {
    pub stream_session_id: String,
    pub session_id: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentSessionEstablishedPayload {
    pub stream_session_id: String,
    pub session: sdable_core::session::AgentSession,
    pub page: crate::AgentEventPage,
    pub event_count: usize,
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ExecutionReadinessBlocker {
    ServiceNotReady,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectExecutionReadiness {
    pub checks: Vec<sdable_core::checks::CheckItem>,
    pub eligible: bool,
    pub blockers: Vec<ExecutionReadinessBlocker>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApproveAndRunResult {
    pub change: ChangeRecord,
    pub services: Vec<sdable_core::runtime::AttemptServiceBinding>,
    pub session_id: sdable_core::session::SessionId,
}

#[derive(Debug, Clone, Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResumeChangeExecutionResult {
    pub change: ChangeRecord,
    pub services: Vec<sdable_core::runtime::AttemptServiceBinding>,
    pub session_id: sdable_core::session::SessionId,
}

#[derive(Debug, Clone, Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReworkChangeResult {
    pub change: ChangeRecord,
}

#[derive(Debug, Clone, Serialize, serde::Deserialize)]
#[serde(untagged)]
pub enum ChangeStartResult {
    Started(ResumeChangeExecutionResult),
    Committed(ReworkChangeResult),
}

impl ChangeStartResult {
    pub(crate) fn change(&self) -> &ChangeRecord {
        match self {
            Self::Started(result) => &result.change,
            Self::Committed(result) => &result.change,
        }
    }
}

#[derive(Debug, Clone, Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StopProjectExecutionFailure {
    pub target: String,
    pub resource_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub service_id: Option<String>,
    pub error: String,
    pub diagnostic: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StopProjectExecutionPending {
    pub target: String,
    pub resource_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub service_id: Option<String>,
    pub notice: String,
}

#[derive(Debug, Clone, Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StopProjectExecutionResult {
    pub stopped_change_count: usize,
    pub stopped_runtime_count: usize,
    pub cancelled_turn_count: usize,
    pub stopped_changes: Vec<ChangeRecord>,
    pub stopped_runtimes: Vec<sdable_core::runtime::AttemptServiceBinding>,
    pub cancelled_turn_session_ids: Vec<String>,
    pub released_transport_session_ids: Vec<String>,
    pub preserved_session_ids: Vec<String>,
    pub failures: Vec<StopProjectExecutionFailure>,
    pub pending: Vec<StopProjectExecutionPending>,
}

impl From<&Project> for ProjectView {
    fn from(project: &Project) -> Self {
        Self {
            id: project.id.clone(),
            name: project.name.clone(),
            source_path: project.source_path.clone(),
            sdable_path: project.sdable_path.clone(),
            management_path: project.management_path.clone(),
            git_status: project.git_status.clone(),
            available: project.source_path.is_dir(),
        }
    }
}

mod commands;

#[cfg(feature = "native-acceptance-test-support")]
mod agent_upgrade_probe;
mod app_bootstrap;
mod app_initialization;
#[cfg(any(
    feature = "native-acceptance-test-support",
    feature = "definition-command-test-support"
))]
mod isolated_host;
#[cfg(feature = "native-acceptance-test-support")]
pub use agent_upgrade_probe::run_agent_upgrade;
#[cfg(target_os = "macos")]
mod macos_quit;
mod project_data;
pub use app_bootstrap::run;

#[cfg(feature = "definition-command-test-support")]
pub use commands::definition_command_probe;

#[cfg(feature = "definition-command-test-support")]
pub use commands::native_release_observation_probe;
