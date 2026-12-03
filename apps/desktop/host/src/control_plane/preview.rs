mod bundle_usage;
pub(crate) mod environment;
mod native_release;
pub(crate) mod observations;
pub(crate) mod progress;
mod runtime_commits;
pub(crate) mod stopping;
mod web_control;
pub(crate) use bundle_usage::{occupied_bundle_ids, occupied_component_ids};
pub(crate) use web_control::{PreviewAgentOwner, PreviewTakeover};

use sdable_core::action::ActionDomain;
use sdable_core::error::ErrorInput;
use sdable_core::{
    ProjectId,
    authority::AttemptId,
    runtime::{RuntimeStore, ServiceId},
    runtime_instance::ServiceRuntimeRef,
};
use serde::Serialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
};
use tauri::{Emitter, Manager};

use super::projection_events::emit_domain_projection_invalidation;

pub(crate) struct PreviewController {
    stores: super::project_files::ProjectFiles<RuntimeStore>,
    activities: Mutex<BTreeMap<ServiceRuntimeRef, PreviewActivityState>>,
    operations: Mutex<BTreeMap<ServiceRuntimeRef, Arc<Mutex<()>>>>,
    activity_sequence: AtomicU64,
    prepared_workspaces: Mutex<BTreeMap<(ProjectId, AttemptId), sdable_core::runtime::WorkspacePreparationBasis>>,
    resource_access: super::resource_access::ResourceAccess<(ProjectId, AttemptId)>,
    lifecycle: Arc<Mutex<BTreeSet<AttemptId>>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum PreviewConsumerKind {
    Viewer,
    AgentCapture,
}

#[derive(Debug, Clone, Default)]
struct PreviewActivityState {
    viewers: BTreeSet<String>,
    automation: Option<(String, PreviewConsumerKind)>,
    agent_owner: Option<PreviewAgentOwner>,
    takeover: Option<PreviewTakeover>,
    native_releases: BTreeMap<String, Arc<native_release::NativeRelease>>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PreviewActivitySnapshot {
    pub viewer_count: usize,
    pub automation: Option<PreviewConsumerKind>,
    pub takeover_pending: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct PreviewCaptureActivityPayload {
    project_id: String,
    attempt_id: String,
    service_id: String,
    active: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct PreviewActivityPayload {
    project_id: String,
    attempt_id: String,
    service_id: String,
    activity: PreviewActivitySnapshot,
}

pub(crate) struct PreviewCaptureLease {
    controller: Arc<PreviewController>,
    app: tauri::AppHandle,
    project_id: ProjectId,
    attempt_id: AttemptId,
    service_id: ServiceId,
    lease_id: String,
    release_on_drop: bool,
    native_release: Option<Arc<native_release::NativeRelease>>,
}

impl Drop for PreviewCaptureLease {
    fn drop(&mut self) {
        if self.defer_retained_native() {
            return;
        }
        if self.release_on_drop
            && self
                .controller
                .release_activity(&self.instance_ref(), &self.lease_id)
        {
            let _ = self.app.emit(
                "sdable-preview-capture-activity",
                PreviewCaptureActivityPayload {
                    project_id: self.project_id.as_str().to_string(),
                    attempt_id: self.attempt_id.as_str().to_string(),
                    service_id: self.service_id.as_str().to_string(),
                    active: false,
                },
            );
            self.controller
                .emit_activity(&self.app, &self.project_id, &self.instance_ref());
            let state = self.app.state::<crate::RegistryState>();
            emit_domain_projection_invalidation(
                &state,
                ActionDomain::Preview,
                self.project_id.clone(),
                Some(self.attempt_id.as_str().to_string()),
            );
        }
    }
}

impl PreviewCaptureLease {
    pub(crate) fn bind_target(
        &self,
        binding: sdable_core::runtime::AttemptServiceBinding,
    ) -> Result<super::preview_target::PreviewControlTarget, ErrorInput> {
        if binding.project_id != self.project_id
            || binding.attempt_id != self.attempt_id
            || binding.service_id != self.service_id
        {
            return Err("Preview target does not belong to this lease".into());
        }
        Ok(super::preview_target::PreviewControlTarget::new(
            binding,
            self.lease_id.clone(),
        ))
    }

    fn instance_ref(&self) -> ServiceRuntimeRef {
        ServiceRuntimeRef::new(self.attempt_id.clone(), self.service_id.clone())
    }
}

pub(crate) struct PreviewLifecycleLease {
    active: Arc<Mutex<BTreeSet<AttemptId>>>,
    attempt: AttemptId,
}
impl Drop for PreviewLifecycleLease {
    fn drop(&mut self) {
        if let Ok(mut active) = self.active.lock() {
            active.remove(&self.attempt);
        }
    }
}

impl PreviewController {
    pub(crate) fn begin_lifecycle(
        &self,
        attempt: &AttemptId,
    ) -> Result<PreviewLifecycleLease, ErrorInput> {
        self.begin_runtime_operation(attempt, true, || Ok(true))?
            .ok_or_else(|| "Preview lifecycle request was not admitted".into())
    }

    pub(crate) fn begin_stop_lifecycle(
        &self,
        attempt: &AttemptId,
    ) -> Result<PreviewLifecycleLease, ErrorInput> {
        self.begin_runtime_operation(attempt, false, || Ok(true))?
            .ok_or_else(|| "Preview lifecycle request was not admitted".into())
    }

    pub(crate) fn begin_stop_lifecycle_if(
        &self,
        attempt: &AttemptId,
        admit: impl FnOnce() -> Result<bool, ErrorInput>,
    ) -> Result<Option<PreviewLifecycleLease>, ErrorInput> {
        self.begin_runtime_operation(attempt, false, admit)
    }

    pub(crate) fn with_runtime_observation<T>(
        &self,
        attempt: &AttemptId,
        observe: impl FnOnce() -> Result<T, ErrorInput>,
    ) -> Result<Option<T>, ErrorInput> {
        let active = self
            .lifecycle
            .lock()
            .map_err(|_| "Preview lifecycle lock poisoned")?;
        if active.contains(attempt) {
            return Ok(None);
        }
        observe().map(Some)
    }

    fn begin_runtime_operation(
        &self,
        attempt: &AttemptId,
        require_idle: bool,
        admit: impl FnOnce() -> Result<bool, ErrorInput>,
    ) -> Result<Option<PreviewLifecycleLease>, ErrorInput> {
        let mut active = self
            .lifecycle
            .lock()
            .map_err(|_| "Preview lifecycle lock poisoned")?;
        if active.contains(attempt) {
            return Err("Preview lifecycle operation is in progress".into());
        }
        if !admit()? {
            return Ok(None);
        }
        let mut activities = self
            .activities
            .lock()
            .map_err(|_| "Preview activity lock poisoned")?;
        if require_idle
            && activities.iter().any(|(instance, activity)| {
                &instance.attempt_id == attempt
                    && (activity.automation.is_some()
                        || activity.takeover.is_some()
                        || !activity.native_releases.is_empty())
            })
        {
            return Err("Disconnect Preview automation before changing its runtime".into());
        }
        active.insert(attempt.clone());
        if !require_idle {
            activities.retain(|instance, activity| {
                if &instance.attempt_id != attempt {
                    return true;
                }
                activity.viewers.clear();
                activity.automation = None;
                activity.agent_owner = None;
                activity.takeover = None;
                for release in activity.native_releases.values() {
                    release.request();
                }
                !activity.native_releases.is_empty()
            });
        }
        Ok(Some(PreviewLifecycleLease {
            active: self.lifecycle.clone(),
            attempt: attempt.clone(),
        }))
    }

    pub(crate) fn lifecycle_active(&self, attempt: &AttemptId) -> bool {
        self.lifecycle
            .lock()
            .map(|active| active.contains(attempt))
            .unwrap_or(true)
    }

    pub(crate) fn with_instance_operation<T>(
        &self,
        instance: &ServiceRuntimeRef,
        operation: impl FnOnce() -> Result<T, ErrorInput>,
    ) -> Result<T, ErrorInput> {
        self.try_with_instance_operation(instance, operation)?
            .ok_or_else(|| {
                "Preview instance has an operation in progress; retry after it completes".into()
            })
    }

    pub(crate) fn try_with_instance_operation<T>(
        &self,
        instance: &ServiceRuntimeRef,
        operation: impl FnOnce() -> Result<T, ErrorInput>,
    ) -> Result<Option<T>, ErrorInput> {
        let gate = self
            .operations
            .lock()
            .map_err(|_| "Preview operation map lock poisoned")?
            .entry(instance.clone())
            .or_default()
            .clone();
        let _guard = match gate.try_lock() {
            Ok(guard) => guard,
            Err(std::sync::TryLockError::WouldBlock) => return Ok(None),
            Err(std::sync::TryLockError::Poisoned(_)) => {
                return Err("Preview instance operation lock poisoned".into());
            }
        };
        operation().map(Some)
    }

    pub(crate) fn append_control_capture(
        &self,
        target: &super::preview_target::PreviewControlTarget,
        active_attempt: &AttemptId,
        capture: sdable_core::runtime::PreviewCapture,
    ) -> Result<(), ErrorInput> {
        let activities = self
            .activities
            .lock()
            .map_err(|_| "Preview Controller activity lock poisoned")?;
        if !activities
            .get(&target.instance())
            .filter(|state| {
                state.takeover.is_none()
                    && !state
                        .native_releases
                        .get(target.lease_id())
                        .is_some_and(|release| release.requested())
            })
            .and_then(|state| state.automation.as_ref())
            .is_some_and(|(id, _)| id == &target.lease_id)
        {
            return Err("Preview control lease has ended; Capture was not recorded".into());
        }
        self.update_store(target.project_id(), |store| {
            let instance = target.instance();
            let binding = store
                .binding(&instance.attempt_id, &instance.service_id)
                .ok_or("Bound Preview runtime no longer exists")?;
            target.validate(active_attempt, &binding)?;
            let basis = store
                .runtime_basis(&binding.attempt_id)
                .filter(|basis| {
                    basis.project_id == binding.project_id
                        && basis.change_id == binding.change_id
                        && basis.runtime_revision == binding.runtime_revision
                        && basis.digest == binding.runtime_basis_digest
                })
                .ok_or("Capture source runtime basis no longer matches its generation")?;
            let service = basis
                .effective_services
                .iter()
                .find(|service| service.id == binding.service_id)
                .ok_or("Capture source Service is absent from its frozen basis")?;
            store.register_capture(sdable_core::runtime::RegisteredPreviewCapture {
                project_id: binding.project_id,
                change_id: binding.change_id,
                attempt_id: binding.attempt_id,
                source_service_id: binding.service_id,
                source_runtime_revision: Some(binding.runtime_revision),
                source_runtime_basis_digest: Some(binding.runtime_basis_digest),
                source_bundle: Some(service.bundle.clone()),
                capture,
            })?;
            Ok(())
        })?;
        Ok(())
    }

    pub(crate) fn validate_control(
        &self,
        target: &super::preview_target::PreviewControlTarget,
    ) -> Result<(), ErrorInput> {
        let lifecycle = self
            .lifecycle
            .lock()
            .map_err(|_| "Preview lifecycle lock poisoned")?;
        if lifecycle.contains(&target.instance().attempt_id) {
            return Err("Preview lifecycle operation is in progress".into());
        }
        let activities = self
            .activities
            .lock()
            .map_err(|_| "Preview Controller activity lock poisoned")?;
        if activities
            .get(&target.instance())
            .filter(|state| {
                state.takeover.is_none()
                    && !state
                        .native_releases
                        .get(target.lease_id())
                        .is_some_and(|release| release.requested())
            })
            .and_then(|state| state.automation.as_ref())
            .is_some_and(|(id, _)| id == &target.lease_id)
        {
            Ok(())
        } else {
            Err("Preview control lease has ended; reconnect before operating".into())
        }
    }

    pub(crate) fn new() -> Self {
        Self {
            stores: Default::default(),
            activities: Mutex::new(BTreeMap::new()),
            operations: Mutex::new(BTreeMap::new()),
            activity_sequence: AtomicU64::new(0),
            prepared_workspaces: Mutex::new(BTreeMap::new()),
            resource_access: Default::default(),
            lifecycle: Arc::default(),
        }
    }
    pub(crate) fn restore_workspace_preparations(&self, project: &ProjectId, store: &RuntimeStore) -> Result<(), ErrorInput> {
        let mut prepared = self.prepared_workspaces.lock().map_err(|_| "Workspace preparation owner lock poisoned")?;
        prepared.retain(|(owner, _), _| owner != project);
        for run in store.workspace_preparations(project) {
            if let Some(basis) = Self::successful_workspace_preparation(&run) {
                prepared.insert((project.clone(), run.attempt_id), basis);
            }
        }
        Ok(())
    }

    fn successful_workspace_preparation(run: &sdable_core::runtime::WorkspacePreparation) -> Option<sdable_core::runtime::WorkspacePreparationBasis> {
        use sdable_core::runtime::WorkspacePreparationStatus::{Skipped, Succeeded};
        matches!(run.status, Succeeded | Skipped).then(|| run.workspace_basis.clone()).flatten()
    }

    pub(crate) fn observe_workspace_preparation(&self, run: &sdable_core::runtime::WorkspacePreparation) -> Result<(), ErrorInput> {
        let mut prepared = self.prepared_workspaces.lock().map_err(|_| "Workspace preparation owner lock poisoned")?;
        let key = (run.project_id.clone(), run.attempt_id.clone());
        if let Some(basis) = Self::successful_workspace_preparation(run) {
            prepared.insert(key, basis);
        } else {
            prepared.remove(&key);
        }
        Ok(())
    }

    pub(crate) fn require_workspace_preparation(
        &self, project: &ProjectId, attempt: &AttemptId, basis: &sdable_core::runtime::WorkspacePreparationBasis,
    ) -> Result<(), ErrorInput> {
        let prepared = self.prepared_workspaces.lock().map_err(|_| "Workspace preparation owner lock poisoned")?;
        if prepared.get(&(project.clone(), attempt.clone())) != Some(basis) {
            return Err("Workspace preparation is incomplete; resume the Change before starting an Agent".into());
        }
        Ok(())
    }

    #[cfg(test)]
    pub(crate) fn register(&self, project: &ProjectId, path: PathBuf) -> Result<(), ErrorInput> {
        self.stores.register(project, path)
    }
    pub(crate) fn register_with_lifecycle(
        &self,
        project: &ProjectId,
        path: PathBuf,
        lifecycle: std::sync::Arc<super::project_handle::ProjectLifecycle>,
    ) -> Result<(), ErrorInput> {
        self.stores
            .register_with_lifecycle(project, path, lifecycle)
    }
    pub(crate) fn recovery_snapshot(
        &self,
        project: &ProjectId,
        lifecycle: &std::sync::Arc<super::project_handle::ProjectLifecycle>,
    ) -> Result<RuntimeStore, ErrorInput> {
        self.stores.recovery_refresh(project, lifecycle)
    }
    pub(crate) fn recovery_update<T>(
        &self,
        project: &ProjectId,
        lifecycle: &std::sync::Arc<super::project_handle::ProjectLifecycle>,
        update: impl FnOnce(&mut RuntimeStore) -> Result<T, ErrorInput>,
    ) -> Result<T, ErrorInput> {
        self.stores.recovery_update(project, lifecycle, update)
    }
    pub(crate) fn snapshot_for_recovery(
        &self,
        project: &ProjectId,
        recovery: Option<&std::sync::Arc<super::project_handle::ProjectLifecycle>>,
    ) -> Result<RuntimeStore, ErrorInput> {
        match recovery {
            Some(recovery) => self.recovery_snapshot(project, recovery),
            None => self.snapshot(project),
        }
    }
    pub(crate) fn update_for_recovery<T>(
        &self,
        project: &ProjectId,
        recovery: Option<&std::sync::Arc<super::project_handle::ProjectLifecycle>>,
        update: impl FnOnce(&mut RuntimeStore) -> Result<T, ErrorInput>,
    ) -> Result<T, ErrorInput> {
        match recovery {
            Some(recovery) => self.recovery_update(project, recovery, update),
            None => self.update_store(project, update),
        }
    }
    pub(crate) fn remove(&self, project: &ProjectId) -> Result<(), ErrorInput> {
        self.stores.remove(project)
    }
    pub(crate) fn snapshot(&self, project: &ProjectId) -> Result<RuntimeStore, ErrorInput> {
        self.stores.snapshot(project)
    }
    pub(crate) fn snapshot_with_continuation(
        &self,
        project: &ProjectId,
        permit: &super::project_handle::ProjectContinuation,
    ) -> Result<RuntimeStore, ErrorInput> {
        self.stores.snapshot_with_continuation(project, permit)
    }
    pub(crate) fn all_snapshots(&self) -> Result<Vec<RuntimeStore>, ErrorInput> {
        self.stores.all_snapshots()
    }
    pub(crate) fn update_store<T>(
        &self,
        project: &ProjectId,
        update: impl FnOnce(&mut RuntimeStore) -> Result<T, ErrorInput>,
    ) -> Result<T, ErrorInput> {
        self.stores.update(project, update)
    }

    pub(crate) fn update_with_continuation<T>(
        &self,
        project: &ProjectId,
        permit: &super::project_handle::ProjectContinuation,
        update: impl FnOnce(&mut RuntimeStore) -> Result<T, ErrorInput>,
    ) -> Result<T, ErrorInput> {
        self.stores
            .update_with_continuation(project, permit, update)
    }

    pub(crate) fn begin_capture(
        self: Arc<Self>,
        app: tauri::AppHandle,
        project_id: ProjectId,
        attempt_id: AttemptId,
        service_id: ServiceId,
    ) -> Result<PreviewCaptureLease, ErrorInput> {
        let instance = ServiceRuntimeRef::new(attempt_id.clone(), service_id.clone());
        let runtime_root = app
            .state::<crate::RegistryState>()
            .project_preview_runtime(&project_id)
            .map_err(sdable_core::error::ErrorInput::message)?;
        let lease_id = self.acquire_activity(
            &runtime_root,
            &project_id,
            &instance,
            PreviewConsumerKind::AgentCapture,
        )?;
        let _ = app.emit(
            "sdable-preview-capture-activity",
            PreviewCaptureActivityPayload {
                project_id: project_id.as_str().to_string(),
                attempt_id: attempt_id.as_str().to_string(),
                service_id: service_id.as_str().to_string(),
                active: true,
            },
        );
        self.emit_activity(&app, &project_id, &instance);
        let state = app.state::<crate::RegistryState>();
        emit_domain_projection_invalidation(
            &state,
            ActionDomain::Preview,
            project_id.clone(),
            Some(attempt_id.as_str().to_string()),
        );
        Ok(PreviewCaptureLease {
            controller: self,
            app,
            project_id,
            attempt_id,
            service_id,
            lease_id,
            release_on_drop: true,
            native_release: None,
        })
    }

    pub(crate) fn acquire_activity(
        &self,
        runtime_root: &std::path::Path,
        project: &ProjectId,
        instance: &ServiceRuntimeRef,
        consumer: PreviewConsumerKind,
    ) -> Result<String, ErrorInput> {
        let lifecycle = self
            .lifecycle
            .lock()
            .map_err(|_| "Preview lifecycle lock poisoned")?;
        if lifecycle.contains(&instance.attempt_id) {
            return Err("Preview lifecycle operation is in progress".into());
        }
        crate::attempt_runtime_removal::ensure_not_removing(
            runtime_root,
            project,
            &instance.attempt_id,
        )?;
        let lease_id = format!(
            "preview-lease-{}-{}",
            std::process::id(),
            self.activity_sequence.fetch_add(1, Ordering::Relaxed)
        );
        let mut activities = self
            .activities
            .lock()
            .map_err(|_| "Preview Controller activity lock poisoned")?;
        let state = activities.entry(instance.clone()).or_default();
        match consumer {
            PreviewConsumerKind::Viewer => {
                state.viewers.insert(lease_id.clone());
            }
            PreviewConsumerKind::AgentCapture => {
                if state.automation.is_some()
                    || state.takeover.is_some()
                    || !state.native_releases.is_empty()
                {
                    return Err(ErrorInput::message(
                        "Preview automation is already using this Attempt; wait for it to finish"
                            .to_string(),
                    ));
                }
                state.automation = Some((lease_id.clone(), consumer));
            }
        }
        Ok(lease_id)
    }

    pub(crate) fn release_activity(&self, instance: &ServiceRuntimeRef, lease_id: &str) -> bool {
        let Ok(mut activities) = self.activities.lock() else {
            return false;
        };
        let Some(state) = activities.get_mut(instance) else {
            return false;
        };
        let removed_viewer = state.viewers.remove(lease_id);
        let removed_automation = state
            .automation
            .as_ref()
            .is_some_and(|(active_id, _)| active_id == lease_id);
        if removed_automation {
            state.automation = None;
            state.agent_owner = None;
        }
        let removed = removed_viewer || removed_automation;
        if state.viewers.is_empty()
            && state.automation.is_none()
            && state.takeover.is_none()
            && state.native_releases.is_empty()
        {
            activities.remove(instance);
        }
        removed
    }

    pub(crate) fn release_activity_by_lease(
        &self,
        attempt: &AttemptId,
        requested_service: Option<&ServiceId>,
        lease_id: &str,
    ) -> Result<Option<ServiceRuntimeRef>, ErrorInput> {
        let instance = self
            .activities
            .lock()
            .map_err(|_| "Preview Controller activity lock poisoned")?
            .iter()
            .find(|(instance, activity)| {
                &instance.attempt_id == attempt
                    && requested_service.is_none_or(|service| service == &instance.service_id)
                    && (activity.viewers.contains(lease_id)
                        || activity
                            .automation
                            .as_ref()
                            .is_some_and(|(id, _)| id == lease_id))
            })
            .map(|(instance, _)| instance.clone());
        Ok(instance.filter(|instance| self.release_activity(instance, lease_id)))
    }

    pub(crate) fn activity(&self, instance: &ServiceRuntimeRef) -> PreviewActivitySnapshot {
        self.activities
            .lock()
            .ok()
            .and_then(|activities| activities.get(instance).cloned())
            .map(|state| PreviewActivitySnapshot {
                viewer_count: state.viewers.len(),
                automation: state.automation.map(|(_, consumer)| consumer).or_else(|| {
                    state
                        .takeover
                        .as_ref()
                        .map(|_| PreviewConsumerKind::AgentCapture)
                }),
                takeover_pending: state.takeover.is_some(),
            })
            .unwrap_or(PreviewActivitySnapshot {
                viewer_count: 0,
                automation: None,
                takeover_pending: false,
            })
    }

    pub(crate) fn emit_activity(
        &self,
        app: &tauri::AppHandle,
        project_id: &ProjectId,
        instance: &ServiceRuntimeRef,
    ) {
        let _ = app.emit(
            "sdable-preview-activity",
            PreviewActivityPayload {
                project_id: project_id.as_str().to_string(),
                attempt_id: instance.attempt_id.as_str().to_string(),
                service_id: instance.service_id.as_str().to_string(),
                activity: self.activity(instance),
            },
        );
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod preparation_tests;

#[cfg(test)]
mod capture_projection_tests;

#[cfg(test)]
mod lifecycle_tests;
