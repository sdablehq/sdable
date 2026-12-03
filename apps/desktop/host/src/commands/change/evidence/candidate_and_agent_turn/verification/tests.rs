#![cfg(test)]
use super::*;
use crate::control_plane::{behavior::BehaviorController, change::ChangeController};
use sdable_core::{
    action::{ActionActor, ActionDefinition, ActionKey, ActionStep, ActionStepStatus},
    authority::{AttemptId, ChangeId, CommandId, CreateChangeInput},
    authority_storage::AuthorityRepository,
    candidate_gate::CandidateGateOutcome,
};
#[cfg(unix)]
use std::os::unix::process::ExitStatusExt;
#[cfg(windows)]
use std::os::windows::process::ExitStatusExt;

struct Fixture {
    _directory: tempfile::TempDir,
    path: std::path::PathBuf,
    project: ProjectId,
    change: ChangeId,
    controller: ChangeController,
}

impl Fixture {
    fn new() -> Self {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("project.sqlite3");
        let project = ProjectId::from("verification-owner".to_string());
        let mut repository = AuthorityRepository::create_project(&path, &project).unwrap();
        let change = repository
            .create_change(
                &project,
                CommandId::from("create".to_string()),
                CreateChangeInput {
                    title: "Verification owner".into(),
                    description: "Gate receipt settlement".into(),
                    destination_ref: Some("main".into()),
                    ..Default::default()
                },
            )
            .unwrap();
        let change = repository
            .begin_running_with_basis(
                &project,
                &change.id,
                "run".to_owned().into(),
                change.revision,
                "original-attempt".to_owned().into(),
                change.workspace.id.unwrap(),
                "main".into(),
                "head".into(),
                "catalog".into(),
                vec![],
            )
            .unwrap()
            .id;
        let principles = directory.path().join("principles.json");
        let controller = ChangeController::new(BehaviorController::new(
            crate::config_store::principle_fixture(&principles),
            principles,
            None,
        ));
        let resources = directory.path().join("resources");
        std::fs::create_dir(&resources).unwrap();
        controller
            .register(project.clone(), repository, resources)
            .unwrap();
        Self {
            _directory: directory,
            path,
            project,
            change,
            controller,
        }
    }

    fn admit(&self) -> ActionExecution {
        let definition = ActionDefinition::registered(ActionKey::VerifyCandidate);
        self.controller
            .fixture_put_action(ActionExecution {
                id: ActionExecutionId::from("verify-candidate:original-command".to_string()),
                project_id: self.project.clone(),
                change_id: Some(self.change.clone()),
                attempt_id: Some(AttemptId::from("original-attempt".to_string())),
                session_id: None,
                domain: definition.domain,
                actor: ActionActor::Human,
                kind: definition.key,
                title: definition.title.into(),
                presentation: definition.presentation,
                status: ActionStatus::Active,
                started_at_ms: 1,
                updated_at_ms: 1,
                deadline_at_ms: 100,
                objective: None,
                trigger: None,
                supersedes_execution_id: None,
                material_basis: Some("original-material".into()),
                configuration_basis: Some("original-configuration".into()),
                result_reason: None,
                result_source_turn_id: None,
                source_command_id: None,
                confirmation_basis: None,
                steps: definition
                    .steps
                    .iter()
                    .map(|key| ActionStep {
                        key: (*key).into(),
                        status: ActionStepStatus::Active,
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
            })
            .unwrap()
    }

    fn reopened(&self) -> sdable_core::work_storage::FixtureDomains {
        AuthorityRepository::open_project(&self.path, &self.project)
            .unwrap()
            .read_fixture_domains(
                &self.project,
                &sdable_core::work_storage::FixtureSelection::Change(self.change.clone()),
            )
            .unwrap()
    }

    fn observe(
        &self,
        action: &ActionExecution,
        admitted: bool,
        primary: &ScopedError,
    ) -> Result<Option<ActionExecution>, ErrorInput> {
        observe_failure(
            &self.controller,
            &self.project,
            &self.change,
            &action.id,
            admitted,
            primary,
        )
    }
}

#[test]
fn committed_admission_then_projection_unwind_settles_the_same_receipt_and_gate() {
    let fixture = Fixture::new();
    let original = fixture.admit();
    let primary = crate::response::unwind::sync("candidateAdmissionProjection", || {
        panic!("event failed after admission commit");
    })
    .unwrap_err();
    let settled = fixture.observe(&original, true, &primary).unwrap().unwrap();
    let reopened = fixture.reopened();
    assert_eq!(reopened.actions.execution(&original.id), Some(&settled));
    assert_eq!(settled.id, original.id);
    assert_eq!(settled.status, ActionStatus::Failed);
    assert_eq!(settled.error_code, Some(primary.code));
    let stored_error =
        crate::response::error_from_response(settled.result_summary.as_ref().unwrap()).unwrap();
    assert_eq!(stored_error.error_id(), primary.error_id());
    assert_eq!(stored_error.code, primary.code);
    let gates = reopened
        .gates
        .results_for_change(&fixture.project, &fixture.change);
    assert_eq!(gates.len(), 1);
    assert_eq!(gates[0].action_execution_id, original.id);
    assert_eq!(gates[0].attempt_id, original.attempt_id.unwrap());
    assert_eq!(gates[0].material_basis, original.material_basis.unwrap());
    assert_eq!(
        gates[0].configuration_basis,
        original.configuration_basis.unwrap()
    );
    assert_eq!(gates[0].outcome, CandidateGateOutcome::Failed);
    assert!(fixture.observe(&settled, true, &primary).unwrap().is_none());
    assert_eq!(
        fixture.reopened().actions.execution(&settled.id),
        Some(&settled)
    );
}

#[test]
fn terminal_commit_then_projection_unwind_keeps_success_and_never_rewrites_gate() {
    let fixture = Fixture::new();
    let original = fixture.admit();
    let completed = settle(
        &fixture.controller,
        original,
        Ok(std::process::Output {
            status: std::process::ExitStatus::from_raw(0),
            stdout: vec![],
            stderr: vec![],
        }),
    )
    .unwrap();
    let primary = crate::response::unwind::sync("candidateCompletionProjection", || {
        panic!("event failed after Gate and Action commit");
    })
    .unwrap_err();
    assert!(
        fixture
            .observe(&completed, true, &primary)
            .unwrap()
            .is_none()
    );
    let reopened = fixture.reopened();
    assert_eq!(reopened.actions.execution(&completed.id), Some(&completed));
    assert_eq!(completed.status, ActionStatus::Completed);
    let gates = reopened
        .gates
        .results_for_change(&fixture.project, &fixture.change);
    assert_eq!(gates.len(), 1);
    assert_eq!(gates[0].outcome, CandidateGateOutcome::Succeeded);
    assert_eq!(gates[0].action_execution_id, completed.id);
}

#[test]
fn refused_duplicate_and_missing_admission_cannot_settle_or_fabricate_a_receipt() {
    let fixture = Fixture::new();
    let original = fixture.admit();
    let primary = ErrorScope::named("candidateGateExecutionFailed").message("duplicate refused");
    assert!(
        fixture
            .observe(&original, false, &primary)
            .unwrap()
            .is_none()
    );
    let mut missing = original.clone();
    missing.id = ActionExecutionId::from("verify-candidate:never-admitted".to_string());
    assert!(fixture.observe(&missing, true, &primary).unwrap().is_none());
    let reopened = fixture.reopened();
    assert_eq!(reopened.actions.execution(&original.id), Some(&original));
    assert!(reopened.actions.execution(&missing.id).is_none());
    assert!(
        reopened
            .gates
            .results_for_change(&fixture.project, &fixture.change)
            .is_empty()
    );
}

#[test]
fn git_change_interrupts_candidate_gate_without_recording_a_pass_or_fault() {
    let fixture = Fixture::new();
    let original = fixture.admit();
    let changed = crate::git::GitMaterialError::check_material_basis(
        "old", "new", "Verification material moved",
    ).unwrap_err();
    let settled = settle(&fixture.controller, original, Err(ErrorInput::source(changed))).unwrap();
    assert_eq!(settled.status, ActionStatus::Cancelled);
    assert!(settled.error_code.is_none());
    let reopened = fixture.reopened();
    let receipt = reopened.actions.execution(&settled.id).unwrap();
    assert_eq!(receipt.result_summary.as_ref().unwrap()["reason"], "basisChanged");
    let response = mcp_outcome(receipt.clone()).unwrap();
    assert!(!response.is_error);
    assert!(response.message.contains("Verification material moved"));
    assert!(response.message.contains("run Candidate verification again"));
    assert_eq!(response.data.unwrap()["resultSummary"].as_object(),
        receipt.result_summary.as_ref().and_then(serde_json::Value::as_object));

    assert!(!reopened.gates.has_success(
        &settled.project_id,
        settled.change_id.as_ref().unwrap(),
        settled.attempt_id.as_ref().unwrap(),
        settled.material_basis.as_deref().unwrap(),
        settled.configuration_basis.as_deref().unwrap(),
    ));
}

#[test]
fn process_failure_receipt_retains_producer_code_and_identity() {
    let fixture = Fixture::new();
    let original = fixture.admit();
    let primary = ErrorScope::named("processTaskFailed").message("original process owner failed");
    let settled = settle(&fixture.controller, original, Err(primary.clone().into())).unwrap();
    let reopened = fixture.reopened();
    let receipt = reopened.actions.execution(&settled.id).unwrap();
    assert_eq!(receipt.error_code, Some(primary.code));
    let projected =
        crate::response::error_from_response(receipt.result_summary.as_ref().unwrap()).unwrap();
    assert_eq!(projected.code, primary.code);
    assert_eq!(projected.error_id(), primary.error_id());
    assert_eq!(receipt.status, ActionStatus::Failed);
}

#[test]
fn process_failure_survives_sql_failure_and_handling_unwind_without_false_terminal_fact() {
    let fixture = Fixture::new();
    let original = fixture.admit();
    let producer = ErrorScope::named("processTaskFailed").message("original process owner failed");
    let connection = rusqlite::Connection::open(&fixture.path).unwrap();
    connection.execute_batch("BEGIN IMMEDIATE").unwrap();
    let failure = settle(&fixture.controller, original.clone(), Err(producer.clone().into())).unwrap_err();
    assert!(
        failure
            .as_error()
            .to_string()
            .contains("database is locked")
    );
    let primary = retain_failure(producer.clone(), Err(failure));
    assert_eq!(primary.error_id(), producer.error_id());
    assert_eq!(primary.code, producer.code);
    assert_eq!(
        primary.diagnostic_data()["handlingErrors"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    let handling =
        crate::response::unwind::sync("candidateFailureHandling", || -> Result<(), ErrorInput> {
            panic!("failure handler also unwound");
        })
        .map_err(ErrorInput::from)
        .and_then(std::convert::identity);
    let primary = retain_failure(primary, handling);
    assert_eq!(primary.error_id(), producer.error_id());
    assert_eq!(primary.code, producer.code);
    assert_eq!(
        primary.diagnostic_data()["handlingErrors"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    connection.execute_batch("ROLLBACK").unwrap();
    let reopened = fixture.reopened();
    assert_eq!(reopened.actions.execution(&original.id), Some(&original));
    assert!(
        reopened
            .gates
            .results_for_change(&fixture.project, &fixture.change)
            .is_empty()
    );
}
