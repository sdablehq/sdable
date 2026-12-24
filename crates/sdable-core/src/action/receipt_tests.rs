#![cfg(test)]
use super::test_support::sample_execution;
use super::*;
use crate::authority::{
    AuthorityStore, CommandId, DefinitionDocuments, RequirementDefinition, RequirementKind,
    RequirementOperation, definition_documents_fingerprint,
};
use crate::session::{AgentTurnOutcome, AgentTurnStatus, SessionSpace, SessionStore, TurnId};
use std::sync::Mutex;

fn fixture() -> (SessionStore, ActionStore, TurnId, ActionExecutionId) {
    fixture_with_definition(sample_execution())
}

fn fixture_with_definition(
    mut definition: ActionExecution,
) -> (SessionStore, ActionStore, TurnId, ActionExecutionId) {
    let mut sessions = SessionStore::default();
    let session = sessions
        .open_global_session(
            &definition.project_id,
            SessionSpace::Changes,
            "codex".into(),
            "open".into(),
        )
        .unwrap();
    definition.session_id = Some(session.id.clone());
    let turn_id = TurnId::from("turn:one".to_string());
    sessions
        .begin_turn(
            turn_id.clone(),
            &session.id,
            "model".into(),
            None,
            None,
            None,
            "input".into(),
            "assistant:one".into(),
            10,
        )
        .unwrap();
    let mut outer = definition.clone();
    outer.id = ActionExecutionId::from("action:outer".to_string());
    outer.kind = ActionKey::AgentTurn;
    let registered = ActionDefinition::registered(outer.kind);
    outer.domain = registered.domain;
    outer.presentation = registered.presentation;
    outer.steps = registered
        .steps
        .iter()
        .enumerate()
        .map(|(i, key)| ActionStep {
            key: (*key).into(),
            status: if i == 0 {
                ActionStepStatus::Active
            } else {
                ActionStepStatus::Pending
            },
            detail: None,
            ..Default::default()
        })
        .collect();
    sessions
        .bind_turn_receipt(&turn_id, outer.id.as_str().to_string())
        .unwrap();
    let id = outer.id.clone();
    let mut actions = ActionStore::default();
    actions.put(definition).unwrap();
    actions.put(outer).unwrap();
    (sessions, actions, turn_id, id)
}

#[test]
fn rejected_put_and_update_preserve_revision_and_do_not_poison_shared_lock() {
    let lock = Mutex::new(ActionStore::default());
    let original = lock.lock().unwrap().put(sample_execution()).unwrap();
    {
        let mut store = lock.lock().unwrap();
        let mut bad = original.clone();
        bad.status = ActionStatus::Completed;
        assert!(matches!(
            store.put(bad),
            Err(ActionStoreError::InvalidExecution(_))
        ));
        assert!(matches!(
            store.update(&original.id, original.revision, 11, |action| action
                .status =
                ActionStatus::Cancelled),
            Err(ActionStoreError::InvalidExecution(_))
        ));
        assert_eq!(store.execution(&original.id), Some(&original));
    }
    let mut store = lock.lock().expect("validation cannot poison this lock");
    let completed = store
        .update(
            &original.id,
            original.revision,
            12,
            ActionExecution::complete,
        )
        .unwrap();
    assert_eq!(completed.revision, original.revision + 1);
    assert!(completed.validate().is_ok());
}

#[test]
fn finish_and_supersession_close_active_steps_in_one_transition() {
    let mut execution = sample_execution();
    for step in &mut execution.steps {
        step.status = ActionStepStatus::Completed;
    }
    execution.steps.last_mut().unwrap().status = ActionStepStatus::Active;
    execution.complete();
    assert!(execution.validate().is_ok());
    assert!(
        execution
            .steps
            .iter()
            .all(|step| step.status == ActionStepStatus::Completed)
    );
    let mut old = sample_execution();
    old.cancel();
    assert!(old.validate().is_ok());
    assert!(
        !old.steps
            .iter()
            .any(|step| step.status == ActionStepStatus::Active)
    );
}

#[test]
fn action_disk_failure_cannot_erase_terminal_turn_and_receipt_replays_after_restart() {
    let directory = tempfile::tempdir().unwrap();
    let session_path = directory.path().join("sessions.sqlite3");
    let action_path = directory.path().join("actions.json");
    let (mut sessions, actions, turn_id, outer) = fixture();
    actions.persist(&action_path).unwrap();
    sessions
        .persist_delta(&session_path, &SessionStore::default())
        .unwrap();
    let previous = sessions.clone();
    sessions.mark_turn_running(&turn_id).unwrap();
    sessions.mark_turn_cancelling(&turn_id).unwrap();
    let turn = sessions
        .finish_turn(&turn_id, AgentTurnStatus::Completed, None, None, 20)
        .unwrap();
    assert_eq!(turn.outcome, Some(AgentTurnOutcome::Interrupted));
    sessions.persist_delta(&session_path, &previous).unwrap();
    let mut next_actions = actions.clone();
    next_actions
        .reconcile_turn_receipt(&sessions, &turn, outer.as_str())
        .unwrap();
    let blocked = directory.path().join("blocked.json");
    fs::create_dir(&blocked).unwrap();
    assert!(next_actions.persist(&blocked).is_err());
    let mut recovered = SessionStore::load(&session_path).unwrap();
    assert_eq!(
        recovered.turn(&turn_id).unwrap().outcome,
        Some(AgentTurnOutcome::Interrupted)
    );
    assert_eq!(recovered.pending_terminal_receipts().len(), 1);
    assert!(
        recovered
            .active_turn_for_session(&turn.session_id)
            .is_none()
    );
    let mut durable_actions = ActionStore::load(&action_path).unwrap();
    durable_actions
        .reconcile_turn_receipt(&recovered, &turn, outer.as_str())
        .unwrap();
    durable_actions.persist(&action_path).unwrap();
    let committed = durable_actions.execution(&outer).unwrap().clone();
    let mut replay = ActionStore::load(&action_path).unwrap();
    assert!(
        replay
            .reconcile_turn_receipt(&recovered, &turn, outer.as_str())
            .unwrap()
            .is_empty()
    );
    assert_eq!(replay.execution(&outer), Some(&committed));
    let previous = recovered.clone();
    recovered
        .acknowledge_turn_receipt(&turn_id, outer.as_str())
        .unwrap();
    let connection = rusqlite::Connection::open(&session_path).unwrap();
    connection.execute_batch("CREATE TRIGGER fail_ack BEFORE DELETE ON pending_action_receipts BEGIN SELECT RAISE(ABORT, 'injected acknowledgement failure'); END;").unwrap();
    assert!(recovered.persist_delta(&session_path, &previous).is_err());
    assert_eq!(
        SessionStore::load(&session_path)
            .unwrap()
            .pending_terminal_receipts()
            .len(),
        1
    );
    connection.execute_batch("DROP TRIGGER fail_ack").unwrap();
    recovered.persist_delta(&session_path, &previous).unwrap();
    assert!(
        SessionStore::load(&session_path)
            .unwrap()
            .pending_terminal_receipts()
            .is_empty()
    );
    let revision = recovered.turn(&turn_id).unwrap().revision;
    assert_eq!(
        recovered.mark_turn_cancelling(&turn_id).unwrap().revision,
        revision
    );
}

#[test]
fn unknown_outcome_is_preserved_and_turn_cannot_change_independent_definition() {
    let (mut sessions, mut actions, turn_id, outer) = fixture();
    sessions.mark_turn_running(&turn_id).unwrap();
    sessions.mark_turn_dispatched(&turn_id).unwrap();
    let old = sessions
        .finish_turn_unknown(&turn_id, "transport lost".into(), 20)
        .unwrap();
    let newer_id = TurnId::from("turn:next".to_string());
    sessions
        .begin_turn(
            newer_id.clone(),
            &old.session_id,
            "model".into(),
            None,
            None,
            None,
            "next".into(),
            "assistant:next".into(),
            10,
        )
        .unwrap();
    let definition_id = sample_execution().id;
    let definition = actions.execution(&definition_id).unwrap().clone();
    actions
        .reconcile_turn_receipt(&sessions, &old, outer.as_str())
        .unwrap();
    assert_eq!(actions.execution(&definition_id), Some(&definition));
    assert_eq!(
        actions.execution(&outer).unwrap().status,
        ActionStatus::Failed
    );
    assert_eq!(
        sessions.turn(&turn_id).unwrap().outcome,
        Some(AgentTurnOutcome::Unknown)
    );
    assert!(
        actions
            .reconcile_turn_receipt(&sessions, &old, definition_id.as_str())
            .is_err()
    );
}

#[test]
fn committed_definition_receipt_repairs_action_without_recording_definition_again() {
    let directory = tempfile::tempdir().unwrap();
    let authority_path = directory.path().join("authority.json");
    let mut authority = AuthorityStore::default();
    let project = sample_execution().project_id;
    let change = authority
        .create_change(
            &project,
            CommandId::from("create".to_string()),
            "Definition".into(),
        )
        .unwrap();
    let mut definition = sample_execution();
    definition.change_id = Some(change.id.clone());
    let (mut sessions, mut actions, turn_id, outer) = fixture_with_definition(definition);
    let id = sample_execution().id;
    let mut definition = actions.execution(&id).unwrap().clone();
    let mut superseded = definition.clone();
    superseded.id = ActionExecutionId::from("definition:old".to_string());
    actions.put(superseded.clone()).unwrap();
    for step in &mut definition.steps {
        step.status = ActionStepStatus::Completed;
    }
    definition.steps.last_mut().unwrap().status = ActionStepStatus::Active;
    actions.put(definition.clone()).unwrap();
    let documents = DefinitionDocuments {
        references: Vec::new(),
        files: Vec::new(),
        contexts: Vec::new(),
        proposal: "proposal".into(),
        specs: vec![],
        design: "design".into(),
        tasks: "tasks".into(),
    };
    let requirements = vec![RequirementDefinition {
        kind: RequirementKind::OpenSpec,
        spec: "recovered-definition".into(),
        operation: RequirementOperation::Added,
        content: "Recovery reuses the exact persisted Definition.".into(),
        scenarios: vec!["Action receipt recovery".into()],
    }];
    let recorded = authority
        .record_definition(
            &project,
            &change.id,
            CommandId::from(format!("materialize-definition:{}", id.as_str())),
            change.revision,
            "main".into(),
            "head".into(),
            definition_documents_fingerprint(&documents),
            documents,
            vec![],
            requirements,
        )
        .unwrap();
    authority.persist(&authority_path).unwrap();
    let recovered = AuthorityStore::load(&authority_path).unwrap();
    let mut interrupted = actions.execution(&id).unwrap().clone();
    interrupted.status = ActionStatus::Failed;
    interrupted.error_code = Some(ErrorCode::new(90_003));
    interrupted.steps.last_mut().unwrap().status = ActionStepStatus::Failed;
    actions.put(interrupted).unwrap();
    assert_eq!(
        actions
            .reconcile_definition_receipt_using(
                &id,
                |action| Ok(recovered
                    .definition_execution_receipt(action.id.as_str(), &project, &change.id)
                    .map(|(_, actionable)| actionable)),
                30
            )
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        actions.execution(&id).unwrap().status,
        ActionStatus::Completed
    );
    assert!(
        actions
            .execution(&id)
            .unwrap()
            .steps
            .iter()
            .all(|step| step.status == ActionStepStatus::Completed)
    );
    assert_eq!(actions.execution(&superseded.id), Some(&superseded));
    assert!(
        actions
            .reconcile_definition_receipt_using(
                &id,
                |action| Ok(recovered
                    .definition_execution_receipt(action.id.as_str(), &project, &change.id)
                    .map(|(_, actionable)| actionable)),
                40
            )
            .unwrap()
            .is_empty()
    );
    let turn = sessions
        .finish_turn(
            &turn_id,
            AgentTurnStatus::Failed,
            None,
            Some("late provider failure".into()),
            40,
        )
        .unwrap();
    actions
        .reconcile_turn_receipt(&sessions, &turn, outer.as_str())
        .unwrap();
    assert_eq!(
        actions.execution(&id).unwrap().status,
        ActionStatus::Completed
    );
    assert_eq!(
        recovered
            .definition_execution_receipt(id.as_str(), &project, &change.id)
            .unwrap()
            .0,
        recorded
    );
    assert_eq!(
        recovered
            .definition_execution_receipt(id.as_str(), &project, &change.id)
            .unwrap()
            .0
            .requirements
            .len(),
        1
    );
    assert!(
        recovered
            .definition_execution_receipt("another-action", &project, &change.id)
            .is_none()
    );
}

#[test]
fn successful_carrier_preserves_explicit_definition_validation_failure() {
    let (mut sessions, mut actions, turn_id, outer) = fixture();
    let id = sample_execution().id;
    let mut definition = actions.execution(&id).unwrap().clone();
    definition.status = ActionStatus::NeedsInput;
    definition.blocker = Some("openspec.validationFailed".into());
    definition.result_reason = Some("OpenSpec validation failed: invalid scenario".into());
    definition.recoverable = true;
    definition.steps[0].status = ActionStepStatus::Failed;
    let expected = actions.put(definition).unwrap();
    let turn = sessions
        .finish_turn(&turn_id, AgentTurnStatus::Completed, None, None, 20)
        .unwrap();
    actions
        .reconcile_turn_receipt(&sessions, &turn, outer.as_str())
        .unwrap();
    assert_eq!(actions.execution(&id), Some(&expected));
    assert_eq!(
        actions.execution(&outer).unwrap().status,
        ActionStatus::Completed
    );
}

#[test]
fn ordinary_actions_cannot_create_or_overwrite_human_decisions() {
    let mut store = ActionStore::default();
    let mut original = sample_execution();
    original.result_summary = Some(
        serde_json::json!({"humanDecision":{"resolution":"retain failure proof","definitionRevision":1}}),
    );
    assert!(store.put(original.clone()).is_err());
    store
        .executions
        .insert(original.id.clone(), original.clone());
    let mut overwritten = original.clone();
    overwritten.result_summary = None;
    assert!(store.put(overwritten).is_err());
    assert!(
        store
            .update(&original.id, original.revision, 20, |a| a.result_summary =
                None)
            .is_err()
    );
    let mut next = original.clone();
    next.id = ActionExecutionId::from("action:corrected".to_string());
    next.supersedes_execution_id = Some(original.id.clone());
    next.result_summary = Some(
        serde_json::json!({"humanDecision":{"resolution":"revised resolution","definitionRevision":1}}),
    );
    assert!(store.put(next).is_err());
    assert_eq!(store.executions_for_project(&original.project_id).len(), 1);
    assert_eq!(
        store.execution(&original.id).unwrap().result_summary,
        original.result_summary
    );
}

#[test]
fn terminal_turn_keeps_action_active_until_receipt_reconciliation() {
    let (mut sessions, mut actions, turn_id, action_id) = fixture();
    sessions.mark_turn_running(&turn_id).unwrap();
    sessions.mark_turn_cancelling(&turn_id).unwrap();
    let turn = sessions
        .finish_turn(&turn_id, AgentTurnStatus::Completed, None, None, 20)
        .unwrap();
    assert_eq!(turn.outcome, Some(AgentTurnOutcome::Interrupted));
    assert!(sessions.active_turn_for_session(&turn.session_id).is_none());
    assert_eq!(sessions.pending_terminal_receipts().len(), 1);
    assert_eq!(
        actions.execution(&action_id).unwrap().status,
        ActionStatus::Active
    );
    eprintln!(
        "terminal Turn {} leaves active Action {} before receipt reconciliation",
        turn_id.as_str(),
        action_id.as_str()
    );
    actions
        .reconcile_turn_receipt(&sessions, &turn, action_id.as_str())
        .unwrap();
    assert_eq!(
        actions.execution(&action_id).unwrap().status,
        ActionStatus::Cancelled
    );
    sessions
        .acknowledge_turn_receipt(&turn_id, action_id.as_str())
        .unwrap();
    assert!(sessions.pending_terminal_receipts().is_empty());
}

#[test]
fn turn_receipts_never_infer_or_replace_definition_confirmation() {
    for basis in [None, Some("proposal:approved".to_string())] {
        let (mut sessions, mut actions, turn, outer) = fixture();
        let id = sample_execution().id;
        let mut definition = actions.execution(&id).unwrap().clone();
        definition.confirmation_basis = basis.clone();
        actions.put(definition).unwrap();
        let terminal = sessions
            .finish_turn(&turn, AgentTurnStatus::Completed, None, None, 20)
            .unwrap();
        actions
            .reconcile_turn_receipt(&sessions, &terminal, outer.as_str())
            .unwrap();
        assert_eq!(actions.execution(&id).unwrap().confirmation_basis, basis);
    }
}

#[test]
fn source_diagnostic_survives_restart_terminal_receipt_and_replay() {
    let (mut sessions, mut actions, turn_id, outer) = fixture();
    let mut source =
        crate::error::ErrorScope::named("previewIntegrationWorkspace").source(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "provider workspace denied",
        ));
    source.context = serde_json::json!({"path":"workspace"});
    let envelope = serde_json::json!({"code":source.code,"message":source.to_string(),"data":source.diagnostic_data()});
    let revision = actions.execution(&outer).unwrap().revision;
    actions
        .update(&outer, revision, 11, |action| {
            action.error_code = Some(source.code);
            action.result_summary = Some(envelope.clone());
        })
        .unwrap();
    assert_eq!(
        actions.execution(&outer).unwrap().status,
        ActionStatus::Active
    );
    sessions.mark_turn_running(&turn_id).unwrap();
    let turn = sessions
        .finish_turn(
            &turn_id,
            AgentTurnStatus::Failed,
            None,
            Some(source.to_string()),
            20,
        )
        .unwrap();
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("actions.json");
    actions.persist(&path).unwrap();
    let mut recovered = ActionStore::load(&path).unwrap();
    recovered.interrupt_active(30, ErrorCode::new(90003));
    assert_eq!(
        recovered.execution(&outer).unwrap().error_code,
        Some(source.code)
    );
    recovered
        .reconcile_turn_receipt(&sessions, &turn, outer.as_str())
        .unwrap();
    let receipt = recovered.execution(&outer).unwrap().clone();
    assert_eq!(receipt.status, ActionStatus::Failed);
    assert_eq!(receipt.result_summary, Some(envelope.clone()));
    assert_eq!(receipt.error_code, Some(source.code));
    receipt.validate().unwrap();
    recovered.persist(&path).unwrap();
    let mut replay = ActionStore::load(&path).unwrap();
    assert!(
        replay
            .reconcile_turn_receipt(&sessions, &turn, outer.as_str())
            .unwrap()
            .is_empty()
    );
    assert_eq!(replay.execution(&outer), Some(&receipt));
    let definition = replay.execution(&sample_execution().id).unwrap();
    assert_ne!(definition.error_code, Some(source.code));
    assert_ne!(definition.result_summary, Some(envelope));
}

#[test]
fn completed_turn_clears_transient_failure_diagnostic_without_reclassifying_success() {
    let (mut sessions, mut actions, turn_id, outer) = fixture();
    let error = crate::error::ErrorScope::named("agentTurnFailed").message("transient observation");
    let revision = actions.execution(&outer).unwrap().revision;
    actions.update(&outer, revision, 11, |action| {
        action.error_code = Some(error.code);
        action.result_summary = Some(serde_json::json!({"code":error.code,"message":error.to_string(),"data":error.diagnostic_data()}));
    }).unwrap();
    let turn = sessions
        .finish_turn(&turn_id, AgentTurnStatus::Completed, None, None, 20)
        .unwrap();
    actions
        .reconcile_turn_receipt(&sessions, &turn, outer.as_str())
        .unwrap();
    let receipt = actions.execution(&outer).unwrap();
    assert_eq!(receipt.status, ActionStatus::Completed);
    assert!(receipt.error_code.is_none());
    assert!(
        receipt
            .result_summary
            .as_ref()
            .unwrap()
            .get("code")
            .is_none()
    );
}

#[test]
fn action_diagnostic_error_id_and_historical_absence_survive_store_reopen() {
    use std::collections::BTreeSet;

    let error = crate::error::ErrorScope::named("agentTurnFailed").message("provider turn failed");
    let error_id = error
        .error_id()
        .expect("source errors have identity")
        .to_owned();
    let expected_current = serde_json::json!({
        "code": error.code,
        "data": error.diagnostic_data(),
        "message": error.technical_detail,
    });
    let expected_historical = serde_json::json!({
        "code": error.code,
        "data": {"sources": [], "technicalDetail": "old provider failure"},
        "message": "old provider failure",
    });
    let mut store = ActionStore::default();
    let mut current_action = sample_execution();
    current_action.result_summary = Some(expected_current.clone());
    let current_action = store.put(current_action).unwrap();
    let mut old_action = sample_execution();
    old_action.id = ActionExecutionId::from("action:historical".to_string());
    old_action.result_summary = Some(expected_historical.clone());
    let old_action = store.put(old_action).unwrap();

    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("actions.json");
    store.persist(&path).unwrap();
    drop(store);
    let reopened = ActionStore::load(&path).unwrap();
    let current = reopened
        .execution(&current_action.id)
        .unwrap()
        .result_summary
        .clone()
        .unwrap();
    assert_eq!(current, expected_current);
    let current_root = current.as_object().unwrap();
    assert_eq!(
        current_root
            .keys()
            .map(String::as_str)
            .collect::<BTreeSet<_>>(),
        ["code", "data", "message"].into_iter().collect()
    );
    assert_eq!(current["data"]["errorId"], error_id);

    let historical = reopened
        .execution(&old_action.id)
        .unwrap()
        .result_summary
        .as_ref()
        .unwrap();
    assert_eq!(historical, &expected_historical);
    assert!(historical["data"].get("errorId").is_none());
    assert_eq!(
        historical["data"]["technicalDetail"],
        "old provider failure"
    );
}

#[test]
fn every_turn_outcome_leaves_independent_definition_unchanged() {
    for status in [
        AgentTurnStatus::Completed,
        AgentTurnStatus::Failed,
        AgentTurnStatus::Interrupted,
    ] {
        let (mut sessions, mut actions, turn_id, outer) = fixture();
        let id = sample_execution().id;
        let definition = actions.execution(&id).unwrap().clone();
        let turn = sessions
            .finish_turn(&turn_id, status, None, None, 30)
            .unwrap();
        actions
            .reconcile_turn_receipt(&sessions, &turn, outer.as_str())
            .unwrap();
        assert_eq!(actions.execution(&id), Some(&definition));
    }
}

#[test]
fn retired_definition_binding_is_auditable_but_only_project_files_gate_work() {
    use super::commit::{ActionCommit, ActionPostcondition};
    let action = sample_execution();
    let project = action.project_id.clone();
    let change = action.change_id.clone().unwrap();
    let mut store = ActionStore::default();
    store
        .prepare_commit(ActionCommit {
            execution: action.clone(),
            postcondition: ActionPostcondition::DefinitionTurn {
                turn_id: "historical-turn".to_owned().into(),
            },
        })
        .unwrap();
    assert_eq!(store.pending_commits().len(), 1);
    assert!(!store.has_pending_commit(&project, &change));
    let mut files = action;
    files.id = "project-files".to_owned().into();
    files.kind = ActionKey::IntegratePreview;
    let definition = ActionDefinition::registered(files.kind);
    files.domain = definition.domain;
    files.presentation = definition.presentation;
    files.steps = definition.initial_steps();
    files.material_basis = Some("commit".into());
    files.complete();
    store
        .prepare_commit(ActionCommit {
            execution: files,
            postcondition: ActionPostcondition::ProjectFiles { files: vec![] },
        })
        .unwrap();
    assert!(store.has_pending_commit(&project, &change));
}
