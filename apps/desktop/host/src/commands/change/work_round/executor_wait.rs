use super::*;
use super::{control::now, settlement};
use sdable_core::authority::Stage;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;

const EXECUTE: agents::intents::AgentIntent = agents::intents::AgentIntent::Execute;
const REVIEW: agents::intents::AgentIntent = agents::intents::AgentIntent::Review;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ExecutorWait {
    Waiting,
    NeedsAction,
}

impl ExecutorWait {
    fn reason(self) -> &'static str {
        match self {
            Self::Waiting => sdable_core::work_round::EXECUTOR_WAITING_REASON,
            Self::NeedsAction => sdable_core::work_round::EXECUTOR_NEEDS_ACTION_REASON,
        }
    }
}

pub(crate) enum SaveWait {
    Saved(WorkflowControl),
    Unchanged,
    Inactive,
}

pub(crate) trait ExecutorWaitHost {
    fn wait_control(
        &self,
        project: &ProjectId,
        change: &sdable_core::authority::ChangeId,
    ) -> Result<Option<WorkflowControl>, ErrorInput>;
    fn save_wait(
        &self,
        project: &ProjectId,
        change: &sdable_core::authority::ChangeId,
        wait: ExecutorWait,
    ) -> Result<SaveWait, ErrorInput>;
    fn clear_wait(
        &self,
        project: &ProjectId,
        change: &sdable_core::authority::ChangeId,
    ) -> Result<Option<WorkflowControl>, ErrorInput>;
    fn classify(&self, adapter: &str) -> Option<ExecutorWait>;
    fn worker_turn_started_since(
        &self,
        project: &ProjectId,
        change: &sdable_core::authority::ChangeId,
        since: u64,
    ) -> Result<bool, ErrorInput>;
    fn running_change_ids(
        &self,
        project: &ProjectId,
    ) -> Result<Vec<sdable_core::authority::ChangeId>, ErrorInput>;
    fn wait_target_adapter(
        &self,
        project: &ProjectId,
        change: &sdable_core::authority::ChangeId,
    ) -> Result<Option<String>, ErrorInput>;
    fn selected_adapter(&self, intent: agents::intents::AgentIntent) -> Option<String>;
    fn reviewer_adapter(
        &self,
        project: &ProjectId,
        change: &sdable_core::authority::ChangeId,
    ) -> Result<Option<String>, ErrorInput>;
    fn register_wait(
        &self,
        project: &ProjectId,
        change: &sdable_core::authority::ChangeId,
        adapter: &str,
    );
    fn forget_wait(&self, project: &ProjectId, change: &sdable_core::authority::ChangeId);
    fn take_waiting(&self, adapter: &str) -> Vec<(ProjectId, sdable_core::authority::ChangeId)>;
    fn waiting_changes(
        &self,
        project: &ProjectId,
    ) -> Vec<(ProjectId, sdable_core::authority::ChangeId)>;
    fn publish_wait(
        &self,
        project: &ProjectId,
        change: &sdable_core::authority::ChangeId,
        control: &WorkflowControl,
    );
    fn wake_change(&self, project: &ProjectId, change: &sdable_core::authority::ChangeId);
    fn wake_summary(&self, project: &ProjectId, change: &sdable_core::authority::ChangeId);
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Availability {
    Maintenance,
    Connecting,
    Initializing,
    Failed,
    AuthenticationRequired,
    Unconfigured,
    Ready,
}

fn availability(
    maintenance: bool,
    attempt: Option<&crate::agent_runtime::AgentConnectionAttemptState>,
    initialization: agents::AgentInitializationState,
) -> Availability {
    if maintenance {
        return Availability::Maintenance;
    }
    match attempt {
        Some(crate::agent_runtime::AgentConnectionAttemptState::Connecting) => {
            return Availability::Connecting;
        }
        Some(crate::agent_runtime::AgentConnectionAttemptState::Failed(_)) => {
            return Availability::Failed;
        }
        None => {}
    }
    match initialization {
        agents::AgentInitializationState::Initializing => Availability::Initializing,
        agents::AgentInitializationState::AuthenticationRequired => {
            Availability::AuthenticationRequired
        }
        agents::AgentInitializationState::Failed => Availability::Failed,
        agents::AgentInitializationState::Unconfigured => Availability::Unconfigured,
        agents::AgentInitializationState::Ready => Availability::Ready,
    }
}

fn dispatch_wait(availability: Availability) -> Option<ExecutorWait> {
    match availability {
        Availability::Maintenance | Availability::Connecting | Availability::Initializing => {
            Some(ExecutorWait::Waiting)
        }
        Availability::Failed | Availability::AuthenticationRequired => {
            Some(ExecutorWait::NeedsAction)
        }
        Availability::Unconfigured | Availability::Ready => None,
    }
}

fn startup_wait(availability: Availability) -> Option<ExecutorWait> {
    match availability {
        Availability::Maintenance => Some(ExecutorWait::Waiting),
        Availability::Failed | Availability::AuthenticationRequired => {
            Some(ExecutorWait::NeedsAction)
        }
        Availability::Connecting
        | Availability::Initializing
        | Availability::Unconfigured
        | Availability::Ready => None,
    }
}

fn save_wait_control(
    repository: &mut sdable_core::authority_storage::AuthorityRepository,
    project: &ProjectId,
    change: &sdable_core::authority::ChangeId,
    wait: ExecutorWait,
) -> Result<SaveWait, ErrorInput> {
    if repository.change(project, change)?.stage != Stage::Running {
        return Ok(SaveWait::Inactive);
    }
    let current = repository.read_workflow_control(project, change)?;
    if current.as_ref().is_some_and(|control| !control.playing) {
        return Ok(SaveWait::Inactive);
    }
    if current
        .as_ref()
        .is_some_and(|control| control.playing && control.reason.as_deref() == Some(wait.reason()))
    {
        return Ok(SaveWait::Unchanged);
    }
    let control = WorkflowControl::waiting(change.clone(), wait.reason(), now());
    repository.save_workflow_control(project, &control)?;
    Ok(SaveWait::Saved(control))
}

fn clear_wait_control(
    repository: &mut sdable_core::authority_storage::AuthorityRepository,
    project: &ProjectId,
    change: &sdable_core::authority::ChangeId,
) -> Result<Option<WorkflowControl>, ErrorInput> {
    let Some(current) = repository.read_workflow_control(project, change)? else {
        return Ok(None);
    };
    if current.executor_wait().is_none() {
        return Ok(None);
    }
    let control = WorkflowControl::playing(change.clone(), now());
    repository.save_workflow_control(project, &control)?;
    Ok(Some(control))
}

fn observe_availability(state: &RegistryState, adapter: &str) -> Availability {
    let maintenance = state.sessions.connector_maintenance_active(adapter);
    let attempt = state.sessions.connection_attempt_state(adapter);
    let initialization = state
        .agent_metadata
        .lock()
        .ok()
        .map(|metadata| metadata.initialization_state(adapter))
        .unwrap_or(agents::AgentInitializationState::Unconfigured);
    availability(maintenance, attempt.as_ref(), initialization)
}

fn startup_wait_for(state: &RegistryState, adapter: &str) -> Option<ExecutorWait> {
    startup_wait(observe_availability(state, adapter))
}

pub(crate) fn observe_startup(state: &RegistryState) -> Option<(String, ExecutorWait)> {
    let adapter = selected_adapter(state, EXECUTE)?;
    startup_wait_for(state, &adapter).map(|wait| (adapter, wait))
}

pub(crate) fn startup_unready(wait: ExecutorWait) -> startup_execution::ComponentsUnready {
    let (id, title) = match wait {
        ExecutorWait::Waiting => ("executorWaiting", "等待执行者就绪"),
        ExecutorWait::NeedsAction => ("executorNeedsAction", "执行者需要处理"),
    };
    startup_execution::ComponentsUnready::single_check(sdable_core::checks::CheckItem {
        id: id.into(),
        title: title.into(),
        state: sdable_core::checks::CheckState::Settled {
            conclusion: sdable_core::checks::CheckConclusion::Blocked {
                reason: sdable_core::checks::CheckReason::new(id, title),
            },
        },
    })
}

fn classify_adapter(state: &RegistryState, adapter: &str) -> Option<ExecutorWait> {
    dispatch_wait(observe_availability(state, adapter))
}

fn selected_adapter(state: &RegistryState, intent: agents::intents::AgentIntent) -> Option<String> {
    let resolution = crate::commands::agent_intents::resolve(state, intent).ok()?;
    resolution
        .selection
        .map(|selection| selection.agent)
        .or_else(|| resolution.display_target.map(|selection| selection.agent))
}

fn worker_turn_started_since(
    state: &RegistryState,
    project: &ProjectId,
    change: &sdable_core::authority::ChangeId,
    since: u64,
) -> Result<bool, ErrorInput> {
    let Some(round) = current_worker(state, project, change)? else {
        return Ok(false);
    };
    if state
        .sessions
        .has_active_turn(round.worker_session_id.as_str())
    {
        return Ok(true);
    }
    Ok(state
        .sessions
        .read_latest_turn_for_session(&round.worker_session_id)?
        .and_then(|store| settlement::newest_turn(&store, &round.worker_session_id))
        .is_some_and(|turn| turn.started_at_ms >= since))
}

impl ExecutorWaitHost for RegistryState {
    fn wait_control(
        &self,
        project: &ProjectId,
        change: &sdable_core::authority::ChangeId,
    ) -> Result<Option<WorkflowControl>, ErrorInput> {
        self.change.authority.read_owned(project, |repository| {
            repository.read_workflow_control(project, change)
        })
    }

    fn save_wait(
        &self,
        project: &ProjectId,
        change: &sdable_core::authority::ChangeId,
        wait: ExecutorWait,
    ) -> Result<SaveWait, ErrorInput> {
        self.change.authority.write_owned(project, |repository| {
            save_wait_control(repository, project, change, wait)
        })
    }

    fn clear_wait(
        &self,
        project: &ProjectId,
        change: &sdable_core::authority::ChangeId,
    ) -> Result<Option<WorkflowControl>, ErrorInput> {
        self.change.authority.write_owned(project, |repository| {
            clear_wait_control(repository, project, change)
        })
    }

    fn classify(&self, adapter: &str) -> Option<ExecutorWait> {
        classify_adapter(self, adapter)
    }

    fn worker_turn_started_since(
        &self,
        project: &ProjectId,
        change: &sdable_core::authority::ChangeId,
        since: u64,
    ) -> Result<bool, ErrorInput> {
        worker_turn_started_since(self, project, change, since)
    }

    fn running_change_ids(
        &self,
        project: &ProjectId,
    ) -> Result<Vec<sdable_core::authority::ChangeId>, ErrorInput> {
        let mut ids = Vec::new();
        let mut after = String::new();
        loop {
            let page = self.change.authority.read_owned(project, |repository| {
                repository
                    .running_change_ids_page(project, &after, 200)
                    .map_err(ErrorInput::from)
            })?;
            if page.is_empty() {
                break;
            }
            after = page.last().expect("nonempty page").as_str().to_owned();
            ids.extend(page);
        }
        Ok(ids)
    }

    fn wait_target_adapter(
        &self,
        project: &ProjectId,
        change: &sdable_core::authority::ChangeId,
    ) -> Result<Option<String>, ErrorInput> {
        target_adapter_for_wait(self, project, change)
    }

    fn selected_adapter(&self, intent: agents::intents::AgentIntent) -> Option<String> {
        selected_adapter(self, intent)
    }

    fn reviewer_adapter(
        &self,
        project: &ProjectId,
        change: &sdable_core::authority::ChangeId,
    ) -> Result<Option<String>, ErrorInput> {
        if let Some(reviewer) = reviewer_for_change(self, project, change)? {
            return Ok(Some(reviewer.adapter));
        }
        Ok(selected_adapter(self, REVIEW))
    }

    fn register_wait(
        &self,
        project: &ProjectId,
        change: &sdable_core::authority::ChangeId,
        adapter: &str,
    ) {
        register_in(&self.work_round_executor_waits, project, change, adapter);
    }

    fn forget_wait(&self, project: &ProjectId, change: &sdable_core::authority::ChangeId) {
        forget_in(&self.work_round_executor_waits, project, change);
    }

    fn take_waiting(&self, adapter: &str) -> Vec<(ProjectId, sdable_core::authority::ChangeId)> {
        self.work_round_executor_waits
            .lock()
            .ok()
            .and_then(|mut waits| waits.remove(adapter))
            .unwrap_or_default()
            .into_iter()
            .collect()
    }

    fn waiting_changes(
        &self,
        project: &ProjectId,
    ) -> Vec<(ProjectId, sdable_core::authority::ChangeId)> {
        self.work_round_executor_waits
            .lock()
            .map(|waits| {
                waits
                    .values()
                    .flat_map(|waiting| waiting.iter())
                    .filter(|(owner, _)| owner == project)
                    .cloned()
                    .collect()
            })
            .unwrap_or_default()
    }

    fn publish_wait(
        &self,
        project: &ProjectId,
        change: &sdable_core::authority::ChangeId,
        control: &WorkflowControl,
    ) {
        control_plane::projection_events::emit_work_round_control(self, project, control);
        self.publish_change_summaries(project, std::slice::from_ref(change));
    }

    fn wake_change(&self, project: &ProjectId, change: &sdable_core::authority::ChangeId) {
        observation::wake(self, project, Some(change.clone()));
    }

    fn wake_summary(&self, project: &ProjectId, change: &sdable_core::authority::ChangeId) {
        observation::wake_work_round_summary(self, project, change);
    }
}

type WaitMap = Mutex<BTreeMap<String, BTreeSet<(ProjectId, sdable_core::authority::ChangeId)>>>;

fn register_in(
    waits: &WaitMap,
    project: &ProjectId,
    change: &sdable_core::authority::ChangeId,
    adapter: &str,
) {
    if let Ok(mut waits) = waits.lock() {
        forget_in_locked(&mut waits, project, change);
        waits
            .entry(adapter.to_owned())
            .or_default()
            .insert((project.clone(), change.clone()));
    }
}

fn forget_in(waits: &WaitMap, project: &ProjectId, change: &sdable_core::authority::ChangeId) {
    if let Ok(mut waits) = waits.lock() {
        forget_in_locked(&mut waits, project, change);
    }
}

fn forget_in_locked(
    waits: &mut BTreeMap<String, BTreeSet<(ProjectId, sdable_core::authority::ChangeId)>>,
    project: &ProjectId,
    change: &sdable_core::authority::ChangeId,
) {
    let key = (project.clone(), change.clone());
    for waiting in waits.values_mut() {
        waiting.remove(&key);
    }
    waits.retain(|_, waiting| !waiting.is_empty());
}

fn record<H: ExecutorWaitHost>(
    host: &H,
    project: &ProjectId,
    change: &sdable_core::authority::ChangeId,
    adapter: &str,
    wait: ExecutorWait,
) -> Result<(), ErrorInput> {
    match host.save_wait(project, change, wait)? {
        SaveWait::Inactive => {
            host.forget_wait(project, change);
            return Ok(());
        }
        SaveWait::Unchanged => {}
        SaveWait::Saved(control) => {
            host.publish_wait(project, change, &control);
            host.wake_summary(project, change);
        }
    }
    host.register_wait(project, change, adapter);
    if host.classify(adapter).is_none() {
        host.forget_wait(project, change);
        host.wake_change(project, change);
    }
    Ok(())
}

fn record_worker_wait_with<H: ExecutorWaitHost>(
    host: &H,
    change: &ChangeRecord,
    since: u64,
) -> Result<bool, ErrorInput> {
    let Some(adapter) = host.selected_adapter(EXECUTE) else {
        return Ok(false);
    };
    let Some(wait) = host.classify(&adapter) else {
        return Ok(false);
    };
    if host.worker_turn_started_since(&change.project_id, &change.id, since)? {
        return Ok(false);
    }
    record(host, &change.project_id, &change.id, &adapter, wait)?;
    Ok(true)
}

fn record_review_wait_with<H: ExecutorWaitHost>(
    host: &H,
    change: &ChangeRecord,
) -> Result<bool, ErrorInput> {
    let Some(adapter) = host.reviewer_adapter(&change.project_id, &change.id)? else {
        return Ok(false);
    };
    let Some(wait) = host.classify(&adapter) else {
        return Ok(false);
    };
    record(host, &change.project_id, &change.id, &adapter, wait)?;
    Ok(true)
}

fn clear_with<H: ExecutorWaitHost>(
    host: &H,
    project: &ProjectId,
    change: &sdable_core::authority::ChangeId,
) -> Result<(), ErrorInput> {
    let cleared = host.clear_wait(project, change)?;
    host.forget_wait(project, change);
    if let Some(control) = cleared {
        host.publish_wait(project, change, &control);
        host.wake_summary(project, change);
    }
    Ok(())
}

fn wake_availability_with<H: ExecutorWaitHost>(host: &H, adapter: &str) {
    for (project, change) in host.take_waiting(adapter) {
        host.wake_change(&project, &change);
    }
}

pub(crate) fn record_worker_wait(
    state: &RegistryState,
    change: &ChangeRecord,
    since: u64,
) -> Result<bool, ErrorInput> {
    record_worker_wait_with(state, change, since)
}

pub(crate) fn record_review_wait(
    state: &RegistryState,
    change: &ChangeRecord,
) -> Result<bool, ErrorInput> {
    record_review_wait_with(state, change)
}

pub(crate) fn clear(
    state: &RegistryState,
    project: &ProjectId,
    change: &sdable_core::authority::ChangeId,
) -> Result<(), ErrorInput> {
    clear_with(state, project, change)
}

pub(crate) fn clear_after_dispatch(
    app: &tauri::AppHandle,
    project: &ProjectId,
    change: &sdable_core::authority::ChangeId,
) {
    let state = app.state::<RegistryState>();
    if let Err(error) = clear(&state, project, change) {
        crate::control_plane::task_supervisor::report(
            app,
            sdable_core::error::ErrorScope::named("agentToolFailed").capture(error),
        );
    }
}

pub(crate) fn clear_registration(
    state: &RegistryState,
    project: &ProjectId,
    change: &sdable_core::authority::ChangeId,
) {
    forget_in(&state.work_round_executor_waits, project, change);
}

pub(crate) fn defer_startup_resume(
    state: &RegistryState,
    project: &ProjectId,
    change: &sdable_core::authority::ChangeId,
    adapter: &str,
    revision: u64,
) {
    if let Ok(mut resumes) = state.startup_executor_resumes.lock() {
        resumes
            .entry(adapter.to_owned())
            .or_default()
            .insert((project.clone(), change.clone()), revision);
    }
}

pub(crate) fn complete_startup_resume(
    state: &RegistryState,
    project: &ProjectId,
    change: &sdable_core::authority::ChangeId,
) {
    if let Ok(mut resumes) = state.startup_executor_resumes.lock() {
        let key = (project.clone(), change.clone());
        for pending in resumes.values_mut() {
            pending.remove(&key);
        }
        resumes.retain(|_, pending| !pending.is_empty());
    }
}

pub(crate) fn startup_resume_in_flight(
    state: &RegistryState,
    project: &ProjectId,
    change: &sdable_core::authority::ChangeId,
) -> bool {
    state
        .startup_resume_in_flight
        .lock()
        .is_ok_and(|in_flight| in_flight.contains(&(project.clone(), change.clone())))
}

fn end_startup_resume(
    state: &RegistryState,
    project: &ProjectId,
    change: &sdable_core::authority::ChangeId,
) {
    if let Ok(mut in_flight) = state.startup_resume_in_flight.lock() {
        in_flight.remove(&(project.clone(), change.clone()));
    }
}

fn schedule_startup_resume(
    state: &RegistryState,
    project: &ProjectId,
    change: &sdable_core::authority::ChangeId,
    revision: u64,
) {
    let valid = state
        .change
        .authority
        .read_owned(project, |repository| {
            let current = repository.change(project, change)?;
            let control = repository.read_workflow_control(project, change)?;
            Ok(current.stage == Stage::Running
                && current.revision == revision
                && control.is_some_and(|control| control.playing))
        })
        .unwrap_or(false);
    if !valid {
        complete_startup_resume(state, project, change);
        return;
    }
    if let Ok(mut in_flight) = state.startup_resume_in_flight.lock() {
        if !in_flight.insert((project.clone(), change.clone())) {
            return;
        }
    }
    let app = state.app_handle.clone();
    let work_app = app.clone();
    let work_project = project.clone();
    let work_change = change.clone();
    let result = crate::control_plane::task_supervisor::supervisor(&app).and_then(|owner| {
        owner.submit(
            "executorWaitStartupResume",
            crate::control_plane::task_supervisor::TaskLifetime::Work,
            async move {
                let command = format!(
                    "work-round:{}:{}:executor-resume",
                    work_change.as_str(),
                    revision
                );
                let outcome =
                    crate::commands::execution_and_acceptance::resume_change_execution_result(
                        work_app.clone(),
                        work_project.as_str().into(),
                        work_change.as_str().into(),
                        revision,
                        sdable_core::session_context::OutputLocale::ZhCn,
                        command,
                    )
                    .await
                    .map_err(|error| {
                        sdable_core::error::ErrorScope::named("agentToolFailed")
                            .capture(ErrorInput::from(error))
                    });
                let state = work_app.state::<RegistryState>();
                end_startup_resume(&state, &work_project, &work_change);
                crate::control_plane::task_supervisor::TaskOutcome::from_scoped_result(
                    outcome.map(|_| ()),
                )
            },
            |result| async move {
                match result {
                    Ok(result) => result,
                    Err(error) => Err(error),
                }
            },
        )
    });
    if let Err(error) = result {
        end_startup_resume(state, project, change);
        crate::control_plane::task_supervisor::report(&app, error);
    }
}

pub(crate) fn orchestration_wait(
    state: &RegistryState,
    project: &ProjectId,
    change: &sdable_core::authority::ChangeId,
) -> Arc<tokio::sync::Notify> {
    let key = (project.clone(), change.clone());
    state
        .orchestration_executor_waiters
        .lock()
        .ok()
        .and_then(|waiters| waiters.get(&key).cloned())
        .unwrap_or_else(|| {
            let notify = Arc::new(tokio::sync::Notify::new());
            if let Ok(mut waiters) = state.orchestration_executor_waiters.lock() {
                waiters.entry(key).or_insert_with(|| Arc::clone(&notify));
            }
            notify
        })
}

pub(crate) fn forget_orchestration_wait(
    state: &RegistryState,
    project: &ProjectId,
    change: &sdable_core::authority::ChangeId,
) {
    if let Ok(mut waiters) = state.orchestration_executor_waiters.lock() {
        waiters.remove(&(project.clone(), change.clone()));
    }
}

pub(crate) fn notify_orchestration_waiters(state: &RegistryState) {
    if let Ok(waiters) = state.orchestration_executor_waiters.lock() {
        for notify in waiters.values() {
            notify.notify_one();
        }
    }
}

pub(crate) fn wake_availability(state: &RegistryState, adapter: &str) {
    notify_orchestration_waiters(state);
    wake_availability_with(state, adapter);
    let resumes = state
        .startup_executor_resumes
        .lock()
        .ok()
        .and_then(|mut resumes| resumes.remove(adapter))
        .unwrap_or_default();
    for ((project, change), revision) in resumes {
        schedule_startup_resume(state, &project, &change, revision);
    }
}

fn target_adapter_for_wait(
    state: &RegistryState,
    project: &ProjectId,
    change: &sdable_core::authority::ChangeId,
) -> Result<Option<String>, ErrorInput> {
    if let Some(round) = current_worker(state, project, change)?
        && (round.submission_id.is_some() || round.review_session_id.is_some())
    {
        return state.reviewer_adapter(project, change);
    }
    Ok(state.selected_adapter(EXECUTE))
}

fn rebuild_executor_waits_with<H: ExecutorWaitHost>(
    host: &H,
    project: &ProjectId,
) -> Result<(), ErrorInput> {
    for id in host.running_change_ids(project)? {
        let waiting = host
            .wait_control(project, &id)?
            .is_some_and(|control| control.executor_wait().is_some());
        if !waiting {
            continue;
        }
        let Some(adapter) = host.wait_target_adapter(project, &id)? else {
            continue;
        };
        if host.classify(&adapter).is_some() {
            host.register_wait(project, &id, &adapter);
        }
    }
    Ok(())
}

pub(crate) fn rebuild_executor_waits(
    state: &RegistryState,
    project: &ProjectId,
) -> Result<(), ErrorInput> {
    rebuild_executor_waits_with(state, project)
}

fn forget_paused_waits_with<H: ExecutorWaitHost>(
    host: &H,
    project: &ProjectId,
) -> Result<(), ErrorInput> {
    for (owner, change) in host.waiting_changes(project) {
        if host
            .wait_control(&owner, &change)?
            .is_some_and(|control| !control.playing)
        {
            host.forget_wait(&owner, &change);
        }
    }
    Ok(())
}

pub(crate) fn forget_paused_waits(
    state: &RegistryState,
    project: &ProjectId,
) -> Result<(), ErrorInput> {
    forget_paused_waits_with(state, project)
}

#[cfg(test)]
#[path = "executor_wait/tests.rs"]
mod tests;
