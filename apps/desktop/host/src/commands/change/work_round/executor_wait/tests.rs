#![cfg(test)]
use super::*;
use crate::agent_runtime::AgentConnectionAttemptState;
use sdable_core::authority::ChangeId;

fn classify(
    maintenance: bool,
    attempt: Option<&AgentConnectionAttemptState>,
    initialization: agents::AgentInitializationState,
) -> Option<ExecutorWait> {
    dispatch_wait(availability(maintenance, attempt, initialization))
}

fn classify_startup(
    maintenance: bool,
    attempt: Option<&AgentConnectionAttemptState>,
    initialization: agents::AgentInitializationState,
) -> Option<ExecutorWait> {
    startup_wait(availability(maintenance, attempt, initialization))
}

#[test]
fn maintenance_and_shared_connection_are_temporary_waits() {
    let ready = agents::AgentInitializationState::Ready;
    assert_eq!(
        classify(true, None, ready),
        Some(ExecutorWait::Waiting),
        "Connector maintenance is an existing recovery operation"
    );
    assert_eq!(
        classify(false, Some(&AgentConnectionAttemptState::Connecting), ready),
        Some(ExecutorWait::Waiting)
    );
}

#[test]
fn terminal_connection_or_authentication_needs_human_action() {
    assert_eq!(
        classify(
            false,
            Some(&AgentConnectionAttemptState::Failed(ErrorInput::message(
                "boom"
            ))),
            agents::AgentInitializationState::Ready
        ),
        Some(ExecutorWait::NeedsAction)
    );
    for initialization in [
        agents::AgentInitializationState::AuthenticationRequired,
        agents::AgentInitializationState::Failed,
    ] {
        assert_eq!(
            classify(false, None, initialization),
            Some(ExecutorWait::NeedsAction)
        );
    }
}

#[test]
fn ready_or_unproven_instances_keep_the_original_dispatch() {
    for initialization in [
        agents::AgentInitializationState::Ready,
        agents::AgentInitializationState::Unconfigured,
    ] {
        assert_eq!(classify(false, None, initialization), None);
    }
    assert_eq!(
        classify(false, None, agents::AgentInitializationState::Initializing),
        Some(ExecutorWait::Waiting)
    );
}

#[derive(Default)]
struct FakeHost {
    stage: Mutex<Option<Stage>>,
    control: Mutex<BTreeMap<ChangeId, WorkflowControl>>,
    running: Mutex<Vec<ChangeId>>,
    execution: Mutex<Option<String>>,
    review: Mutex<Option<String>>,
    wait: Mutex<Option<ExecutorWait>>,
    wait_sequence: Mutex<Vec<Option<ExecutorWait>>>,
    turn_started: Mutex<bool>,
    fail_clear: Mutex<bool>,
    waits: WaitMap,
    published: Mutex<Vec<WorkflowControl>>,
    woken: Mutex<Vec<(ProjectId, ChangeId)>>,
    summaries: Mutex<usize>,
}

impl FakeHost {
    fn running(adapter: &str, wait: ExecutorWait) -> Self {
        Self {
            stage: Mutex::new(Some(Stage::Running)),
            execution: Mutex::new(Some(adapter.to_owned())),
            wait: Mutex::new(Some(wait)),
            ..Self::default()
        }
    }
    fn control(&self, change: &ChangeId) -> Option<WorkflowControl> {
        self.control.lock().unwrap().get(change).cloned()
    }
    fn set_control(&self, change: &ChangeId, control: WorkflowControl) {
        self.control.lock().unwrap().insert(change.clone(), control);
    }
    fn registered(&self, project: &ProjectId, change: &ChangeId) -> bool {
        self.waits
            .lock()
            .unwrap()
            .values()
            .any(|waiting| waiting.contains(&(project.clone(), change.clone())))
    }
}

impl ExecutorWaitHost for FakeHost {
    fn wait_control(
        &self,
        _project: &ProjectId,
        change: &ChangeId,
    ) -> Result<Option<WorkflowControl>, ErrorInput> {
        Ok(self.control.lock().unwrap().get(change).cloned())
    }
    fn save_wait(
        &self,
        _project: &ProjectId,
        change: &ChangeId,
        wait: ExecutorWait,
    ) -> Result<SaveWait, ErrorInput> {
        if *self.stage.lock().unwrap() != Some(Stage::Running) {
            return Ok(SaveWait::Inactive);
        }
        let mut controls = self.control.lock().unwrap();
        let current = controls.get(change);
        if current.is_some_and(|control| !control.playing) {
            return Ok(SaveWait::Inactive);
        }
        if current.is_some_and(|control| control.reason.as_deref() == Some(wait.reason())) {
            return Ok(SaveWait::Unchanged);
        }
        let control = WorkflowControl::waiting(change.clone(), wait.reason(), 1);
        controls.insert(change.clone(), control.clone());
        Ok(SaveWait::Saved(control))
    }
    fn clear_wait(
        &self,
        _project: &ProjectId,
        change: &ChangeId,
    ) -> Result<Option<WorkflowControl>, ErrorInput> {
        let mut controls = self.control.lock().unwrap();
        if controls
            .get(change)
            .is_none_or(|control| control.executor_wait().is_none())
        {
            return Ok(None);
        }
        if *self.fail_clear.lock().unwrap() {
            return Err(ErrorInput::message("clear write failed"));
        }
        let control = WorkflowControl::playing(change.clone(), 2);
        controls.insert(change.clone(), control.clone());
        Ok(Some(control))
    }
    fn classify(&self, _adapter: &str) -> Option<ExecutorWait> {
        let mut sequence = self.wait_sequence.lock().unwrap();
        if sequence.is_empty() {
            *self.wait.lock().unwrap()
        } else {
            sequence.remove(0)
        }
    }
    fn worker_turn_started_since(
        &self,
        _project: &ProjectId,
        _change: &ChangeId,
        _since: u64,
    ) -> Result<bool, ErrorInput> {
        Ok(*self.turn_started.lock().unwrap())
    }
    fn running_change_ids(&self, _project: &ProjectId) -> Result<Vec<ChangeId>, ErrorInput> {
        Ok(self.running.lock().unwrap().clone())
    }
    fn wait_target_adapter(
        &self,
        _project: &ProjectId,
        _change: &ChangeId,
    ) -> Result<Option<String>, ErrorInput> {
        Ok(self.execution.lock().unwrap().clone())
    }
    fn selected_adapter(&self, _intent: agents::intents::AgentIntent) -> Option<String> {
        self.execution.lock().unwrap().clone()
    }
    fn reviewer_adapter(
        &self,
        _project: &ProjectId,
        _change: &ChangeId,
    ) -> Result<Option<String>, ErrorInput> {
        Ok(self.review.lock().unwrap().clone())
    }
    fn register_wait(&self, project: &ProjectId, change: &ChangeId, adapter: &str) {
        register_in(&self.waits, project, change, adapter);
    }
    fn forget_wait(&self, project: &ProjectId, change: &ChangeId) {
        forget_in(&self.waits, project, change);
    }
    fn take_waiting(&self, adapter: &str) -> Vec<(ProjectId, ChangeId)> {
        self.waits
            .lock()
            .unwrap()
            .remove(adapter)
            .unwrap_or_default()
            .into_iter()
            .collect()
    }
    fn waiting_changes(&self, project: &ProjectId) -> Vec<(ProjectId, ChangeId)> {
        self.waits
            .lock()
            .unwrap()
            .values()
            .flat_map(|waiting| waiting.iter())
            .filter(|(owner, _)| owner == project)
            .cloned()
            .collect()
    }
    fn publish_wait(&self, _project: &ProjectId, _change: &ChangeId, control: &WorkflowControl) {
        self.published.lock().unwrap().push(control.clone());
    }
    fn wake_change(&self, project: &ProjectId, change: &ChangeId) {
        self.woken
            .lock()
            .unwrap()
            .push((project.clone(), change.clone()));
    }
    fn wake_summary(&self, _project: &ProjectId, _change: &ChangeId) {
        *self.summaries.lock().unwrap() += 1;
    }
}

fn change() -> ChangeRecord {
    serde_json::from_value(serde_json::json!({
        "id": "change:test",
        "projectId": "project:test",
        "title": "test",
        "description": "",
        "stage": "Running",
        "revision": 1,
        "attemptId": null,
        "executionState": "active",
    }))
    .unwrap()
}

#[test]
fn worker_wait_persists_and_keeps_the_dependency_while_unavailable() {
    let host = FakeHost::running("claude", ExecutorWait::Waiting);
    let change = change();
    assert!(
        record_worker_wait_with(&host, &change, 10).unwrap(),
        "an accepted step with no new Turn waits for its instance"
    );
    let control = host.control(&change.id).unwrap();
    assert!(control.playing);
    assert_eq!(control.reason.as_deref(), Some("executorWaiting"));
    assert!(host.registered(&change.project_id, &change.id));
    assert!(host.woken.lock().unwrap().is_empty());
}

#[test]
fn register_then_recheck_covers_an_availability_notice_that_arrived_first() {
    let host = FakeHost::running("claude", ExecutorWait::Waiting);
    *host.wait_sequence.lock().unwrap() = vec![Some(ExecutorWait::Waiting), None];
    let change = change();
    assert!(record_worker_wait_with(&host, &change, 10).unwrap());
    assert_eq!(
        host.published.lock().unwrap().len(),
        1,
        "the waiting control is still the readable fact"
    );
    assert!(
        !host.registered(&change.project_id, &change.id),
        "the recheck drops the dependency once the instance answers"
    );
    assert_eq!(
        host.woken.lock().unwrap().as_slice(),
        &[(change.project_id.clone(), change.id.clone())]
    );
}

#[test]
fn dispatched_turn_keeps_the_original_failure_semantics() {
    let host = FakeHost::running("claude", ExecutorWait::Waiting);
    *host.turn_started.lock().unwrap() = true;
    let change = change();
    assert!(!record_worker_wait_with(&host, &change, 10).unwrap());
    assert!(host.control(&change.id).is_none());
    assert!(!host.registered(&change.project_id, &change.id));
}

#[test]
fn pause_wins_before_registration_and_keeps_its_reason() {
    let host = FakeHost::running("claude", ExecutorWait::Waiting);
    let change = change();
    let paused = WorkflowControl::paused(change.id.clone(), "humanPaused", 1);
    host.set_control(&change.id, paused.clone());
    assert!(record_worker_wait_with(&host, &change, 10).unwrap());
    assert_eq!(host.control(&change.id), Some(paused));
    assert!(!host.registered(&change.project_id, &change.id));
    assert!(host.published.lock().unwrap().is_empty());
}

#[test]
fn review_wait_uses_the_reviewer_instance() {
    let host = FakeHost::running("claude", ExecutorWait::NeedsAction);
    *host.review.lock().unwrap() = Some("codex".to_owned());
    let change = change();
    assert!(record_review_wait_with(&host, &change).unwrap());
    let control = host.control(&change.id).unwrap();
    assert_eq!(control.reason.as_deref(), Some("executorNeedsAction"));
    assert!(
        host.waits.lock().unwrap().contains_key("codex"),
        "the dependency belongs to the reviewer adapter, not the worker"
    );
}

#[test]
fn availability_notifications_wake_only_matching_changes() {
    let host = FakeHost::default();
    let project_a = ProjectId::from("project:a".to_owned());
    let project_b = ProjectId::from("project:b".to_owned());
    let change_a = ChangeId::from("change:a".to_owned());
    let change_b = ChangeId::from("change:b".to_owned());
    register_in(&host.waits, &project_a, &change_a, "claude");
    register_in(&host.waits, &project_b, &change_b, "codex");
    wake_availability_with(&host, "claude");
    assert_eq!(
        host.woken.lock().unwrap().as_slice(),
        &[(project_a, change_a)]
    );
    assert!(host.waits.lock().unwrap().contains_key("codex"));
}

#[test]
fn clearing_a_wait_is_atomic_with_its_registration() {
    let host = FakeHost::running("claude", ExecutorWait::Waiting);
    let change = change();
    record_worker_wait_with(&host, &change, 10).unwrap();
    clear_with(&host, &change.project_id, &change.id).unwrap();
    let control = host.control(&change.id).unwrap();
    assert!(control.playing);
    assert_eq!(control.reason, None);
    assert!(!host.registered(&change.project_id, &change.id));

    record_worker_wait_with(&host, &change, 12).unwrap();
    *host.fail_clear.lock().unwrap() = true;
    let error = clear_with(&host, &change.project_id, &change.id).unwrap_err();
    assert!(error.as_error().to_string().contains("clear write failed"));
    assert!(
        host.registered(&change.project_id, &change.id),
        "a failed clear keeps the only wake dependency for the persisted wait"
    );
}

#[test]
fn restart_rebuilds_only_persisted_waits_and_rereads_availability() {
    let project = ProjectId::from("project:test".to_owned());
    let waiting = ChangeId::from("change:waiting".to_owned());
    let paused = ChangeId::from("change:paused".to_owned());
    let host = FakeHost {
        stage: Mutex::new(Some(Stage::Running)),
        running: Mutex::new(vec![waiting.clone(), paused.clone()]),
        execution: Mutex::new(Some("claude".to_owned())),
        wait: Mutex::new(Some(ExecutorWait::Waiting)),
        ..FakeHost::default()
    };
    host.set_control(
        &waiting,
        WorkflowControl::waiting(waiting.clone(), "executorWaiting", 1),
    );
    host.set_control(
        &paused,
        WorkflowControl::paused(paused.clone(), "humanPaused", 1),
    );

    rebuild_executor_waits_with(&host, &project).unwrap();
    assert!(
        host.registered(&project, &waiting),
        "the persisted wait is reconstructed after a restart"
    );
    assert!(!host.registered(&project, &paused));

    let available = FakeHost {
        stage: Mutex::new(Some(Stage::Running)),
        running: Mutex::new(vec![waiting.clone()]),
        execution: Mutex::new(Some("claude".to_owned())),
        wait: Mutex::new(None),
        ..FakeHost::default()
    };
    available.set_control(
        &waiting,
        WorkflowControl::waiting(waiting.clone(), "executorWaiting", 1),
    );
    rebuild_executor_waits_with(&available, &project).unwrap();
    assert!(
        !available.registered(&project, &waiting),
        "re-reading availability avoids waiting on a routable instance"
    );
}

#[test]
fn restart_pause_drops_only_the_paused_wake_registrations() {
    let project = ProjectId::from("project:test".to_owned());
    let paused = ChangeId::from("change:paused".to_owned());
    let still_playing = ChangeId::from("change:playing".to_owned());
    let host = FakeHost::default();
    host.set_control(
        &paused,
        WorkflowControl::paused(paused.clone(), "hostRestart", 1),
    );
    host.set_control(
        &still_playing,
        WorkflowControl::waiting(still_playing.clone(), "executorWaiting", 1),
    );
    register_in(&host.waits, &project, &paused, "claude");
    register_in(&host.waits, &project, &still_playing, "claude");

    forget_paused_waits_with(&host, &project).unwrap();
    assert!(!host.registered(&project, &paused));
    assert!(
        host.registered(&project, &still_playing),
        "a Change that is still playing keeps its availability dependency"
    );
}

struct RepositoryHost {
    repository: Mutex<Option<sdable_core::authority_storage::AuthorityRepository>>,
    project: ProjectId,
    execution: Option<String>,
    reviewer: Option<String>,
    wait: Option<ExecutorWait>,
    waits: WaitMap,
    published: Mutex<Vec<WorkflowControl>>,
    woken: Mutex<Vec<(ProjectId, ChangeId)>>,
    summaries: Mutex<usize>,
}

impl RepositoryHost {
    fn registered(&self, project: &ProjectId, change: &ChangeId) -> bool {
        self.waits
            .lock()
            .unwrap()
            .values()
            .any(|waiting| waiting.contains(&(project.clone(), change.clone())))
    }
}

impl ExecutorWaitHost for RepositoryHost {
    fn wait_control(
        &self,
        project: &ProjectId,
        change: &ChangeId,
    ) -> Result<Option<WorkflowControl>, ErrorInput> {
        let repository = self.repository.lock().unwrap();
        repository
            .as_ref()
            .unwrap()
            .read_workflow_control(project, change)
    }
    fn save_wait(
        &self,
        project: &ProjectId,
        change: &ChangeId,
        wait: ExecutorWait,
    ) -> Result<SaveWait, ErrorInput> {
        let mut repository = self.repository.lock().unwrap();
        save_wait_control(repository.as_mut().unwrap(), project, change, wait)
    }
    fn clear_wait(
        &self,
        project: &ProjectId,
        change: &ChangeId,
    ) -> Result<Option<WorkflowControl>, ErrorInput> {
        let mut repository = self.repository.lock().unwrap();
        clear_wait_control(repository.as_mut().unwrap(), project, change)
    }
    fn classify(&self, _adapter: &str) -> Option<ExecutorWait> {
        self.wait
    }
    fn worker_turn_started_since(
        &self,
        _project: &ProjectId,
        _change: &ChangeId,
        _since: u64,
    ) -> Result<bool, ErrorInput> {
        Ok(false)
    }
    fn running_change_ids(&self, _project: &ProjectId) -> Result<Vec<ChangeId>, ErrorInput> {
        Ok(Vec::new())
    }
    fn wait_target_adapter(
        &self,
        _project: &ProjectId,
        _change: &ChangeId,
    ) -> Result<Option<String>, ErrorInput> {
        Ok(self.execution.clone())
    }
    fn selected_adapter(&self, _intent: agents::intents::AgentIntent) -> Option<String> {
        self.execution.clone()
    }
    fn reviewer_adapter(
        &self,
        _project: &ProjectId,
        _change: &ChangeId,
    ) -> Result<Option<String>, ErrorInput> {
        Ok(self.reviewer.clone())
    }
    fn register_wait(&self, project: &ProjectId, change: &ChangeId, adapter: &str) {
        register_in(&self.waits, project, change, adapter);
    }
    fn forget_wait(&self, project: &ProjectId, change: &ChangeId) {
        forget_in(&self.waits, project, change);
    }
    fn take_waiting(&self, adapter: &str) -> Vec<(ProjectId, ChangeId)> {
        self.waits
            .lock()
            .unwrap()
            .remove(adapter)
            .unwrap_or_default()
            .into_iter()
            .collect()
    }
    fn waiting_changes(&self, project: &ProjectId) -> Vec<(ProjectId, ChangeId)> {
        self.waits
            .lock()
            .unwrap()
            .values()
            .flat_map(|waiting| waiting.iter())
            .filter(|(owner, _)| owner == project)
            .cloned()
            .collect()
    }
    fn publish_wait(&self, _project: &ProjectId, _change: &ChangeId, control: &WorkflowControl) {
        self.published.lock().unwrap().push(control.clone());
    }
    fn wake_change(&self, project: &ProjectId, change: &ChangeId) {
        self.woken
            .lock()
            .unwrap()
            .push((project.clone(), change.clone()));
    }
    fn wake_summary(&self, _project: &ProjectId, _change: &ChangeId) {
        *self.summaries.lock().unwrap() += 1;
    }
}

fn real_repository_host(root: &std::path::Path) -> (RepositoryHost, ProjectId, ChangeRecord) {
    use sdable_core::authority::CommandId;
    let project = ProjectId::from("project:repo".to_owned());
    let mut repository = sdable_core::authority_storage::AuthorityRepository::create_project(
        &root.join("authority.sqlite3"),
        &project,
    )
    .unwrap();
    let draft = repository
        .create_change(
            &project,
            CommandId::from("create".to_owned()),
            sdable_core::authority::CreateChangeInput {
                title: "Executor wait".into(),
                description: "Accepted work waits for its executor".into(),
                destination_ref: Some("main".into()),
                ..Default::default()
            },
        )
        .unwrap();
    let host = RepositoryHost {
        repository: Mutex::new(Some(repository)),
        project: project.clone(),
        execution: Some("claude".to_owned()),
        reviewer: None,
        wait: Some(ExecutorWait::Waiting),
        waits: Mutex::new(BTreeMap::new()),
        published: Mutex::new(Vec::new()),
        woken: Mutex::new(Vec::new()),
        summaries: Mutex::new(0),
    };
    (host, project, draft)
}

#[test]
fn real_repository_persists_and_clears_the_waiting_control() {
    let root = tempfile::tempdir().unwrap();
    let (host, project, draft) = real_repository_host(root.path());
    let change = {
        let mut repository = host.repository.lock().unwrap();
        repository
            .as_mut()
            .unwrap()
            .begin_running_with_basis(
                &project,
                &draft.id,
                sdable_core::authority::CommandId::from("run".to_owned()),
                draft.revision,
                sdable_core::authority::AttemptId::from("attempt:repo".to_owned()),
                draft.workspace.id.clone().unwrap(),
                "main".into(),
                "basis".into(),
                "catalog".into(),
                Vec::new(),
            )
            .unwrap()
    };
    assert!(record_worker_wait_with(&host, &change, 10).unwrap());
    let waiting = host
        .repository
        .lock()
        .unwrap()
        .as_ref()
        .unwrap()
        .read_workflow_control(&host.project, &change.id)
        .unwrap()
        .unwrap();
    assert_eq!(waiting.reason.as_deref(), Some("executorWaiting"));
    assert!(host.registered(&host.project, &change.id));

    clear_with(&host, &host.project, &change.id).unwrap();
    let cleared = host
        .repository
        .lock()
        .unwrap()
        .as_ref()
        .unwrap()
        .read_workflow_control(&host.project, &change.id)
        .unwrap()
        .unwrap();
    assert!(cleared.playing);
    assert_eq!(cleared.reason, None);
    assert!(!host.registered(&host.project, &change.id));
}

#[test]
fn real_repository_keeps_a_pause_before_registration() {
    let root = tempfile::tempdir().unwrap();
    let (host, project, draft) = real_repository_host(root.path());
    let change = {
        let mut repository = host.repository.lock().unwrap();
        let change = repository
            .as_mut()
            .unwrap()
            .begin_running_with_basis(
                &project,
                &draft.id,
                sdable_core::authority::CommandId::from("run".to_owned()),
                draft.revision,
                sdable_core::authority::AttemptId::from("attempt:repo".to_owned()),
                draft.workspace.id.clone().unwrap(),
                "main".into(),
                "basis".into(),
                "catalog".into(),
                Vec::new(),
            )
            .unwrap();
        repository
            .as_mut()
            .unwrap()
            .save_workflow_control(
                &project,
                &WorkflowControl::paused(change.id.clone(), "humanPaused", 2),
            )
            .unwrap();
        change
    };
    assert!(!host.registered(&host.project, &change.id));
    assert!(record_worker_wait_with(&host, &change, 10).unwrap());
    assert!(!host.registered(&host.project, &change.id));
    let control = host
        .repository
        .lock()
        .unwrap()
        .as_ref()
        .unwrap()
        .read_workflow_control(&host.project, &change.id)
        .unwrap()
        .unwrap();
    assert!(!control.playing);
    assert_eq!(control.reason.as_deref(), Some("humanPaused"));
}

#[test]
fn real_repository_persists_reviewer_wait_under_the_reviewer_adapter() {
    let root = tempfile::tempdir().unwrap();
    let (mut host, project, draft) = real_repository_host(root.path());
    host.reviewer = Some("codex".to_owned());
    host.wait = Some(ExecutorWait::NeedsAction);
    let change = {
        let mut repository = host.repository.lock().unwrap();
        repository
            .as_mut()
            .unwrap()
            .begin_running_with_basis(
                &project,
                &draft.id,
                sdable_core::authority::CommandId::from("run".to_owned()),
                draft.revision,
                sdable_core::authority::AttemptId::from("attempt:repo".to_owned()),
                draft.workspace.id.clone().unwrap(),
                "main".into(),
                "basis".into(),
                "catalog".into(),
                Vec::new(),
            )
            .unwrap()
    };
    assert!(record_review_wait_with(&host, &change).unwrap());
    let control = host
        .repository
        .lock()
        .unwrap()
        .as_ref()
        .unwrap()
        .read_workflow_control(&project, &change.id)
        .unwrap()
        .unwrap();
    assert_eq!(control.reason.as_deref(), Some("executorNeedsAction"));
    assert!(
        host.waits.lock().unwrap().contains_key("codex"),
        "reviewer waits register against the reviewer adapter"
    );
}

#[test]
fn startup_receipt_names_the_executor_wait() {
    assert!(startup_unready(ExecutorWait::Waiting).executor_wait());
    assert!(startup_unready(ExecutorWait::NeedsAction).executor_wait());
    let waiting = serde_json::to_value(startup_unready(ExecutorWait::Waiting)).unwrap();
    assert_eq!(waiting["checks"][0]["title"], "等待执行者就绪");
    assert_eq!(waiting["checks"][0]["state"]["status"], "settled");
    let needs_action = serde_json::to_value(startup_unready(ExecutorWait::NeedsAction)).unwrap();
    assert_eq!(needs_action["checks"][0]["title"], "执行者需要处理");
}

#[test]
fn startup_observation_ignores_a_preparation_that_can_join() {
    let ready = agents::AgentInitializationState::Ready;
    assert_eq!(
        classify_startup(false, Some(&AgentConnectionAttemptState::Connecting), ready),
        None,
        "a normal preparation can be joined by the startup dispatch"
    );
    assert_eq!(
        classify_startup(true, None, ready),
        Some(ExecutorWait::Waiting)
    );
    assert_eq!(
        classify_startup(false, None, agents::AgentInitializationState::Ready),
        None
    );
}
