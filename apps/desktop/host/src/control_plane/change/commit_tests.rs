#![cfg(test)]
use super::tests::{database_path, make_controller, reopen_controller};
use super::*;
use sdable_core::{
    ProjectId,
    action::{commit::*, *},
    authority::{AttemptId, ChangeId, CommandId},
    candidate_gate::{CandidateGateOutcome, CandidateGateResult},
    evidence::*,
};

fn action(id: &str, kind: ActionKey, change: &ChangeId) -> ActionExecution {
    let definition = ActionDefinition::registered(kind);
    ActionExecution {
        id: ActionExecutionId::from(id.to_string()),
        project_id: ProjectId::from("p".to_string()),
        change_id: Some(change.clone()),
        attempt_id: Some(AttemptId::from("attempt".to_string())),
        session_id: None,
        kind,
        domain: definition.domain,
        actor: ActionActor::Human,
        title: "Commit test".into(),
        presentation: definition.presentation,
        status: ActionStatus::Completed,
        started_at_ms: 1,
        updated_at_ms: 1,
        deadline_at_ms: 100,
        objective: None,
        trigger: None,
        supersedes_execution_id: None,
        material_basis: Some("material".into()),
        configuration_basis: Some("configuration".into()),
        result_reason: None,
        result_source_turn_id: None,
        source_command_id: None,
        confirmation_basis: None,
        steps: definition
            .steps
            .iter()
            .map(|key| ActionStep {
                key: (*key).into(),
                status: ActionStepStatus::Completed,
                detail: None,
                ..Default::default()
            })
            .collect(),
        outputs: vec![],
        blocker: None,
        next_action: None,
        error_code: None,
        recoverable: false,
        result_summary: None,
        projection_revision: None,
        revision: 0,
    }
}
fn fixture() -> (tempfile::TempDir, ChangeController, ChangeId) {
    let dir = tempfile::tempdir().unwrap();
    let mut authority = AuthorityStore::default();
    let project = ProjectId::from("p".to_string());
    let draft = authority
        .create_change_with_description(
            &project,
            CommandId::from("create".to_string()),
            "Commit".into(),
            "Proof transaction".into(),
            vec![],
            vec![],
            vec![],
            Some("main".into()),
        )
        .unwrap();
    let change = authority
        .begin_running_with_basis(
            &project,
            &draft.id,
            CommandId::from("run".to_string()),
            draft.revision,
            AttemptId::from("attempt".to_string()),
            draft.workspace.id.clone().unwrap(),
            "main".into(),
            "head".into(),
            "catalog".into(),
            vec![],
        )
        .unwrap();
    let controller = make_controller(authority, dir.path().join("authority.json"));
    (dir, controller, change.id)
}
fn submit(
    controller: &ChangeController,
    action: &ActionExecution,
) -> Result<EvidenceSubmissionResult, sdable_core::error::ErrorInput> {
    controller
        .authority
        .write_owned(&action.project_id, |repository| {
            repository
                .submit_evidence(
                    &action.project_id,
                    action.change_id.as_ref().unwrap(),
                    action.attempt_id.as_ref().unwrap(),
                    None,
                    EvidenceInput {
                        summary: "Observed result; native and live Agent scope remains explicit"
                            .into(),
                        kind: EvidenceKind::Text,
                        content: format!("observation {}", action.id.as_str()),
                    },
                    vec![],
                    "material".into(),
                    EvidenceProvenance {
                        source: EvidenceSource::HumanAdmission,
                        source_action_execution: Some(action.id.clone()),
                    },
                    action.id.as_str().into(),
                    Some(action.clone()),
                )
                .map_err(ErrorInput::from)
        })
}

fn gate(action: &ActionExecution) -> CandidateGateResult {
    CandidateGateResult {
        project_id: action.project_id.clone(),
        change_id: action.change_id.clone().unwrap(),
        attempt_id: action.attempt_id.clone().unwrap(),
        action_execution_id: action.id.clone(),
        material_basis: "material".into(),
        configuration_basis: "configuration".into(),
        outcome: CandidateGateOutcome::Succeeded,
        reason: None,
    }
}

#[test]
fn evidence_action_and_history_rollback_together_without_pending_bridge() {
    let (_dir, controller, change) = fixture();
    let admitted = action("admit", ActionKey::AdmitEvidence, &change);
    let path = database_path(&controller, &admitted.project_id);
    let fault = rusqlite::Connection::open(&path).unwrap();
    controller.authority.write_owned(&admitted.project_id, |repo| {
        repo.configure_test_writer("CREATE TEMP TRIGGER reject_history BEFORE INSERT ON change_history_events BEGIN SELECT RAISE(ABORT,'history failure'); END;")
    }).unwrap();
    assert!(submit(&controller, &admitted).is_err());
    let scope = ActionReadScope::Change(change.clone());
    let work = controller
        .read_fixture_domains(&admitted.project_id, &scope.fixture_selection())
        .unwrap();
    assert!(work.actions.execution(&admitted.id).is_none());
    assert!(work.actions.pending_commits().is_empty());
    assert!(
        work.evidence
            .evidence_for_change(&admitted.project_id, &change)
            .is_empty()
    );
    controller
        .authority
        .write_owned(&admitted.project_id, |repo| repo.configure_test_writer("DROP TRIGGER reject_history"))
        .unwrap();
    let result = submit(&controller, &admitted).unwrap();
    let history_before: i64 = fault
        .query_row("SELECT COUNT(*) FROM change_history_events", [], |row| {
            row.get(0)
        })
        .unwrap();
    let replay = submit(&controller, &admitted).unwrap();
    assert_eq!(result, replay);
    assert_eq!(
        fault
            .query_row("SELECT COUNT(*) FROM change_history_events", [], |row| row
                .get::<_, i64>(
                0
            ))
            .unwrap(),
        history_before
    );
    drop(controller);
    let restored = reopen_controller(path);
    let work = restored
        .read_fixture_domains(&admitted.project_id, &scope.fixture_selection())
        .unwrap();
    assert_eq!(
        work.actions.execution(&admitted.id).unwrap().status,
        ActionStatus::Completed
    );
    assert_eq!(
        work.evidence.submission_receipt(admitted.id.as_str()),
        Some(result)
    );
}

#[test]
fn gate_failure_leaves_active_action_and_no_false_success_then_retries_once() {
    let (_dir, controller, change) = fixture();
    let completed = action("gate", ActionKey::VerifyCandidate, &change);
    let mut active = completed.clone();
    active.status = ActionStatus::Active;
    controller.put_action(active).unwrap();
    controller.authority.write_owned(&completed.project_id, |repo| {
        repo.configure_test_writer("CREATE TEMP TRIGGER reject_gate BEFORE INSERT ON work_gate_results BEGIN SELECT RAISE(ABORT,'gate failure'); END;")
    }).unwrap();
    assert!(
        controller
            .commit_gate_result(completed.clone(), gate(&completed))
            .is_err()
    );
    let scope = ActionReadScope::Change(change.clone());
    let work = controller
        .read_fixture_domains(&completed.project_id, &scope.fixture_selection())
        .unwrap();
    assert_eq!(
        work.actions.execution(&completed.id).unwrap().status,
        ActionStatus::Active
    );
    assert!(work.actions.pending_commits().is_empty());
    assert!(
        work.gates
            .results_for_change(&completed.project_id, &change)
            .is_empty()
    );
    controller
        .authority
        .write_owned(&completed.project_id, |repo| repo.configure_test_writer("DROP TRIGGER reject_gate"))
        .unwrap();
    let result = controller
        .commit_gate_result(completed.clone(), gate(&completed))
        .unwrap();
    assert_eq!(
        controller
            .commit_gate_result(completed.clone(), gate(&completed))
            .unwrap(),
        result
    );
    controller
        .reconcile_restart_actions_with_runtime(&completed.project_id, 100, None)
        .unwrap();
    let work = controller
        .read_fixture_domains(&completed.project_id, &scope.fixture_selection())
        .unwrap();
    assert_eq!(
        work.actions.execution(&completed.id).unwrap().status,
        ActionStatus::Completed
    );
    assert_eq!(
        work.gates
            .results_for_change(&completed.project_id, &change)
            .len(),
        1
    );
}

#[test]
fn project_files_keep_external_effect_and_original_pending_receipt_on_sql_failure() {
    let (dir, controller, _) = fixture();
    let project = ProjectId::from("p".to_string());
    controller.authority.write_owned(&project, |repo| {
        repo.configure_test_writer("CREATE TEMP TRIGGER reject_action BEFORE UPDATE ON work_actions WHEN json_extract(NEW.record_json,'$.status')='completed' BEGIN SELECT RAISE(ABORT,'action failure'); END;")
    }).unwrap();
    let file = dir.path().join("settings.txt");
    let command = "integration";
    let service = "desktop";
    let id = ChangeController::project_integration_action_id(command).unwrap();
    assert!(
        controller
            .apply_project_files(
                project.clone(),
                command.into(),
                service.into(),
                "reviewed".into(),
                vec![ProjectFileChange {
                    path: file.clone(),
                    before: None,
                    after: "reviewed bytes".into()
                }]
            )
            .is_err()
    );
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "reviewed bytes");
    assert_eq!(
        controller
            .action_snapshot(&project, &ActionReadScope::Execution(id.clone()))
            .unwrap()
            .pending_commits()
            .len(),
        1
    );
    let active = controller
        .action_snapshot(&project, &ActionReadScope::Execution(id.clone()))
        .unwrap();
    assert_eq!(active.execution(&id).unwrap().status, ActionStatus::Active);
    controller
        .reconcile_restart_actions_with_runtime(&project, crate::control_plane::now_ms().unwrap(), None)
        .unwrap();
    let interrupted = controller
        .action_snapshot(&project, &ActionReadScope::Execution(id.clone()))
        .unwrap();
    assert_eq!(
        interrupted.execution(&id).unwrap().status,
        ActionStatus::Failed
    );
    assert_eq!(interrupted.pending_commits().len(), 1);
    controller
        .authority
        .write_owned(&project, |repo| repo.configure_test_writer("DROP TRIGGER reject_action"))
        .unwrap();
    assert!(
        controller
            .resume_project_files_request(&project, command, "other-service", "reviewed")
            .is_err()
    );
    assert!(
        controller
            .resume_project_files_request(&project, command, service, "other-revision")
            .is_err()
    );
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "reviewed bytes");
    std::fs::write(&file, "external edit").unwrap();
    let (read_action, pending, diagnostic) =
        controller.observe_project_files(&project, &id).unwrap();
    assert_eq!(read_action.status, ActionStatus::Failed);
    assert!(pending && diagnostic.is_some());
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "external edit");
    assert!(
        controller
            .resume_project_files_request(&project, command, service, "reviewed")
            .is_err()
    );
    let failed = controller
        .action_snapshot(&project, &ActionReadScope::Execution(id.clone()))
        .unwrap();
    assert_eq!(failed.execution(&id).unwrap().status, ActionStatus::Failed);
    assert!(failed.execution(&id).unwrap().error_code.is_some());
    assert_eq!(failed.pending_commits().len(), 1);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "external edit");
    std::fs::write(&file, "reviewed bytes").unwrap();
    let (_, pending, diagnostic) = controller.observe_project_files(&project, &id).unwrap();
    assert!(pending && diagnostic.is_none());
    let path = database_path(&controller, &project);
    drop(controller);
    let reopened = reopen_controller(path);
    assert!(
        reopened
            .resume_project_files_request(&project, command, service, "reviewed")
            .unwrap()
    );
    let stored = reopened
        .action_snapshot(&project, &ActionReadScope::Execution(id.clone()))
        .unwrap();
    assert!(stored.pending_commits().is_empty());
    assert_eq!(
        stored.execution(&id).unwrap().status,
        ActionStatus::Completed
    );
    let settled = stored.execution(&id).unwrap().clone();
    std::fs::write(&file, "later external edit").unwrap();
    assert!(
        reopened
            .resume_project_files_request(&project, command, service, "reviewed")
            .unwrap()
    );
    assert_eq!(
        std::fs::read_to_string(&file).unwrap(),
        "later external edit"
    );
    assert_eq!(
        reopened
            .action_snapshot(&project, &ActionReadScope::Execution(id.clone()))
            .unwrap()
            .execution(&id),
        Some(&settled)
    );
}

#[cfg(unix)]
#[test]
fn project_file_replacement_keeps_existing_permissions() {
    use std::os::unix::fs::PermissionsExt;
    let (dir, controller, _) = fixture();
    let project = ProjectId::from("p".to_string());
    let file = dir.path().join("executable");
    std::fs::write(&file, "before").unwrap();
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o751)).unwrap();
    controller
        .apply_project_files(
            project,
            "permissions".into(),
            "desktop".into(),
            "reviewed".into(),
            vec![ProjectFileChange {
                path: file.clone(),
                before: Some("before".into()),
                after: "after".into(),
            }],
        )
        .unwrap();
    assert_eq!(
        std::fs::metadata(file).unwrap().permissions().mode() & 0o777,
        0o751
    );
}

#[test]
fn scoped_reads_and_commits_do_not_reenter_router_locks() {
    let (_dir, controller, change) = fixture();
    let controller = std::sync::Arc::new(controller);
    let (sender, receiver) = std::sync::mpsc::channel();
    let worker = controller.clone();
    std::thread::spawn(move || {
        let admitted = action("concurrent", ActionKey::AdmitEvidence, &change);
        submit(&worker, &admitted).unwrap();
        worker
            .read_fixture_domains(
                &admitted.project_id,
                &sdable_core::work_storage::FixtureSelection::Change(change),
            )
            .unwrap();
        sender.send(()).unwrap();
    });
    receiver
        .recv_timeout(std::time::Duration::from_secs(3))
        .unwrap();
}

#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "Test-only fixture constructs historical or faulted receipts to exercise the production owner boundary"
)]
fn restart_rebuilds_committed_capture_before_interrupting_unknown_actions() {
    use crate::control_plane::preview::PreviewController;
    use sdable_core::runtime::RegisteredPreviewCapture;
    let (_dir, controller, change) = fixture();
    let project = ProjectId::from("p".to_string());
    let path = database_path(&controller, &project);
    let runtime = PreviewController::new();
    runtime.register(&project, path.clone()).unwrap();
    let record: RegisteredPreviewCapture = serde_json::from_value(serde_json::json!({
        "projectId":"p","changeId":change,"attemptId":"attempt","sourceServiceId":"web",
        "capture":{"id":"capture:confirmed","route":"/","filePath":"capture.png","createdAtMs":1}
    }))
    .unwrap();
    let mut active = action("capture:action", ActionKey::PreviewCapture, &change);
    active.status = ActionStatus::Active;
    active.steps[0].status = ActionStepStatus::Active;
    active.result_summary = Some(
        serde_json::json!({"captureId":record.capture.id,"serviceId":"web","attemptId":"attempt"}),
    );
    let active = controller.put_action(active).unwrap();
    runtime
        .update_store(&project, |store| {
            store.register_capture(record.clone())?;
            Ok(())
        })
        .unwrap();
    let connection = rusqlite::Connection::open(&path).unwrap();
    connection.execute_batch("CREATE TRIGGER reject_capture_projection BEFORE UPDATE ON work_actions WHEN NEW.id='capture:action' BEGIN SELECT RAISE(ABORT,'injected Capture projection failure'); END;").unwrap();
    let snapshot = runtime.snapshot(&project).unwrap();
    assert!(
        controller
            .update_actions(
                &project,
                &ActionReadScope::Change(change.clone()),
                |store| {
                    store
                        .update(&active.id, active.revision, 2, |action| {
                            action.project_capture(&record)
                        })
                        .map_err(ErrorInput::source)
                }
            )
            .is_err()
    );
    assert!(
        snapshot
            .capture(
                &project,
                active.attempt_id.as_ref().unwrap(),
                &record.capture.id
            )
            .is_some()
    );
    connection
        .execute_batch("DROP TRIGGER reject_capture_projection")
        .unwrap();
    drop(controller);
    let restored = reopen_controller(path);
    let mut historical = active.clone();
    historical.id = "capture:failed-attempt".to_string().into();
    historical.status = ActionStatus::Failed;
    historical.error_code = Some(ErrorCode::new(90_003));
    historical.steps[0].status = ActionStepStatus::Failed;
    let historical = restored.put_action(historical).unwrap();
    restored
        .reconcile_restart_actions_with_runtime(&project, 10, Some(&snapshot))
        .unwrap();
    let actions = restored
        .action_snapshot(&project, &ActionReadScope::Change(change))
        .unwrap();
    assert_eq!(
        actions.execution(&active.id).unwrap().status,
        ActionStatus::Completed
    );
    assert_eq!(
        actions.execution(&historical.id).unwrap().status,
        ActionStatus::Failed
    );
    assert_eq!(
        actions.execution(&historical.id).unwrap().error_code,
        Some(ErrorCode::new(90_003))
    );
}

#[test]
fn restart_rebuilds_exact_done_accept_and_preserves_earlier_failed_execution() {
    use crate::commands::acceptance_preflight::tests::QualificationFixture;
    use sdable_core::acceptance::{AcceptProgress, AcceptStepState};
    let fixture = QualificationFixture::new();
    let ready = fixture.read();
    let project = fixture.project.clone();
    let change = fixture.change.clone();
    let path = database_path(&fixture.controller, &project);
    let mut active = action("accept:projection", ActionKey::AcceptChange, &change);
    active.project_id = project.clone();
    active.status = ActionStatus::Active;
    active.attempt_id = ready.attempt_id.clone();
    active.source_command_id = Some("human:projection".into());
    active.result_reason = Some("accept.checking".into());
    for step in &mut active.steps {
        step.status = ActionStepStatus::Pending;
    }
    let active = fixture.controller.put_action(active).unwrap();
    let mut historical = active.clone();
    historical.id = "accept:earlier-failed".to_string().into();
    historical.status = ActionStatus::Failed;
    historical.error_code = Some(ErrorCode::new(90_003));
    historical.steps[0].status = ActionStepStatus::Failed;
    let historical = fixture.controller.put_action(historical).unwrap();
    fixture
        .controller
        .update_authority(&project, &change, &[], &[], |authority| {
            let lease = authority.acquire_writer_lease(&project, "fixture:exact-done")?;
            let mut progress = AcceptProgress::new(
                project.clone(),
                change.clone(),
                ready.revision,
                "human:projection".into(),
            );
            progress.presented_basis = Some(fixture.presented.clone());
            for step in &mut progress.steps {
                step.state = AcceptStepState::Completed;
            }
            authority.set_accept_progress(progress)?;
            authority.prepare_accept_finalization(&project, &change, &lease)?;
            authority.complete_accept_finalization(&project, &change, &lease)?;
            Ok(())
        })
        .unwrap();
    let connection = rusqlite::Connection::open(&path).unwrap();
    connection.execute_batch("CREATE TRIGGER reject_accept_projection BEFORE UPDATE ON work_actions WHEN NEW.id='accept:projection' BEGIN SELECT RAISE(ABORT,'injected Accept projection failure after Done'); END;").unwrap();
    assert!(
        fixture
            .controller
            .materialize_accept_action(&project, &change, "human:projection")
            .is_err()
    );
    assert!(
        fixture
            .controller
            .authority
            .read_owned(&project, |repository| {
                repository
                    .accept_progress(&change)
                    .map_err(ErrorInput::from)
            })
            .unwrap()
            .unwrap()
            .done
    );
    connection
        .execute_batch("DROP TRIGGER reject_accept_projection")
        .unwrap();
    drop(connection);
    drop(fixture.controller);
    let restored = reopen_controller(path);
    restored
        .reconcile_restart_actions_with_runtime(&project, 10, None)
        .unwrap();
    let actions = restored
        .action_snapshot(&project, &ActionReadScope::Change(change))
        .unwrap();
    assert_eq!(
        actions.execution(&active.id).unwrap().status,
        ActionStatus::Completed
    );
    assert_eq!(
        actions.execution(&historical.id).unwrap().status,
        ActionStatus::Failed
    );
    assert_eq!(
        actions.execution(&historical.id).unwrap().error_code,
        Some(ErrorCode::new(90_003))
    );
}

#[test]
fn startup_command_admission_is_unique_inside_the_authority_write_boundary() {
    let (_directory, controller, change) = fixture();
    let barrier = std::sync::Barrier::new(2);
    let results = std::thread::scope(|scope| {
        let handles = ["first", "second"].map(|id| {
            let controller = &controller;
            let change = &change;
            let barrier = &barrier;
            scope.spawn(move || {
                let mut execution = action(id, ActionKey::ResumeChange, change);
                execution.status = ActionStatus::Active;
                execution.source_command_id = Some("same-request".into());
                execution.result_summary =
                    Some(serde_json::json!({"startupRequest":{"revision":1}}));
                barrier.wait();
                controller.put_action(execution)
            })
        });
        handles.map(|handle| handle.join().unwrap())
    });
    assert_eq!(results.iter().filter(|result| result.is_ok()).count(), 1);
    let stored = controller
        .read_fixture_domains(
            &ProjectId::from("p".to_string()),
            &sdable_core::work_storage::FixtureSelection::Actions,
        )
        .unwrap();
    assert_eq!(
        stored
            .actions
            .executions_for_project(&ProjectId::from("p".to_string()))
            .iter()
            .filter(|action| action.source_command_id.as_deref() == Some("same-request"))
            .count(),
        1
    );
}

#[test]
fn preview_integration_command_identifies_one_exact_request_and_does_not_reapply() {
    let (dir, controller, _) = fixture();
    let project = ProjectId::from("p".to_string());
    let path = dir.path().join("integration-config");
    let request = || {
        vec![ProjectFileChange {
            path: path.clone(),
            before: None,
            after: "approved".into(),
        }]
    };
    controller
        .apply_project_files(
            project.clone(),
            "command:original".into(),
            "desktop".into(),
            "revision:one".into(),
            request(),
        )
        .unwrap();
    let actions = controller
        .authority
        .read_owned(&project, |repository| {
            repository
                .actions_for_command(&project, "command:original")
                .map_err(ErrorInput::from)
        })
        .unwrap();
    assert_eq!(actions.len(), 1);
    assert_eq!(
        actions[0].id,
        ChangeController::project_integration_action_id("command:original").unwrap()
    );
    assert_eq!(
        actions[0].source_command_id.as_deref(),
        Some("command:original")
    );
    assert_eq!(actions[0].configuration_basis.as_deref(), Some("desktop"));
    assert_eq!(actions[0].material_basis.as_deref(), Some("revision:one"));
    let saved = actions[0].clone();
    std::fs::write(&path, "later change").unwrap();
    controller
        .apply_project_files(
            project.clone(),
            "command:original".into(),
            "desktop".into(),
            "revision:one".into(),
            request(),
        )
        .unwrap();
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "later change");
    assert!(
        controller
            .apply_project_files(
                project.clone(),
                "command:original".into(),
                "other-service".into(),
                "revision:one".into(),
                request()
            )
            .is_err()
    );
    assert!(
        controller
            .apply_project_files(
                project.clone(),
                "command:original".into(),
                "desktop".into(),
                "revision:two".into(),
                request()
            )
            .is_err()
    );
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "later change");
    assert_eq!(
        controller
            .authority
            .read_owned(&project, |repository| {
                repository
                    .actions_for_command(&project, "command:original")
                    .map_err(ErrorInput::from)
            })
            .unwrap(),
        vec![saved.clone()]
    );
    assert!(
        controller
            .resume_project_files_request(&project, " ", "desktop", "revision:one")
            .is_err()
    );
    let other_path = dir.path().join("other-integration-config");
    controller
        .apply_project_files(
            project.clone(),
            "command:second".into(),
            "desktop".into(),
            "revision:one".into(),
            vec![ProjectFileChange {
                path: other_path.clone(),
                before: None,
                after: "second".into(),
            }],
        )
        .unwrap();
    let second = controller
        .authority
        .read_owned(&project, |repository| {
            repository
                .actions_for_command(&project, "command:second")
                .map_err(ErrorInput::from)
        })
        .unwrap();
    assert_eq!(second.len(), 1);
    assert_ne!(second[0].id, saved.id);
    assert_eq!(std::fs::read_to_string(other_path).unwrap(), "second");
}

#[test]
fn legacy_project_files_identity_still_resumes_and_deduplicates() {
    let (dir, controller, change) = fixture();
    let project = ProjectId::from("p".to_string());
    let file = dir.path().join("legacy.txt");
    let legacy_id = ActionExecutionId::from("integrate-preview:p:desktop:reviewed".to_string());
    let mut execution = action(legacy_id.as_str(), ActionKey::IntegratePreview, &change);
    execution.change_id = None;
    execution.attempt_id = None;
    execution.source_command_id = None;
    execution.configuration_basis = None;
    execution.material_basis = Some("reviewed".into());
    execution.status = ActionStatus::Completed;
    controller
        .authority
        .write_owned(&project, |repository| {
            repository
                .prepare_action_commit(ActionCommit {
                    execution,
                    postcondition: ActionPostcondition::ProjectFiles {
                        files: vec![ProjectFileChange {
                            path: file.clone(),
                            before: None,
                            after: "legacy bytes".into(),
                        }],
                    },
                })
                .map_err(ErrorInput::from)
        })
        .unwrap();
    assert!(
        controller
            .resume_project_files_request(&project, "new-command", "desktop", "reviewed")
            .unwrap()
    );
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "legacy bytes");
    assert!(
        controller
            .resume_project_files_request(&project, "another-command", "desktop", "reviewed")
            .unwrap()
    );
}
