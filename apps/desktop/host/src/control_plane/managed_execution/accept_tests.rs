#![cfg(test)]
use super::*;
use crate::commands::acceptance_preflight::tests::QualificationFixture;
use crate::control_plane::change::ActionReadScope;
use sdable_core::acceptance::{AcceptProgress, AcceptStepState};
use std::sync::{
    Mutex,
    atomic::{AtomicU64, Ordering},
};

#[derive(Clone)]
pub(crate) struct AcceptFixture {
    pub(crate) domain: std::sync::Arc<QualificationFixture>,
    sequence: std::sync::Arc<AtomicU64>,
    reports: std::sync::Arc<Mutex<Vec<ScopedError>>>,
}
impl AcceptFixture {
    pub(crate) fn new() -> Self {
        Self {
            domain: std::sync::Arc::new(QualificationFixture::new()),
            sequence: std::sync::Arc::new(AtomicU64::new(0)),
            reports: std::sync::Arc::new(Mutex::new(vec![])),
        }
    }
    pub(crate) fn execute_with_owner(
        &self,
        request: &str,
        command: &str,
        work: impl FnOnce(&mut ManagedExecution<'_>) -> Result<AcceptProgress, ScopedError>,
    ) -> Result<AcceptProgress, ScopedError> {
        ManagedExecution::accept_in(
            self,
            self.domain.project.clone(),
            self.domain.change.as_str().into(),
            request.into(),
            command.into(),
            work,
        )
    }
    fn progress(&self, command: &str) -> AcceptProgress {
        let mut progress = AcceptProgress::new(
            self.domain.project.clone(),
            self.domain.change.clone(),
            self.domain.read().revision,
            command.into(),
        );
        progress.presented_basis = Some(self.domain.presented.clone());
        progress
    }
    fn save(&self, progress: AcceptProgress) {
        self.domain
            .controller
            .update_authority(
                &self.domain.project,
                &self.domain.change,
                &[],
                &[],
                |authority| {
                    authority.set_accept_progress(progress)?;
                    Ok(())
                },
            )
            .unwrap();
    }
    fn materialize(&self, request: &str) {
        self.domain
            .controller
            .materialize_accept_action(&self.domain.project, &self.domain.change, request)
            .unwrap();
    }
    fn raw(&self, request: &str) -> ActionExecution {
        self.domain
            .controller
            .persisted_action_snapshot(
                &self.domain.project,
                &ActionReadScope::Change(self.domain.change.clone()),
            )
            .unwrap()
            .executions_for_project(&self.domain.project)
            .into_iter()
            .find(|action| action.source_command_id.as_deref() == Some(request))
            .unwrap()
    }
    fn execute(
        &self,
        request: &str,
        command: &str,
        work: impl FnOnce() -> Result<AcceptProgress, ScopedError>,
    ) -> Result<AcceptProgress, ScopedError> {
        ManagedExecution::accept_in(
            self,
            self.domain.project.clone(),
            self.domain.change.as_str().into(),
            request.into(),
            command.into(),
            |_| work(),
        )
    }
}
impl ActionReceiptContext for AcceptFixture {
    fn retain(&self) -> std::sync::Arc<dyn ActionReceiptContext> {
        std::sync::Arc::new(self.clone())
    }
    fn change(&self) -> &change::ChangeController {
        &self.domain.controller
    }
    fn next_identity(&self) -> u64 {
        self.sequence.fetch_add(1, Ordering::SeqCst) + 1
    }
    fn publish(&self, _action: &ActionExecution) {}
    fn report(&self, error: ScopedError) {
        self.reports.lock().unwrap().push(error);
    }
}

#[test]
fn accept_receipt_borrows_original_owner_during_quiescing() {
    let fixture = AcceptFixture::new();
    let project = &fixture.domain.project;
    let permit = fixture
        .domain
        .controller
        .authority
        .write_owned_admitted::<()>(project, |_| Ok(()))
        .unwrap()
        .1;
    permit.set_phase_for_test("Quiescing");
    assert!(
        fixture
            .domain
            .controller
            .authority
            .write_owned::<()>(project, |_| Ok(()))
            .is_err()
    );
    let result = ManagedExecution::accept_in_with_owner(
        &fixture,
        project.clone(),
        fixture.domain.change.as_str().into(),
        "accept:borrowed".into(),
        "accept:borrowed".into(),
        Some(&permit),
        |_| Err(ErrorScope::named("acceptFailed").message("actual failure")),
    );
    assert!(result.is_err());
    let actions = fixture
        .domain
        .controller
        .persisted_action_snapshot_with_continuation(
            project,
            &ActionReadScope::Change(fixture.domain.change.clone()),
            &permit,
        )
        .unwrap();
    assert!(
        actions
            .executions_for_project(project)
            .iter()
            .any(
                |action| action.source_command_id.as_deref() == Some("accept:borrowed")
                    && action.status == ActionStatus::Failed
            )
    );
    assert!(
        fixture
            .domain
            .controller
            .authority
            .write_owned_continuation::<()>(project, &permit, |_| Ok(()))
            .is_ok()
    );
    permit.revoke();
    assert!(
        fixture
            .domain
            .controller
            .authority
            .write_owned_continuation::<()>(project, &permit, |_| Ok(()))
            .is_err()
    );
}

#[test]
fn accept_completion_uses_latest_persisted_revision_without_false_diagnostic() {
    let fixture = AcceptFixture::new();
    let mut progress = fixture.progress("accept:complete");
    fixture
        .execute("accept:complete", "accept:complete", || {
            for index in 0..progress.steps.len() {
                progress.steps[index].state = AcceptStepState::Active;
                fixture.save(progress.clone());
                fixture.materialize("accept:complete");
                progress.steps[index].state = AcceptStepState::Completed;
                fixture.save(progress.clone());
                fixture.materialize("accept:complete");
            }
            fixture
                .domain
                .controller
                .update_authority(
                    &fixture.domain.project,
                    &fixture.domain.change,
                    &[],
                    &[],
                    |authority| {
                        let lease = authority.acquire_writer_lease(
                            &fixture.domain.project,
                            "fixture:accept-complete",
                        )?;
                        authority.prepare_accept_finalization(
                            &fixture.domain.project,
                            &fixture.domain.change,
                            &lease,
                        )?;
                        authority.complete_accept_finalization(
                            &fixture.domain.project,
                            &fixture.domain.change,
                            &lease,
                        )?;
                        Ok(())
                    },
                )
                .unwrap();
            Ok(fixture
                .domain
                .controller
                .authority
                .read_owned(&fixture.domain.project, |authority| {
                    authority.accept_progress(&fixture.domain.change)
                })
                .unwrap()
                .unwrap())
        })
        .unwrap();
    let raw = fixture.raw("accept:complete");
    assert_eq!(raw.status, ActionStatus::Completed);
    assert!(raw.revision >= 10);
    assert!(
        raw.steps
            .iter()
            .all(|step| step.status == ActionStepStatus::Completed)
    );
    assert!(fixture.reports.lock().unwrap().is_empty());
}

#[test]
fn accept_error_settles_raw_receipt_and_recovery_failure_preserves_original_link() {
    let fixture = AcceptFixture::new();
    let mut progress = fixture.progress("accept:original");
    let mut primary = ErrorScope::named("acceptFailed").message("actual effect failed");
    primary.handling_failed(
        ErrorScope::named("errorHandlingFailed").message("actual compensation failed"),
    );
    let result = fixture.execute("accept:original", "accept:original", || {
        progress.steps[0].state = AcceptStepState::Active;
        fixture.save(progress.clone());
        fixture.materialize("accept:original");
        progress.failed = true;
        progress.failure = Some("actual effect failed".into());
        progress.steps[0].state = AcceptStepState::Failed;
        fixture.save(progress.clone());
        fixture.materialize("accept:original");
        let projected = fixture
            .domain
            .controller
            .action_snapshot(
                &fixture.domain.project,
                &ActionReadScope::Change(fixture.domain.change.clone()),
            )
            .unwrap();
        assert_eq!(
            projected
                .execution(&fixture.raw("accept:original").id)
                .unwrap()
                .status,
            ActionStatus::NeedsInput
        );
        Err(primary.clone())
    });
    assert_eq!(result.unwrap_err().error_id(), primary.error_id());
    let failed = fixture.raw("accept:original");
    assert_eq!(failed.status, ActionStatus::Failed);
    assert_eq!(
        failed.result_summary.as_ref().unwrap()["data"]["errorId"],
        serde_json::json!(primary.error_id())
    );
    assert_eq!(
        failed.result_summary.as_ref().unwrap()["data"]["handlingErrors"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    let precondition = ErrorScope::named("acceptFailed").message("recovery lease check failed");
    assert!(
        fixture
            .execute("recover:rejected", "accept:original", || Err(
                precondition.clone()
            ))
            .is_err()
    );
    let rejected = fixture.raw("recover:rejected");
    assert_eq!(rejected.status, ActionStatus::Failed);
    assert_eq!(rejected.accept_command_id(), Some("accept:original"));
    assert_eq!(
        rejected.result_summary.as_ref().unwrap()["data"]["errorId"],
        serde_json::json!(precondition.error_id())
    );
    progress.failed = false;
    progress.failure = None;
    for step in &mut progress.steps {
        step.state = AcceptStepState::Completed;
    }
    fixture
        .execute("recover:later", "accept:original", || {
            fixture.save(progress);
            fixture
                .domain
                .controller
                .update_authority(
                    &fixture.domain.project,
                    &fixture.domain.change,
                    &[],
                    &[],
                    |authority| {
                        let lease = authority.acquire_writer_lease(
                            &fixture.domain.project,
                            "fixture:accept-recovered",
                        )?;
                        authority.prepare_accept_finalization(
                            &fixture.domain.project,
                            &fixture.domain.change,
                            &lease,
                        )?;
                        authority.complete_accept_finalization(
                            &fixture.domain.project,
                            &fixture.domain.change,
                            &lease,
                        )?;
                        Ok(())
                    },
                )
                .unwrap();
            Ok(fixture
                .domain
                .controller
                .authority
                .read_owned(&fixture.domain.project, |authority| {
                    authority.accept_progress(&fixture.domain.change)
                })
                .unwrap()
                .unwrap())
        })
        .unwrap();
    assert_eq!(fixture.raw("recover:later").status, ActionStatus::Completed);
    assert_eq!(fixture.raw("accept:original"), failed);
    assert_eq!(fixture.raw("recover:rejected"), rejected);
    assert!(fixture.reports.lock().unwrap().is_empty());
}

#[test]
fn accept_owner_failure_settles_as_needs_input_while_independent_close_is_unconfirmed() {
    use sdable_core::acceptance::{
        AcceptClosing, AcceptClosingPhase, AcceptClosingRemaining, AcceptStep,
    };
    let fixture = AcceptFixture::new();
    let mut progress = fixture.progress("accept:mixed");
    let error = ErrorScope::named("acceptFailed").message("Attempt resources failed to close");
    let result = fixture.execute("accept:mixed", "accept:mixed", || {
        for step in &mut progress.steps {
            step.state = if step.step == AcceptStep::StopChangeSessions {
                AcceptStepState::Active
            } else if step.step == AcceptStep::CleanupWorktree {
                AcceptStepState::Pending
            } else {
                AcceptStepState::Completed
            };
        }
        progress.closing = Some(AcceptClosing {
            remaining: vec![AcceptClosingRemaining {
                session_id: "session:pending".into(),
                instance_id: "instance:pending".into(),
                observation_id: "observation:pending".into(),
                phase: AcceptClosingPhase::ChildReap,
                reason: "Original connection owner still closing".into(),
                diagnostic: None,
            }],
            observed_at_ms: 2,
        });
        fixture.save(progress.clone());
        fixture.materialize("accept:mixed");
        let current = fixture.raw("accept:mixed");
        fixture
            .domain
            .controller
            .update_action(
                &fixture.domain.project,
                &current.id,
                Some(current.revision),
                current.updated_at_ms + 1,
                |action| {
                    for (key, status) in [
                        ("success", ActionStepStatus::Completed),
                        ("failure", ActionStepStatus::Failed),
                        ("unconfirmed", ActionStepStatus::Active),
                    ] {
                        action.steps.push(ActionStep {
                            key: key.into(),
                            parent_key: Some("stopChangeSessions".into()),
                            status,
                            diagnostic: (status == ActionStepStatus::Failed).then(|| {
                                serde_json::json!(crate::response::AppResponse::failure(
                                    sdable_core::session_context::OutputLocale::EnUs,
                                    error.clone()
                                ))
                            }),
                            ..Default::default()
                        });
                    }
                    Ok(())
                },
            )
            .unwrap();
        progress.failed = true;
        progress.failure = Some(error.technical_detail.clone());
        progress
            .step_mut(AcceptStep::StopChangeSessions)
            .unwrap()
            .diagnostic = Some(serde_json::json!(crate::response::AppResponse::failure(
            sdable_core::session_context::OutputLocale::EnUs,
            error.clone()
        )));
        fixture.save(progress.clone());
        Err(error.clone())
    });
    assert_eq!(result.unwrap_err().error_id(), error.error_id());
    let raw = fixture.raw("accept:mixed");
    assert_eq!(raw.status, ActionStatus::NeedsInput);
    raw.validate().unwrap();
    assert_eq!(
        raw.steps
            .iter()
            .find(|step| step.key == "success")
            .unwrap()
            .status,
        ActionStepStatus::Completed
    );
    assert_eq!(
        raw.steps
            .iter()
            .find(|step| step.key == "failure")
            .unwrap()
            .status,
        ActionStepStatus::Failed
    );
    let unconfirmed = raw
        .steps
        .iter()
        .find(|step| step.key == "unconfirmed")
        .unwrap();
    assert_eq!(unconfirmed.status, ActionStepStatus::Active);
    assert!(unconfirmed.finished_at_ms.is_none());
    assert_eq!(
        raw.result_summary.as_ref().unwrap()["data"]["errorId"],
        serde_json::json!(error.error_id())
    );
    assert!(!progress.workspace_cleanup_admissible());
    assert!(fixture.reports.lock().unwrap().is_empty());
}

#[cfg(target_os = "macos")]
pub(crate) fn relation_readback(resource: ActionStep) {
    use sdable_core::{acceptance::AcceptStep, authority_storage::AuthorityRepository};
    let fixture = AcceptFixture::new();
    let mut progress = fixture.progress("accept:relations");
    progress
        .step_mut(AcceptStep::StopChangeSessions)
        .unwrap()
        .state = AcceptStepState::Active;
    fixture.save(progress.clone());
    ManagedExecution::accept_in(
        &fixture,
        fixture.domain.project.clone(),
        fixture.domain.change.as_str().into(),
        "accept:relations".into(),
        "accept:relations".into(),
        |owner| {
            owner.admit_children("stopChangeSessions", vec![resource.clone()])?;
            let (result, projection_errors) = owner.domain_progress(|producer| async move {
                crate::control_plane::blocking::run(
                    "Relation readback connection close",
                    move || crate::agent_runtime::close_with_progress(producer),
                )
                .await
                .map_err(|error| ErrorScope::named("acceptFailed").capture(error))
            });
            assert!(projection_errors.is_empty(), "{projection_errors:?}");
            assert!(result?.remaining.is_empty());
            Ok(progress.clone())
        },
    )
    .unwrap();
    let initial = fixture.raw("accept:relations");
    let path = fixture
        .domain
        .controller
        .image_resources(&fixture.domain.project)
        .unwrap()
        .with_extension("sqlite3");
    let read = || {
        let repository = AuthorityRepository::open_project(&path, &fixture.domain.project).unwrap();
        repository
            .actions_for_change(&fixture.domain.project, &fixture.domain.change)
            .unwrap()
            .executions_for_project(&fixture.domain.project)
            .into_iter()
            .find(|action| action.id == initial.id)
            .unwrap()
    };
    let current = read();
    assert_eq!(current, initial);
    let current_wire = serde_json::to_value(&current).unwrap();
    let independent = current
        .steps
        .iter()
        .filter(|step| step.parent_key.as_deref() == Some("stopChangeSessions"))
        .collect::<Vec<_>>();
    assert_eq!(independent.len(), 2);
    assert!(
        independent
            .iter()
            .all(|step| step.depends_on == Some(Vec::new()))
    );
    assert!(independent.iter().any(|step| step.key == resource.key));
    assert!(
        independent
            .iter()
            .any(|step| step.key.starts_with("acp:") && step.status == ActionStepStatus::Completed)
    );

    let mut old_wire = current_wire.clone();
    for step in old_wire["steps"].as_array_mut().unwrap() {
        step.as_object_mut().unwrap().remove("dependsOn");
    }
    let historical_source: ActionExecution = serde_json::from_value(old_wire.clone()).unwrap();
    let historical_json = serde_json::to_string(&historical_source).unwrap();
    let connection = rusqlite::Connection::open(&path).unwrap();
    connection
        .execute(
            "UPDATE work_actions SET record_json=?1 WHERE id=?2",
            rusqlite::params![
                &historical_json,
                initial.id.as_str()
            ],
        )
        .unwrap();
    drop(connection);
    let historical = read();
    assert!(
        historical
            .steps
            .iter()
            .all(|step| step.depends_on.is_none())
    );
    assert_eq!(serde_json::to_value(&historical).unwrap(), old_wire);
    let connection = rusqlite::Connection::open(&path).unwrap();
    let untouched: String = connection
        .query_row(
            "SELECT record_json FROM work_actions WHERE id=?1",
            [initial.id.as_str()],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(untouched, historical_json);
    println!(
        "SDABLE_PROGRESS_RELATION_READBACK={}",
        serde_json::json!({
            "source":"ActualAccept admission, real ACP close owner, SQLite reopen",
            "limits":"resource admission only; controlled local process, no native App or real Agent Provider",
            "current":current,
            "historicalControl":historical,
        })
    );
    assert!(fixture.reports.lock().unwrap().is_empty());
}

#[test]
fn recovery_action_initializes_cleanup_child_without_old_sample() {
    let fixture = AcceptFixture::new();
    let child = || ActionStep {
        key: "workspace-cleanup".into(),
        label: Some("workspace".into()),
        ..Default::default()
    };
    let _ = ManagedExecution::accept_in(
        &fixture,
        fixture.domain.project.clone(),
        fixture.domain.change.as_str().into(),
        "accept:old-sample".into(),
        "accept:old-sample".into(),
        |owner| {
            owner.admit_children("cleanupWorktree", vec![child()])?;
            owner.start_child("workspace-cleanup")?;
            owner
                .receipt
                .dependency_fact(
                    "workspace-cleanup",
                    ActionStepStatus::Active,
                    Some("old sample count 17".into()),
                    None,
                    None,
                    None,
                )
                .map_err(|e| ErrorScope::named("acceptFailed").capture(e))?;
            Err(ErrorScope::named("acceptFailed").message("old cleanup stopped"))
        },
    );
    let old = fixture.raw("accept:old-sample");
    assert!(
        old.steps
            .iter()
            .any(|step| step.detail.as_deref() == Some("old sample count 17"))
    );
    let mut progress = fixture.progress("accept:old-sample");
    for step in &mut progress.steps {
        step.state = if step.step == sdable_core::acceptance::AcceptStep::CleanupWorktree {
            AcceptStepState::Active
        } else {
            AcceptStepState::Completed
        };
    }
    fixture.save(progress);
    let _ = ManagedExecution::accept_in(
        &fixture,
        fixture.domain.project.clone(),
        fixture.domain.change.as_str().into(),
        "recover:new-sample".into(),
        "accept:old-sample".into(),
        |owner| {
            fixture.materialize("recover:new-sample");
            owner.refresh_accept_receipt()?;
            let before = fixture.raw("recover:new-sample");
            assert_ne!(before.id, old.id);
            assert!(
                before
                    .steps
                    .iter()
                    .all(|step| step.detail.as_deref() != Some("old sample count 17"))
            );
            owner.admit_children("cleanupWorktree", vec![child()])?;
            let current = fixture.raw("recover:new-sample");
            let new_child = current
                .steps
                .iter()
                .find(|step| step.key == "workspace-cleanup")
                .unwrap();
            assert_eq!(new_child.status, ActionStepStatus::Pending);
            assert!(new_child.detail.is_none());
            Err(ErrorScope::named("acceptFailed").message("stop fixture before any new sample"))
        },
    );
    assert!(
        fixture
            .raw("accept:old-sample")
            .steps
            .iter()
            .any(|step| step.detail.as_deref() == Some("old sample count 17"))
    );
}

mod closing_benchmark;
