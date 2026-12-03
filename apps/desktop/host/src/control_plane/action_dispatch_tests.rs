#![cfg(test)]
use super::*;
use sdable_core::{
    authority_storage::AuthorityRepository,
    error::{ErrorScope, ScopedError},
    session::SessionStore,
};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicU64, Ordering},
};

#[test]
fn recovered_startup_settles_original_action_and_fences_stale_change() {
    let fixture = Fixture::new(vec![]);
    let change = fixture
        .change
        .authority
        .write_owned(&fixture.project, |authority| {
            authority
                .create_change(
                    &fixture.project,
                    "startup-test-create".to_string().into(),
                    sdable_core::authority::CreateChangeInput {
                        title: "startup".into(),
                        description: "startup recovery".into(),
                        ..Default::default()
                    },
                )
                .map_err(ErrorInput::from)
        })
        .unwrap();
    let mut receipt = TypedActionDispatch::begin_bound_in(
        &fixture,
        ActionKey::ApproveAndRun,
        fixture.project.clone(),
        Some(change.id.as_str().to_owned()),
        ActionActor::Human,
        Duration::from_secs(30),
        None,
        None,
        Some("original".into()),
        Some(serde_json::json!({"startupRequest": {"expectedRevision": change.revision}})),
    )
    .unwrap();
    receipt
        .plan(sdable_core::action::startup::plan(&[]).unwrap())
        .unwrap();
    for key in [
        "preflight",
        "managedTools",
        "workspacePreparation",
        "runtimeRecovery",
    ] {
        receipt.start_step(key).unwrap();
        receipt
            .dependency_step(key, ActionStepStatus::Completed, None)
            .unwrap();
    }
    receipt.start_step("agentStartup").unwrap();
    let mut failure = ErrorScope::named("changeStartupFailed").message("receipt interrupted");
    receipt.record_step_failure("agentStartup", &mut failure);
    receipt.observe_failure(&mut failure);
    let original = fixture.current(receipt.id());
    assert_eq!(original.status, ActionStatus::Failed);
    let original_diagnostic = original.result_summary.clone().unwrap();
    let mut stale = change.clone();
    stale.revision += 1;
    assert!(
        managed_execution::ManagedExecution::claim_original_startup_recovery_in(
            &fixture, &original, &stale,
        )
        .is_err()
    );
    assert_eq!(fixture.current(receipt.id()).status, ActionStatus::Failed);
    let mut owner = managed_execution::ManagedExecution::claim_original_startup_recovery_in(
        &fixture, &original, &change,
    )
    .unwrap();
    tauri::async_runtime::block_on(owner.observe_startup_step_off_worker(&change, "agentStartup")).unwrap();
    tauri::async_runtime::block_on(owner.settle_startup_off_worker(
        serde_json::json!({"sessionId":"original-session"}),
        change.revision,
    )).unwrap();
    let recovered = fixture.current(receipt.id());
    assert_eq!(recovered.id, original.id);
    assert_eq!(recovered.source_command_id.as_deref(), Some("original"));
    assert_eq!(recovered.status, ActionStatus::Completed);
    let summary = recovered.result_summary.unwrap();
    assert_eq!(summary["startupResult"]["sessionId"], "original-session");
    assert_eq!(
        summary["data"]["errorId"],
        original_diagnostic["data"]["errorId"]
    );
}

#[test]
fn managed_receipt_continues_after_quiescing_and_revokes_on_drop() {
    let fixture = Fixture::new(vec![]);
    let receipt = fixture.begin().unwrap();
    let mut owner = managed_execution::ManagedExecution::from_receipt(receipt);
    let id = owner.id().clone();
    let permit = owner.receipt.continuation.as_ref().unwrap().0.clone();
    fixture.lifecycle().set("Quiescing");
    assert!(
        fixture
            .change
            .authority
            .write_owned(&fixture.project, |_| Ok::<(), ErrorInput>(()))
            .is_err()
    );
    owner.receipt.start_step("dispatching").unwrap();
    owner
        .receipt
        .dependency_step("dispatching", ActionStepStatus::Completed, None)
        .unwrap();
    fixture.lifecycle().set("Closing");
    owner.receipt.complete(None, None).unwrap();
    drop(owner);
    assert!(
        fixture
            .change
            .authority
            .write_owned_continuation(&fixture.project, &permit, |_| Ok::<(), ErrorInput>(()))
            .is_err()
    );
    assert_eq!(fixture.reopened(&id).status, ActionStatus::Completed);
}

#[test]
fn managed_receipt_failure_during_close_preserves_original_and_can_retry() {
    let fixture = Fixture::new(vec![]);
    let receipt = fixture.begin().unwrap();
    let mut owner = managed_execution::ManagedExecution::from_receipt(receipt);
    let id = owner.id().clone();
    fixture.reject_completed_receipt();
    fixture.lifecycle().set("Quiescing");
    let error = owner.receipt.complete(None, None).unwrap_err();
    assert!(
        format!("{error:?}").contains("injected mandatory result commit failure"),
        "{error:?}"
    );
    fixture.restore_registered_receipt_layout();
    assert_eq!(
        owner.receipt.current().unwrap().status,
        ActionStatus::Active
    );
    fixture.lifecycle().set("Closing");
    owner.receipt.complete(None, None).unwrap();
    drop(owner);
    assert_eq!(fixture.reopened(&id).status, ActionStatus::Completed);
}

#[derive(Clone)]
pub(crate) struct Fixture {
    _directory: Arc<tempfile::TempDir>,
    pub(crate) path: std::path::PathBuf,
    pub(crate) project: ProjectId,
    session: SessionId,
    change: Arc<change::ChangeController>,
    sequence: Arc<AtomicU64>,
    publications: Arc<Mutex<Vec<ActionExecution>>>,
    panic_publications: Vec<u64>,
    reports: Arc<Mutex<Vec<ScopedError>>>,
    recovery: Option<Arc<project_handle::ProjectLifecycle>>,
    lifecycle: Arc<project_handle::ProjectLifecycle>,
}

impl Fixture {
    pub(crate) fn change_controller(&self) -> &change::ChangeController {
        &self.change
    }
    pub(crate) fn new(panic_publications: Vec<u64>) -> Self {
        Self::with_recovery(panic_publications, None)
    }
    fn with_recovery(
        panic_publications: Vec<u64>,
        recovery: Option<Arc<project_handle::ProjectLifecycle>>,
    ) -> Self {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("project.sqlite3");
        let project = ProjectId::from("action-owner-combinations".to_string());
        sdable_core::project_storage::ProjectDatabase::create(&path, &project).unwrap();
        let mut store = SessionStore::default();
        let session = store
            .open_global_session(
                &project,
                sdable_core::session::SessionSpace::Changes,
                "codex".into(),
                "open".into(),
            )
            .unwrap()
            .id;
        store
            .persist_project_delta(&path, &project, &SessionStore::default())
            .unwrap();
        let principles = directory.path().join("principles.json");
        let change = change::ChangeController::new(behavior::BehaviorController::new(
            crate::config_store::principle_fixture(&principles),
            principles,
            None,
        ));
        let images = directory.path().join("images");
        std::fs::create_dir(&images).unwrap();
        let lifecycle = recovery
            .clone()
            .unwrap_or_else(project_handle::ProjectLifecycle::active_for_test);
        change
            .register_with_lifecycle(
                project.clone(),
                AuthorityRepository::open_project(&path, &project).unwrap(),
                images,
                lifecycle.clone(),
            )
            .unwrap();
        Self {
            _directory: Arc::new(directory),
            path,
            project,
            session,
            change: Arc::new(change),
            sequence: Arc::new(AtomicU64::new(0)),
            publications: Arc::new(Mutex::new(Vec::new())),
            panic_publications,
            reports: Arc::new(Mutex::new(Vec::new())),
            recovery,
            lifecycle,
        }
    }

    pub(super) fn lifecycle(&self) -> &Arc<project_handle::ProjectLifecycle> {
        &self.lifecycle
    }

    pub(super) fn begin(&self) -> Result<TypedActionDispatch<'_>, ErrorInput> {
        TypedActionDispatch::begin_in(
            self,
            ActionKey::AgentTurn,
            self.project.clone(),
            Some(self.session.as_str().to_owned()),
            ActionActor::Human,
            Duration::from_secs(30),
        )
        .map(|mut receipt| {
            receipt.publish_admission();
            receipt
        })
    }

    pub(super) fn begin_key(&self, key: ActionKey) -> Result<TypedActionDispatch<'_>, ErrorInput> {
        TypedActionDispatch::begin_in(
            self,
            key,
            self.project.clone(),
            None,
            ActionActor::Human,
            Duration::from_secs(30),
        )
        .map(|mut receipt| {
            receipt.publish_admission();
            receipt
        })
    }
    pub(super) fn reject_completed_receipt(&self) {
        rusqlite::Connection::open(&self.path).unwrap().execute_batch(
            "CREATE TRIGGER reject_managed_completion BEFORE UPDATE ON work_actions WHEN json_extract(NEW.record_json,'$.status')='completed' BEGIN SELECT RAISE(ABORT,'injected mandatory result commit failure'); END;"
        ).unwrap();
    }
    pub(super) fn restore_registered_receipt_layout(&self) {
        rusqlite::Connection::open(&self.path)
            .unwrap()
            .execute_batch("DROP TRIGGER reject_managed_completion;")
            .unwrap();
    }
    pub(crate) fn current(&self, id: &ActionExecutionId) -> ActionExecution {
        current_execution(self, &self.project, id).unwrap()
    }

    fn reopened(&self, id: &ActionExecutionId) -> ActionExecution {
        AuthorityRepository::open_project(&self.path, &self.project)
            .unwrap()
            .action_receipts(&self.project, &id)
            .unwrap()
            .execution(id)
            .unwrap()
            .clone()
    }
}

impl ActionReceiptContext for Fixture {
    fn recovery_lifecycle(&self) -> Option<&Arc<project_handle::ProjectLifecycle>> {
        self.recovery.as_ref()
    }
    fn retain(&self) -> Arc<dyn ActionReceiptContext> {
        Arc::new(self.clone())
    }
    fn change(&self) -> &change::ChangeController {
        &self.change
    }
    fn next_identity(&self) -> u64 {
        self.sequence.fetch_add(1, Ordering::SeqCst) + 1
    }
    fn publish(&self, execution: &ActionExecution) {
        assert_eq!(self.reopened(&execution.id), *execution);
        let publication = {
            let mut observed = self.publications.lock().unwrap();
            observed.push(execution.clone());
            observed.len() as u64
        };
        if self.panic_publications.contains(&publication) {
            panic!("injected Action publication failure {publication}");
        }
    }
    fn report(&self, error: ScopedError) {
        self.reports.lock().unwrap().push(error);
    }
}

#[test]
fn original_removal_action_uses_candidate_authority_without_opening_business() {
    let lifecycle = project_handle::ProjectLifecycle::preparing();
    lifecycle.set("Activating");
    let fixture = Fixture::with_recovery(vec![], Some(lifecycle));
    assert!(
        fixture
            .change
            .authority
            .write_owned(&fixture.project, |_| Ok::<(), ErrorInput>(()))
            .is_err()
    );
    let mut receipt = TypedActionDispatch::admit_stop_all(
        &fixture,
        fixture.project.clone(),
        "original-removal".into(),
    )
    .unwrap();
    let id = receipt.id().clone();
    receipt.publish_admission();
    receipt
        .plan(ActionDefinition::registered(ActionKey::StopAll).initial_steps())
        .unwrap();
    for step in ["settleChanges", "stopTurns", "stopRuntimes"] {
        receipt.start_step(step).unwrap();
        receipt
            .settle_step(step, Ok(managed_execution::StepResult::Completed(())))
            .unwrap();
    }
    let original = crate::StopProjectExecutionResult {
        stopped_change_count: 0,
        stopped_runtime_count: 0,
        cancelled_turn_count: 0,
        stopped_changes: vec![],
        stopped_runtimes: vec![],
        cancelled_turn_session_ids: vec![],
        released_transport_session_ids: vec![],
        preserved_session_ids: vec![],
        failures: vec![],
        pending: vec![],
    };
    receipt
        .complete(Some(serde_json::to_value(&original).unwrap()), None)
        .unwrap();
    let actual = fixture.reopened(&id);
    assert_eq!(actual.status, ActionStatus::Completed);
    assert_eq!(
        actual.source_command_id.as_deref(),
        Some("original-removal")
    );
    assert!(
        fixture
            .change
            .authority
            .write_owned(&fixture.project, |_| Ok::<(), ErrorInput>(()))
            .is_err()
    );
    let actions = fixture
        .change
        .authority
        .read_owned_recovery(
            &fixture.project,
            fixture.recovery.as_ref().unwrap(),
            |authority| {
                authority
                    .read_fixture_domains(
                        &fixture.project,
                        &sdable_core::work_storage::FixtureSelection::Actions,
                    )
                    .map(|snapshot| snapshot.actions)
                    .map_err(ErrorInput::from)
            },
        )
        .unwrap();
    let replay = crate::commands::project_execution_stop::completed_removal_stop(
        &actions,
        &fixture.project,
        "original-removal",
    )
    .unwrap()
    .unwrap();
    assert_eq!(
        serde_json::to_value(replay).unwrap(),
        serde_json::to_value(original).unwrap()
    );
    assert!(
        crate::commands::project_execution_stop::completed_removal_stop(
            &actions,
            &fixture.project,
            "different-request"
        )
        .unwrap()
        .is_none()
    );
}

#[test]
fn new_turn_plan_requires_dispatch_handoff_and_preserves_admitted_history() {
    let fixture = Fixture::new(vec![]);
    let mut dispatch = fixture.begin().unwrap();
    let id = dispatch.id().clone();
    assert!(
        dispatch
            .dependency_step("generating", ActionStepStatus::Active, None)
            .is_err()
    );
    assert_eq!(
        fixture.reopened(&id).steps[1].status,
        ActionStepStatus::Pending
    );
    dispatch
        .dependency_step("dispatching", ActionStepStatus::Active, None)
        .unwrap();
    dispatch
        .dependency_step("dispatching", ActionStepStatus::Completed, None)
        .unwrap();
    dispatch
        .dependency_step("generating", ActionStepStatus::Active, None)
        .unwrap();
    assert_eq!(
        fixture.reopened(&id).steps[1].depends_on,
        Some(vec!["dispatching".into()])
    );

    fixture
        .change
        .update_action(&fixture.project, &id, None, now_ms().unwrap(), |action| {
            action.steps[1].depends_on = None;
            Ok(())
        })
        .unwrap();
    assert!(fixture.reopened(&id).steps[1].depends_on.is_none());
}

#[test]
fn admission_projection_and_failure_projection_unwind_keep_original_receipt_identity() {
    let fixture = Fixture::new(vec![1, 2]);
    let mut dispatch = fixture.begin().unwrap();
    let id = dispatch.id().clone();
    assert_eq!(fixture.current(&id).status, ActionStatus::Active);
    assert_eq!(fixture.reports.lock().unwrap().len(), 1);
    let mut error =
        ErrorScope::named("agentTurnFailed").message("actual operation failed after admission");
    dispatch.observe_interruption(&mut error).unwrap();
    let receipt = fixture.current(&id);
    assert_eq!(receipt.status, ActionStatus::Failed);
    assert_eq!(receipt.error_code, Some(error.code));
    assert_eq!(
        receipt.result_summary.as_ref().unwrap()["data"]["errorId"],
        error.error_id().unwrap()
    );
    assert_eq!(fixture.reports.lock().unwrap().len(), 2);
    drop(dispatch);
    let response =
        serde_json::to_value(crate::response::CommandError::Failure(error.clone())).unwrap();
    assert_eq!(
        response["data"]["errorId"],
        receipt.result_summary.unwrap()["data"]["errorId"]
    );
    assert_eq!(fixture.reopened(&id), fixture.current(&id));
    assert_eq!(
        fixture.publications.lock().unwrap().len(),
        2,
        "Drop must not fabricate another receipt"
    );
}

#[test]
fn committed_success_survives_projection_unwind_observation_and_dispatch_drop() {
    let fixture = Fixture::new(vec![2]);
    let mut dispatch = fixture.begin().unwrap();
    let id = dispatch.id().clone();
    dispatch
        .complete(Some(serde_json::json!({"provider":"completed"})), Some(42))
        .unwrap();
    let committed = fixture.current(&id);
    assert_eq!(committed.status, ActionStatus::Completed);
    assert_eq!(
        committed.result_summary,
        Some(serde_json::json!({"provider":"completed"}))
    );
    assert_eq!(fixture.reports.lock().unwrap().len(), 1);
    drop(dispatch);
    assert_eq!(fixture.current(&id), committed);
    assert_eq!(fixture.reopened(&id), committed);
    assert_eq!(fixture.publications.lock().unwrap().len(), 2);
}

#[test]
fn preview_capture_admission_persists_bound_identity_before_publication() {
    let fixture = Fixture::new(vec![]);
    let attempt = sdable_core::authority::AttemptId::from("capture-attempt".to_owned());
    let summary =
        serde_json::json!({"captureId":"capture-original","serviceId":"web","attemptId":attempt});
    let mut capture = TypedActionDispatch::begin_bound_in(
        &fixture,
        ActionKey::PreviewCapture,
        fixture.project.clone(),
        None,
        ActionActor::Human,
        Duration::from_secs(30),
        None,
        Some(attempt.clone()),
        None,
        Some(summary.clone()),
    )
    .unwrap();
    capture.publish_admission();
    let admitted = fixture.current(capture.id());
    assert_eq!(admitted.attempt_id, Some(attempt));
    assert_eq!(admitted.result_summary, Some(summary));
    assert_eq!(
        fixture.publications.lock().unwrap().first(),
        Some(&admitted)
    );
    assert!(capture.update(|action| action.attempt_id = None).is_err());
    assert_eq!(fixture.current(capture.id()), admitted);
}

#[test]
fn stop_all_admission_persists_source_command_before_publication() {
    let fixture = Fixture::new(vec![]);
    let mut stop = TypedActionDispatch::begin_bound_in(
        &fixture,
        ActionKey::StopAll,
        fixture.project.clone(),
        None,
        ActionActor::Human,
        Duration::from_secs(30),
        None,
        None,
        Some("stop-command-original".into()),
        None,
    )
    .unwrap();
    stop.publish_admission();
    let admitted_stop = fixture.current(stop.id());
    assert_eq!(
        admitted_stop.source_command_id.as_deref(),
        Some("stop-command-original")
    );
    assert_eq!(
        fixture.publications.lock().unwrap().last(),
        Some(&admitted_stop)
    );
}

#[test]
fn preview_admission_records_original_attempt_basis() {
    let fixture = Fixture::new(Vec::new());
    let attempt = sdable_core::authority::AttemptId::from("attempt:original".to_string());
    let change = fixture
        .change
        .authority
        .write_owned(&fixture.project, |authority| {
            authority
                .create_change(
                    &fixture.project,
                    "preview-test".to_string().into(),
                    sdable_core::authority::CreateChangeInput {
                        title: "Preview test".into(),
                        description: "Exercise Preview receipt basis".into(),
                        ..Default::default()
                    },
                )
                .map_err(ErrorInput::from)
        })
        .unwrap();
    let receipt = TypedActionDispatch::begin_bound_in(
        &fixture,
        ActionKey::StartPreview,
        fixture.project.clone(),
        Some(change.id.as_str().to_owned()),
        ActionActor::Human,
        Duration::from_secs(30),
        None,
        Some(attempt.clone()),
        None,
        None,
    )
    .unwrap();
    let action = current_execution(&fixture, &fixture.project, receipt.id()).unwrap();
    assert_eq!(action.attempt_id, Some(attempt));
    assert_eq!(action.change_id, Some(change.id));
}

#[test]
fn operation_progress_publishes_changed_steps_and_journals_only_settlement() {
    let fixture = Fixture::new(vec![]);
    let journals = crate::project_data::ProjectJournals::new();
    let path = fixture.path.with_file_name("operation-diagnostics.jsonl");
    journals.register(&fixture.project, path.clone()).unwrap();
    let mut owner = fixture.begin().unwrap();

    owner.start_step("dispatching").unwrap();
    let active = fixture.current(owner.id());
    let publications = fixture.publications.lock().unwrap().len();
    owner.start_step("dispatching").unwrap();
    assert_eq!(fixture.current(owner.id()).revision, active.revision);
    assert_eq!(fixture.publications.lock().unwrap().len(), publications);
    journals.append(&active).unwrap();
    assert!(!path.exists());

    owner.complete(None, None).unwrap();
    let completed = fixture.current(owner.id());
    journals.append(&completed).unwrap();
    assert_eq!(
        sdable_core::action::ActionJournal::read(&path).unwrap(),
        vec![sdable_core::action::ActionJournalRecord::from(&completed)]
    );
}
