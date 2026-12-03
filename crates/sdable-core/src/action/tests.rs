#![cfg(test)]
use super::*;

use super::test_support::sample_execution;

#[test]
fn numeric_error_codes_encode_only_the_owning_domain() {
    let code = ErrorCode::new(30_001);
    assert!(code.is_valid());
    assert_eq!(code.domain(), 3);
    assert!(code.belongs_to(ActionDomain::Session));
    assert!(!code.belongs_to(ActionDomain::Preview));
    assert!(ErrorCode::new(90_001).belongs_to(ActionDomain::Preview));
    assert!(serde_json::from_str::<ErrorCode>("999").is_err());
}

#[test]
fn action_execution_retains_cross_domain_source_codes_and_rejects_invalid_terminal_state() {
    let mut execution = sample_execution();
    execution.status = ActionStatus::Failed;
    execution.steps[0].status = ActionStepStatus::Failed;
    execution.error_code = Some(ErrorCode::new(50_002));
    assert!(execution.validate().is_ok());

    execution.error_code = Some(ErrorCode::new(40_006));
    assert!(execution.validate().is_ok());
    execution.steps[0].status = ActionStepStatus::Active;
    assert!(execution.validate().unwrap_err().contains("terminal"));
}

#[test]
fn action_store_persists_the_only_execution_read_model() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("action-executions.json");
    let mut store = ActionStore::default();
    let created = store.put(sample_execution()).unwrap();
    store.persist(&path).unwrap();
    let loaded = ActionStore::load(&path).unwrap();
    assert_eq!(loaded.execution(&created.id), Some(&created));
}

#[test]
fn governance_binding_has_one_dedicated_immutable_lifecycle() {
    let digest = format!("sha256:{}", "a".repeat(64));
    let mut store = ActionStore::default();
    let created = store.put(sample_execution()).unwrap();

    let mut generic = created.clone();
    generic.result_summary = Some(serde_json::json!({
        "governanceBinding": {
            "version": 1,
            "digest": digest,
            "actionExecutionId": created.id,
        }
    }));
    assert!(matches!(
        store.put(generic),
        Err(ActionStoreError::GovernanceBindingConflict(_))
    ));

    let bound = store
        .bind_definition_governance(&created.id, created.revision, &digest, 20)
        .unwrap();
    assert_eq!(
        bound.governance_binding().unwrap().unwrap().digest,
        digest
    );
    assert_eq!(
        store
            .bind_definition_governance(&created.id, bound.revision, &digest, 21)
            .unwrap(),
        bound
    );

    let failure = store
        .update(&bound.id, bound.revision, 22, |action| {
            action.result_summary = None;
        })
        .unwrap_err();
    assert!(matches!(
        failure,
        ActionStoreError::GovernanceBindingConflict(_)
    ));
    assert_eq!(store.execution(&bound.id), Some(&bound));

    let mut completed = bound.clone();
    completed.error_code = Some(ErrorCode::new(40_007));
    completed.complete();
    assert!(completed.governance_binding().unwrap().is_some());
    definition_plan::restart_materialization(&mut completed);
    assert!(completed.governance_binding().unwrap().is_some());
}

#[test]
fn action_identity_rejections_keep_owner_diagnostics_and_committed_record() {
    let mut store = ActionStore::default();
    let original = store.put(sample_execution()).unwrap();
    for field in ["project", "change", "kind"] {
        let mut changed = original.clone();
        match field {
            "project" => changed.project_id = "other-project".to_string().into(),
            "change" => changed.change_id = Some("other-change".to_string().into()),
            _ => changed.kind = ActionKey::ImplementChange,
        }
        let failure = store.put(changed.clone()).unwrap_err();
        let ActionStoreError::IdentityConflict(owner) = &failure else {
            panic!("expected identity conflict, got {failure:?}");
        };
        let identity = owner.error_id().unwrap().to_owned();
        let projected =
            crate::error::ErrorScope::named("get_change_history_nodes").capture(failure);
        assert_eq!(projected.error_id(), Some(identity.as_str()));
        assert_eq!(
            projected.code,
            crate::error::ErrorScope::named("actionIdentityConflict")
                .descriptor()
                .code
        );
        assert_eq!(
            projected.context,
            serde_json::json!({
                "executionId": original.id,
                "expected": {"projectId": original.project_id, "changeId": original.change_id, "kind": original.kind},
                "actual": {"projectId": changed.project_id, "changeId": changed.change_id, "kind": changed.kind},
            })
        );
        assert_eq!(store.execution(&original.id), Some(&original));
    }
    let mut completed = original.clone();
    completed.complete();
    assert_eq!(
        store.put(completed).unwrap().status,
        ActionStatus::Completed
    );
}

#[test]
fn active_objective_rejection_keeps_owner_identity_and_allows_retry_after_completion() {
    let definition = ActionDefinition::registered(ActionKey::ImplementChange);
    let mut first = sample_execution();
    first.kind = ActionKey::ImplementChange;
    first.domain = definition.domain;
    first.presentation = definition.presentation;
    first.steps = definition
        .steps
        .iter()
        .map(|key| ActionStep {
            key: (*key).into(),
            status: ActionStepStatus::Pending,
            ..Default::default()
        })
        .collect();
    let mut store = ActionStore::default();
    let first = store.put(first).unwrap();
    let mut next = first.clone();
    next.id = "second-implementation".to_string().into();
    let failure = store.put(next.clone()).unwrap_err();
    let ActionStoreError::ActiveObjectiveConflict(owner) = &failure else {
        panic!("expected active objective conflict, got {failure:?}");
    };
    let identity = owner.error_id().unwrap().to_owned();
    let projected = crate::error::ErrorScope::named("agentToolFailed").capture(failure);
    assert_eq!(projected.error_id(), Some(identity.as_str()));
    assert_eq!(
        projected.code,
        crate::error::ErrorScope::named("actionActiveObjectiveConflict")
            .descriptor()
            .code
    );
    assert_eq!(projected.context["activeExecutionId"], first.id.as_str());
    assert_eq!(projected.context["executionId"], next.id.as_str());
    assert!(store.execution(&next.id).is_none());
    let mut completed = first;
    completed.complete();
    store.put(completed).unwrap();
    assert_eq!(store.put(next).unwrap().status, ActionStatus::Active);
}

#[test]
fn journal_cleanup_removes_change_and_session_records_without_touching_other_change() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("actions.jsonl");
    let journal = ActionJournal::new(path.clone());
    let first = sample_execution();
    let mut session_only = first.clone();
    session_only.id = ActionExecutionId::from("session-only".to_string());
    session_only.change_id = None;
    let mut other = first.clone();
    other.id = ActionExecutionId::from("other".to_string());
    other.change_id = Some(ChangeId::from("change-2".to_string()));
    other.session_id = Some(SessionId::from("session-2".to_string()));
    for action in [&first, &session_only, &other] {
        journal.append(action).unwrap();
    }
    journal
        .prune_change(
            first.change_id.as_ref().unwrap(),
            &BTreeSet::from([first.session_id.clone().unwrap()]),
        )
        .unwrap();
    journal
        .prune_change(first.change_id.as_ref().unwrap(), &BTreeSet::new())
        .unwrap();
    let remaining = ActionJournal::read(&path).unwrap();
    assert_eq!(remaining, vec![ActionJournalRecord::from(&other)]);
}

#[test]
fn journal_is_a_secret_free_diagnostic_projection() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("action-journal.jsonl");
    let journal = ActionJournal::new(path.clone());
    let mut execution = sample_execution();
    execution.steps[0].detail = Some("authorization=secret-value".into());
    journal.append(&execution).unwrap();
    let records = ActionJournal::read(&path).unwrap();
    assert_eq!(records, vec![ActionJournalRecord::from(&execution)]);
    assert!(records[0].technical_detail_digest.is_some());
    assert!(!fs::read_to_string(path).unwrap().contains("secret-value"));
}

#[test]
fn failed_workspace_recovery_plan_does_not_block_its_owner_continuation() {
    let definition = ActionDefinition::registered(ActionKey::ResumeChange);
    let mut previous = sample_execution();
    previous.kind = ActionKey::ResumeChange;
    previous.domain = definition.domain;
    previous.presentation = definition.presentation;
    previous.attempt_id = Some(crate::authority::AttemptId::from("attempt-1".to_string()));
    previous.source_command_id = Some("workspace-recovery".into());
    previous.status = ActionStatus::Failed;
    previous.steps = crate::action::startup::recovery_plan(&[]).unwrap();
    previous.steps[0].status = ActionStepStatus::Failed;
    previous.steps[0].started_at_ms = Some(20);
    previous.steps[0].finished_at_ms = Some(21);
    previous.error_code = Some(ErrorCode::new(50_002));
    let mut store = ActionStore::default();
    let previous = store.put(previous).unwrap();
    assert!(
        crate::action::startup::unfinished_plan(
            &store.executions_for_project(&previous.project_id),
            &previous.project_id,
            previous.change_id.as_ref().unwrap(),
        )
        .unwrap()
        .is_none(),
        "Workspace reconstruction must keep its own continuation"
    );

    let mut continuation = previous.clone();
    continuation.id = ActionExecutionId::from("workspace-recovery-continuation".to_string());
    continuation.status = ActionStatus::Active;
    continuation.error_code = None;
    continuation.steps = crate::action::startup::recovery_plan(&[]).unwrap();
    continuation.steps[0].status = ActionStepStatus::Completed;
    continuation.steps[1].status = ActionStepStatus::Active;
    assert_eq!(
        store.put(continuation).unwrap().status,
        ActionStatus::Active
    );
}
