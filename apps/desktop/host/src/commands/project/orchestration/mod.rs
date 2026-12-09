use super::*;
mod current_projection;
mod driver;
pub(crate) mod human_play;
pub(super) mod preparation;
use driver::drive;
use sdable_core::{
    error::{ErrorInput, ErrorScope, ScopedError},
    orchestration::*,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    time::Duration,
};
use tauri::Manager;
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
enum WorkerKey {
    Start(String),
    Accept(String),
    HumanPlay(sdable_core::authority::ChangeId),
}

static NEXT_ACTIVATION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

fn next_activation() -> u64 {
    NEXT_ACTIVATION.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

pub(crate) struct DriverSlot {
    activation: u64,
    active: bool,
    dirty: bool,
    candidates_dirty: bool,
    changed: BTreeSet<sdable_core::authority::ChangeId>,
    queue: Option<std::sync::Arc<OrchestrationSnapshot>>,
    ready: BTreeMap<sdable_core::authority::ChangeId, (Option<u64>, u64)>,
    pub(crate) failure: Option<ScopedError>,
    observed: BTreeMap<String, String>,
    in_flight: BTreeSet<WorkerKey>,
    wake: std::sync::Arc<tokio::sync::Notify>,
    paused: bool,
}
impl DriverSlot {
    fn fail(&mut self, error: ScopedError) {
        self.paused = true;
        self.failure = Some(error);
    }
}

impl Default for DriverSlot {
    fn default() -> Self {
        Self {
            activation: next_activation(),
            active: false,
            dirty: false,
            candidates_dirty: false,
            changed: BTreeSet::new(),
            queue: None,
            ready: BTreeMap::new(),
            failure: None,
            observed: BTreeMap::new(),
            in_flight: BTreeSet::new(),
            wake: std::sync::Arc::new(tokio::sync::Notify::new()),
            paused: true,
        }
    }
}
#[cfg(any(test, feature = "definition-command-test-support"))]
fn slots_paused(
    slots: &std::sync::Mutex<BTreeMap<ProjectId, DriverSlot>>,
    project: &ProjectId,
) -> Result<bool, ErrorInput> {
    Ok(slots
        .lock()
        .map_err(|_| "Orchestration driver lock poisoned")?
        .get(project)
        .is_none_or(|slot| slot.paused))
}
#[cfg(feature = "definition-command-test-support")]
pub(crate) fn instance_paused(
    state: &RegistryState,
    project: &ProjectId,
) -> Result<bool, ErrorInput> {
    slots_paused(&state.orchestration_drivers, project)
}
#[cfg(test)]
fn slot_activation(
    slots: &std::sync::Mutex<BTreeMap<ProjectId, DriverSlot>>,
    project: &ProjectId,
) -> Result<Option<u64>, ErrorInput> {
    Ok(slots
        .lock()
        .map_err(|_| "Orchestration driver lock poisoned")?
        .get(project)
        .map(|slot| slot.activation))
}
fn activation_slot<'a>(
    slots: &'a mut BTreeMap<ProjectId, DriverSlot>,
    project: &ProjectId,
    activation: u64,
) -> Option<&'a mut DriverSlot> {
    slots
        .get_mut(project)
        .filter(|slot| slot.activation == activation)
}

#[cfg(test)]
fn set_slots_paused(
    slots: &std::sync::Mutex<BTreeMap<ProjectId, DriverSlot>>,
    project: &ProjectId,
    paused: bool,
) -> Result<(), ErrorInput> {
    slots
        .lock()
        .map_err(|_| "Orchestration driver lock poisoned")?
        .entry(project.clone())
        .or_default()
        .paused = paused;
    Ok(())
}
fn instance_activation(state: &RegistryState, project: &ProjectId) -> Result<u64, ErrorInput> {
    Ok(state
        .orchestration_drivers
        .lock()
        .map_err(|_| "Orchestration driver lock poisoned")?
        .entry(project.clone())
        .or_default()
        .activation)
}
fn set_instance_state(
    state: &RegistryState,
    project: &ProjectId,
    activation: u64,
    paused: bool,
    clear_failure: bool,
) {
    if let Ok(mut slots) = state.orchestration_drivers.lock()
        && let Some(slot) = activation_slot(&mut slots, project, activation)
    {
        slot.paused = paused;
        if clear_failure {
            slot.failure = None;
        }
    }
}
fn reset_instance(slots: &std::sync::Mutex<BTreeMap<ProjectId, DriverSlot>>, project: &ProjectId) {
    if let Ok(mut slots) = slots.lock()
        && let Some(slot) = slots.remove(project)
    {
        slot.wake.notify_one();
    }
}
fn now() -> Result<u64, ErrorInput> {
    Ok(std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_millis()
        .try_into()?)
}
fn command(_state: &RegistryState) -> String {
    format!("orchestration:{}", uuid::Uuid::new_v4())
}

pub(super) fn validate_admitted(
    state: &RegistryState,
    op: &AdmittedOperation,
    project: &ProjectId,
    change: &sdable_core::authority::ChangeId,
    id: &str,
    basis: &serde_json::Value,
    kind: OperationKind,
) -> Result<(), ErrorInput> {
    if state
        .orchestration_drivers
        .lock()
        .map_err(|_| "Orchestration driver lock poisoned")?
        .get(project)
        .is_some_and(|s| s.failure.is_some())
    {
        return Err("Orchestration is fenced after a read or write failure".into());
    }
    if !matches!(op.operation().source, OperationSource::Delegation { .. }) {
        return Err("Human work cannot authorize delegated operations".into());
    }
    if op.link().kind != kind {
        return Err("Delegated operation kind does not match the original owner".into());
    }
    if op.project() != project
        || op.change() != change
        || op.link().id != id
        || &op.link().basis != basis
    {
        return Err("Delegated operation does not match exact request".into());
    }
    state.change.authority.read_owned(project, |repo| {
        repo.with_read_snapshot(|repo| {
            let persisted = repo
                .orchestration_read()
                .orchestration_operation(id)?
                .ok_or("Original delegated admission is missing")?;
            if persisted != *op.operation() || !persisted.state.unsettled() {
                return Err("Delegated request is no longer applicable".into());
            }
            let s = repo.orchestration_read().orchestration_snapshot(project)?;
            if !s.subscriptions.iter().any(|t| {
                t.id == persisted.subscription_id
                    && !t.handed_over
                    && t.active_operation_id.as_deref() == Some(id)
            }) {
                return Err("Delegated task has been handed to Human".into());
            }
            Ok(())
        })
    })
}
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Projection {
    snapshot: OrchestrationProjection,
    failure: Option<serde_json::Value>,
    paused: bool,
    titles: BTreeMap<String, TaskTitle>,
}
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct TaskTitle {
    title: Option<String>,
    error: Option<serde_json::Value>,
    stage: Option<sdable_core::authority::Stage>,
    can_retry_acceptance: bool,
    human_start_paused: bool,
}

fn task_titles(
    repo: &sdable_core::authority_storage::AuthorityRepository,
    project: &ProjectId,
    snapshot: &OrchestrationProjection,
) -> Result<BTreeMap<String, TaskTitle>, ErrorInput> {
    let ids = snapshot
        .tasks
        .iter()
        .map(|task| task.change_id.clone())
        .collect::<Vec<_>>();
    let mut changes = BTreeMap::new();
    for batch in ids.chunks(100) {
        changes.extend(repo.change_titles_and_stages(project, batch)?);
    }
    let titles = snapshot
        .tasks
        .iter()
        .map(|task| {
            let change = changes.get(&task.change_id);
            let human_start_paused = task.human_start.is_some()
                && repo
                    .read_workflow_control(project, &task.change_id)?
                    .is_some_and(|control| !control.playing);
            let view = match change {
                Some((title, stage)) => TaskTitle {
                    title: Some(title.clone()),
                    human_start_paused,
                    error: None,
                    stage: Some(*stage),
                    can_retry_acceptance: *stage == sdable_core::authority::Stage::Ready
                        && !task.handed_over
                        && task.operation.is_none(),
                },
                None => TaskTitle {
                    title: None,
                    human_start_paused,
                    stage: None,
                    can_retry_acceptance: false,
                    error: Some(error_value(
                        ErrorScope::named("projectOrchestration")
                            .message("Change title is unavailable"),
                    )?),
                },
            };
            Ok((task.change_id.as_str().to_owned(), view))
        })
        .collect::<Result<BTreeMap<_, _>, ErrorInput>>()?;
    Ok(titles)
}

#[derive(serde::Serialize)]
#[serde(untagged)]
pub enum OrchestrationRead {
    Summary {
        snapshot: OrchestrationSummary,
        failure: Option<serde_json::Value>,
        paused: bool,
    },
    Detail(Projection),
}

#[tauri::command(async, root = "crate")]
pub async fn get_orchestration(
    app: tauri::AppHandle,
    project_id: String,
    summary_only: Option<bool>,
) -> Result<OrchestrationRead, crate::response::CommandError> {
    crate::command_error_scope!("get_orchestration", async {
        crate::control_plane::blocking::run("get_orchestration", move || {
            let state = app.state::<RegistryState>();
            let project = ProjectId::from(project_id);
            ensure_registered_project(&state, &project)?;
            if summary_only.unwrap_or_default() {
                let snapshot = state.change.authority.read_owned(&project, |repo| {
                    repo.orchestration_read()
                        .orchestration_summary(&project)
                        .map_err(ErrorInput::from)
                })?;
                let (paused, failure) = instance_status(&state, &project)?;
                Ok(OrchestrationRead::Summary {
                    snapshot,
                    failure,
                    paused,
                })
            } else {
                Ok(OrchestrationRead::Detail(read_orchestration(
                    &state, &project,
                )?))
            }
        })
        .await
    })
}

#[tauri::command(async, root = "crate")]
pub async fn get_orchestration_queue(
    app: tauri::AppHandle,
    project_id: String,
) -> Result<Vec<sdable_core::orchestration::ProjectQueueObject>, crate::response::CommandError> {
    crate::command_error_scope!("get_orchestration_queue", async {
        crate::control_plane::blocking::run("get_orchestration_queue", move || {
            let state = app.state::<RegistryState>();
            let project = ProjectId::from(project_id);
            ensure_registered_project(&state, &project)?;
            state.change.authority.read_owned(&project, |repo| {
                repo.orchestration_read()
                    .project_queue(&project)
                    .map_err(ErrorInput::from)
            })
        })
        .await
    })
}

#[tauri::command(async, root = "crate")]
pub async fn remove_orchestration_queue_object(
    app: tauri::AppHandle,
    project_id: String,
    kind: sdable_core::orchestration::QueueObjectKind,
    id: String,
) -> Result<(), crate::response::CommandError> {
    crate::command_error_scope!("remove_orchestration_queue_object", async {
        crate::control_plane::blocking::run("remove_orchestration_queue_object", move || {
            let state = app.state::<RegistryState>();
            let project = ProjectId::from(project_id);
            ensure_registered_project(&state, &project)?;
            state.change.authority.write_owned(&project, |repo| {
                repo.orchestration()
                    .remove_prepared_queue_object(&project, kind, &id)
                    .map_err(ErrorInput::from)
            })?;
            publish(&state, &project);
            wake(&state, &project);
            Ok(())
        })
        .await
    })
}

#[tauri::command(async, root = "crate")]
pub async fn rebuild_orchestration_queue(
    app: tauri::AppHandle,
    project_id: String,
) -> Result<(), crate::response::CommandError> {
    crate::command_error_scope!("rebuild_orchestration_queue", async {
        crate::control_plane::blocking::run("rebuild_orchestration_queue", move || {
            let state = app.state::<RegistryState>();
            let project = ProjectId::from(project_id);
            ensure_registered_project(&state, &project)?;
            state.change.authority.write_owned(&project, |repo| {
                repo.orchestration()
                    .rebuild_prepared_queue(&project)
                    .map_err(ErrorInput::from)
            })?;
            publish(&state, &project);
            wake(&state, &project);
            Ok(())
        })
        .await
    })
}

#[tauri::command(async, root = "crate")]
pub async fn list_orchestration_adoption_candidates(
    app: tauri::AppHandle,
    project_id: String,
) -> Result<Vec<AdoptionCandidate>, crate::response::CommandError> {
    crate::command_error_scope!("list_orchestration_adoption_candidates", async {
        crate::control_plane::blocking::run("Orchestration adoption candidates", move || {
            let state = app.state::<RegistryState>();
            let project = ProjectId::from(project_id);
            ensure_registered_project(&state, &project)?;
            state.change.authority.read_owned(&project, |repo| {
                repo.orchestration_read()
                    .adoption_candidates(&project)
                    .map_err(ErrorInput::from)
            })
        })
        .await
    })
}

fn read_orchestration(
    state: &RegistryState,
    project: &ProjectId,
) -> Result<Projection, ErrorInput> {
    let (snapshot, titles) = state.change.authority.read_owned(project, |repo| {
        repo.with_read_snapshot(|repo| {
            let snapshot = current_projection::read(state, repo, project)?.projection();
            let titles = task_titles(repo, project, &snapshot)?;
            Ok((snapshot, titles))
        })
    })?;
    let (paused, failure) = instance_status(state, project)?;
    Ok(Projection {
        snapshot,
        failure,
        paused,
        titles,
    })
}

fn instance_status(
    state: &RegistryState,
    project: &ProjectId,
) -> Result<(bool, Option<serde_json::Value>), ErrorInput> {
    let (paused, failure) = {
        let slots = state
            .orchestration_drivers
            .lock()
            .map_err(|_| "Orchestration driver lock poisoned")?;
        slots
            .get(project)
            .map_or((true, None), |slot| (slot.paused, slot.failure.clone()))
    };
    Ok((paused, failure.map(error_value).transpose()?))
}

#[derive(serde::Serialize)]
pub struct CardMarkers {
    prepared: Vec<PreparedCardMarker>,
    merged: Vec<MergedMarker>,
}

#[tauri::command(async, root = "crate")]
pub async fn get_managed_card_markers(
    app: tauri::AppHandle,
    project_id: String,
    prepared_ids: Vec<String>,
    merged_ids: Vec<String>,
) -> Result<CardMarkers, crate::response::CommandError> {
    crate::command_error_scope!("get_managed_card_markers", async {
        crate::control_plane::blocking::run("get_managed_card_markers", move || {
            use sdable_core::authority::ChangeId;
            let state = app.state::<RegistryState>();
            let project = ProjectId::from(project_id);
            ensure_registered_project(&state, &project)?;
            if prepared_ids.len() + merged_ids.len() > 100 {
                return Err("Too many card marker identities".into());
            }
            let prepared = prepared_ids
                .into_iter()
                .map(ChangeId::from)
                .collect::<Vec<_>>();
            let merged = merged_ids
                .into_iter()
                .map(ChangeId::from)
                .collect::<Vec<_>>();
            state.change.authority.read_owned(&project, |repo| {
                repo.with_read_snapshot(|repo| {
                    let read = repo.orchestration_read();
                    Ok(CardMarkers {
                        prepared: read.prepared_markers(&prepared)?,
                        merged: read.merged_markers(&merged)?,
                    })
                })
            })
        })
        .await
    })
}

#[derive(serde::Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
enum CardMarker {
    Prepared(PreparedCardMarker),
    Merged(MergedMarker),
}

fn publish_card_marker(state: &RegistryState, project: &ProjectId, marker: CardMarker) {
    use tauri::Emitter;
    #[derive(serde::Serialize, Clone)]
    #[serde(rename_all = "camelCase")]
    struct Event<'a> {
        project_id: &'a str,
        #[serde(flatten)]
        marker: &'a CardMarker,
    }
    let _ = state.app_handle.emit(
        "sdable-managed-card-marker",
        Event {
            project_id: project.as_str(),
            marker: &marker,
        },
    );
}

pub(super) fn observe_completed_accept(
    state: &RegistryState,
    progress: &sdable_core::acceptance::AcceptProgress,
) {
    if progress.done {
        wake_candidates(state, &progress.project_id);
    }
    if let Some(marker) = MergedMarker::from_completed_accept(progress) {
        publish_card_marker(state, &progress.project_id, CardMarker::Merged(marker));
    }
}

#[tauri::command(async, root = "crate")]
pub async fn set_change_prepared(
    app: tauri::AppHandle,
    project_id: String,
    change_id: String,
    expected_marker_revision: u64,
    marked: bool,
    command_id: String,
) -> Result<PreparedCardMarker, crate::response::CommandError> {
    crate::command_error_scope!("set_change_prepared", async {
        crate::control_plane::blocking::run("set_change_prepared", move || {
            let state = app.state::<RegistryState>();
            let project = ProjectId::from(project_id);
            ensure_registered_project(&state, &project)?;
            let change = sdable_core::authority::ChangeId::from(change_id);
            let marker = state.change.authority.write_owned(&project, |repo| {
                repo.set_change_prepared(
                    &project,
                    &change,
                    expected_marker_revision,
                    marked,
                    &command_id,
                )
                .map_err(ErrorInput::from)
            })?;
            let marker = PreparedCardMarker::from(marker);
            publish_card_marker(&state, &project, CardMarker::Prepared(marker.clone()));
            wake_candidates(&state, &project);
            Ok(marker)
        })
        .await
    })
}

#[tauri::command(async, root = "crate")]
pub async fn set_initiative_prepared(
    app: tauri::AppHandle,
    project_id: String,
    initiative_id: String,
    marked: bool,
    command_id: String,
) -> Result<(), crate::response::CommandError> {
    crate::command_error_scope!("set_initiative_prepared", async {
        crate::control_plane::blocking::run("set_initiative_prepared", move || {
            let state = app.state::<RegistryState>();
            let project = ProjectId::from(project_id);
            ensure_registered_project(&state, &project)?;
            let markers = state.change.authority.write_owned(&project, |repo| {
                repo.set_initiative_prepared(&project, &initiative_id, marked, &command_id)
                    .map_err(ErrorInput::from)
            })?;
            for marker in markers {
                publish_card_marker(&state, &project, CardMarker::Prepared(marker.into()));
            }
            wake_candidates(&state, &project);
            Ok(())
        })
        .await
    })
}

#[tauri::command(async, root = "crate")]
pub async fn control_orchestration(
    app: tauri::AppHandle,
    project_id: String,
    operation: String,
    expected_revision: u64,
    policy: Option<String>,
    work_limit: Option<u32>,
    blocked_limit: Option<u32>,
    change_id: Option<String>,
) -> Result<Option<OrchestrationSubscription>, crate::response::CommandError> {
    crate::command_error_scope!("control_orchestration", async {
        crate::control_plane::blocking::run("control_orchestration", move || {
            let state = app.state::<RegistryState>();
            control_orchestration_inner(
                &state,
                project_id,
                operation,
                expected_revision,
                policy,
                work_limit,
                blocked_limit,
                change_id,
            )
        })
        .await
    })
}

#[allow(clippy::too_many_arguments)]
fn control_orchestration_inner(
    state: &RegistryState,
    project_id: String,
    operation: String,
    expected_revision: u64,
    policy: Option<String>,
    work_limit: Option<u32>,
    blocked_limit: Option<u32>,
    change_id: Option<String>,
) -> Result<Option<OrchestrationSubscription>, ErrorInput> {
    let project = ProjectId::from(project_id);
    ensure_registered_project(state, &project)?;
    let activation = instance_activation(state, &project)?;
    let mut adopted = None;
    if operation == "pause" {
        set_instance_state(state, &project, activation, true, false);
    } else {
        state
            .change
            .authority
            .write_owned(&project, |repo| -> Result<(), ErrorInput> {
                match operation.as_str() {
                    "play" => {
                        repo.orchestration()
                            .play_orchestration(
                                &project,
                                expected_revision,
                                Delegation {
                                    id: command(state),
                                    policy: policy
                                        .ok_or("Confirm the displayed delegation policy")?,
                                    granted_at_ms: now()?,
                                },
                            )
                            .map_err(ErrorInput::from)?;
                    }
                    "configure" => {
                        repo.orchestration()
                            .configure_orchestration(
                                &project,
                                expected_revision,
                                work_limit.ok_or("Work capacity required")?,
                                blocked_limit.ok_or("Blocked capacity required")?,
                            )
                            .map_err(ErrorInput::from)?;
                    }
                    "handover" => {
                        repo.orchestration()
                            .handover_orchestration(
                                &project,
                                &change_id.clone().ok_or("Change required")?.into(),
                            )
                            .map_err(ErrorInput::from)?;
                    }
                    "adopt" => {
                        adopted = Some(
                            repo.orchestration()
                                .adopt_orchestration_change(
                                    &project,
                                    &change_id.clone().ok_or("Change required")?.into(),
                                    &command(state),
                                    now()?,
                                )
                                .map_err(ErrorInput::from)?,
                        )
                    }
                    _ => return Err("Unknown orchestration command".into()),
                }
                Ok(())
            })?;
        if operation == "play" {
            set_instance_state(state, &project, activation, false, true);
        }
    }
    publish(state, &project);
    wake(state, &project);
    if let Some(id) = change_id.as_deref() {
        state.publish_change_summaries(
            &project,
            &[sdable_core::authority::ChangeId::from(id.to_owned())],
        );
    }
    Ok(adopted)
}
pub(crate) fn wake(state: &RegistryState, project: &ProjectId) {
    schedule(state, project, Wake::Queue);
}

pub(crate) fn wake_change(
    state: &RegistryState,
    project: &ProjectId,
    change: &sdable_core::authority::ChangeId,
) {
    schedule(state, project, Wake::Change(change));
}

pub(crate) fn wake_candidates(state: &RegistryState, project: &ProjectId) {
    schedule(state, project, Wake::Candidates);
}

enum Wake<'a> {
    Queue,
    Candidates,
    Change(&'a sdable_core::authority::ChangeId),
    Pending,
}

fn schedule(state: &RegistryState, project: &ProjectId, demand: Wake<'_>) {
    crate::commands::work_round::executor_wait::notify_orchestration_waiters(state);
    if !state
        .project_data
        .lock()
        .is_ok_and(|projects| projects.contains_key(project))
    {
        return;
    }
    let (should_start, activation) = match state.orchestration_drivers.lock() {
        Ok(mut slots) => {
            let slot = slots.entry(project.clone()).or_default();
            match demand {
                Wake::Change(change) => {
                    slot.changed.insert(change.clone());
                }
                Wake::Queue => slot.dirty = true,
                Wake::Candidates => slot.candidates_dirty = true,
                Wake::Pending => {}
            }
            slot.wake.notify_one();
            let activation = slot.activation;
            if slot.active {
                (false, activation)
            } else {
                slot.active = true;
                (true, activation)
            }
        }
        Err(_) => (false, 0),
    };
    if !should_start {
        return;
    }
    let failed_project = project.clone();
    let app = state.app_handle.clone();
    let project = project.clone();
    let settled_app = app.clone();
    let settled_project = project.clone();
    let result = control_plane::task_supervisor::supervisor(&app).and_then(|supervisor| {
        supervisor.submit(
            "Project orchestration",
            control_plane::task_supervisor::TaskLifetime::Work,
            async move {
                let result = drive(app, project, activation)
                    .await
                    .map_err(|e| ErrorScope::named("projectOrchestration").capture(e));
                control_plane::task_supervisor::TaskOutcome::from_scoped_result(result)
            },
            move |result| async move {
                let state = settled_app.state::<RegistryState>();
                let failure = match result {
                    Ok(Ok(())) => None,
                    Ok(Err(e)) | Err(e) => Some(e),
                };
                let transient_backpressure = failure.as_ref().is_some_and(owner_backpressure);
                {
                    let mut slots = state.orchestration_drivers.lock().map_err(|_| {
                        ErrorScope::named("projectOrchestration")
                            .message("Orchestration driver lock poisoned")
                    })?;
                    let Some(slot) = activation_slot(&mut slots, &settled_project, activation)
                    else {
                        return Ok(());
                    };
                    slot.active = false;
                    record_driver_outcome(slot, failure.as_ref(), transient_backpressure);
                }
                if let Some(e) = failure {
                    if transient_backpressure {
                        tokio::time::sleep(Duration::from_millis(25)).await;
                        wake(&state, &settled_project);
                        return Ok(());
                    }
                    publish(&state, &settled_project);
                    return Err(e);
                }
                let dirty = state
                    .orchestration_drivers
                    .lock()
                    .map_err(|_| {
                        ErrorScope::named("projectOrchestration")
                            .message("Orchestration driver lock poisoned")
                    })?
                    .get(&settled_project)
                    .is_some_and(|s| {
                        s.activation == activation
                            && (s.dirty || s.candidates_dirty || !s.changed.is_empty())
                    });
                if dirty {
                    schedule(&state, &settled_project, Wake::Pending);
                }
                Ok(())
            },
        )
    });
    if let Err(e) = result {
        if let Ok(mut slots) = state.orchestration_drivers.lock()
            && let Some(slot) = activation_slot(&mut slots, &failed_project, activation)
        {
            slot.active = false;
            slot.fail(e.clone());
        }
        publish(state, &failed_project);
        control_plane::task_supervisor::report(&state.app_handle, e);
    }
}

fn error_value(error: ScopedError) -> Result<serde_json::Value, serde_json::Error> {
    serde_json::to_value(crate::response::AppResponse::failure(
        sdable_core::session_context::OutputLocale::ZhCn,
        error,
    ))
}

fn owner_backpressure(error: &ScopedError) -> bool {
    let error = ErrorInput::source(error.clone());
    error
        .find_source::<sdable_core::authority_storage::OwnerReadError>()
        .is_some_and(|error| *error == sdable_core::authority_storage::OwnerReadError::Busy)
        || sdable_core::project_storage::is_transient_write_contention(&error)
}

fn record_driver_outcome(
    slot: &mut DriverSlot,
    failure: Option<&ScopedError>,
    transient_backpressure: bool,
) {
    if transient_backpressure {
        slot.dirty = true;
    } else if let Some(failure) = failure {
        slot.fail(failure.clone());
    }
}

pub(crate) fn project_closed(state: &RegistryState, project: &ProjectId) {
    reset_instance(&state.orchestration_drivers, project);
}

pub(crate) fn retain_failure(state: &RegistryState, project: &ProjectId, error: ErrorInput) {
    let error = ErrorScope::named("projectOrchestration").capture(error);
    if let Ok(mut slots) = state.orchestration_drivers.lock() {
        let slot = slots.entry(project.clone()).or_default();
        slot.fail(error.clone());
    }
    control_plane::task_supervisor::report(&state.app_handle, error);
}

fn publish(state: &RegistryState, project: &ProjectId) {
    use tauri::Emitter;
    let _ = state
        .app_handle
        .emit("sdable-orchestration-updated", project.as_str());
}

#[cfg(test)]
mod owner_backpressure_tests {
    use super::*;

    #[test]
    fn owner_capacity_errors_are_recoverable_but_closed_is_not() {
        let scope = || ErrorScope::named("projectOrchestration");
        let busy = scope().capture(ErrorInput::source(
            sdable_core::authority_storage::OwnerReadError::Busy,
        ));
        let saturated = scope().capture(ErrorInput::source(
            sdable_core::project_storage::WriteAdmissionError::Saturated,
        ));
        let deadline =
            scope().capture(sdable_core::project_storage::begin_busy_exhausted_deadline_for_test());
        let closed = scope().capture(ErrorInput::source(
            sdable_core::authority_storage::OwnerReadError::Closed,
        ));
        let commit_unknown = scope().capture(ErrorInput::source(
            sdable_core::project_storage::ProjectStorageError::Conflict(
                "Project write COMMIT failed after admission".into(),
            ),
        ));
        assert!(owner_backpressure(&busy));
        assert!(owner_backpressure(&saturated));
        assert!(owner_backpressure(&deadline));
        assert!(!owner_backpressure(&closed));
        assert!(!owner_backpressure(&commit_unknown));
    }

    #[test]
    fn transient_backpressure_preserves_an_existing_failure_fence() {
        let prior = ErrorScope::named("projectOrchestration").message("driver failed");
        let prior_id = prior.error_id().unwrap().to_owned();
        let busy = ErrorScope::named("projectOrchestration").capture(ErrorInput::source(
            sdable_core::authority_storage::OwnerReadError::Busy,
        ));
        let mut slot = DriverSlot {
            failure: Some(prior),
            ..Default::default()
        };
        record_driver_outcome(&mut slot, Some(&busy), true);
        assert!(slot.dirty);
        assert_eq!(
            slot.failure.as_ref().and_then(ScopedError::error_id),
            Some(prior_id.as_str())
        );
    }
}

#[cfg(test)]
#[path = "projection_tests.rs"]
mod projection_tests;
