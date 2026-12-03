#![cfg(test)]
use super::*;
use sdable_core::evidence::{
    EvidenceError, EvidenceInput, EvidenceKind, EvidenceProvenance, EvidenceSource,
};

#[test]
fn target_observations_keep_current_work_and_the_exact_accept_receipt_only() {
    use sdable_core::{
        action::ActionExecution, change_runtime::ChangeRuntime, session::SessionStore,
    };
    let project = ProjectId::from("p".to_owned());
    let directory = tempfile::tempdir().unwrap();
    let mut repository = sdable_core::authority_storage::AuthorityRepository::create_project(
        &directory.path().join("project.sqlite3"),
        &project,
    )
    .unwrap();
    let change = repository
        .create_change(
            &project,
            "create".to_owned().into(),
            sdable_core::authority::CreateChangeInput {
                title: "scope".into(),
                description: "scope".into(),
                ..Default::default()
            },
        )
        .unwrap();
    let (authority, work) = repository
        .read_change_fixture(&project, &change.id)
        .unwrap();
    let mut runtime = ChangeRuntime::build(
        change.clone(),
        &authority,
        &SessionStore::default(),
        &work.actions,
        &work.evidence,
        &work.candidates,
        &work.gates,
    );
    runtime.accept_progress = Some(sdable_core::acceptance::AcceptProgress::new(
        project.clone(),
        change.id.clone(),
        change.revision,
        "receipt".into(),
    ));
    let action = |id: &str, status: &str, source: &str| -> ActionExecution {
        serde_json::from_value(serde_json::json!({
            "id":id,"projectId":"p","changeId":change.id,"domain":"acceptance",
            "actor":{"kind":"human"},"kind":"acceptChange","title":id,"presentation":"dialog",
            "status":status,"startedAtMs":1,"updatedAtMs":1,"deadlineAtMs":100,
            "resultSourceTurnId":null,"sourceCommandId":source,"steps":[],"revision":1
        }))
        .unwrap()
    };
    runtime.action_executions = vec![
        action("active", "active", "other"),
        action("old", "failed", "old"),
        action("receipt", "failed", "receipt"),
    ];
    let selected = target_action_observations(&runtime);
    assert_eq!(
        selected
            .iter()
            .map(|item| item.id.as_str())
            .collect::<Vec<_>>(),
        vec!["active", "receipt"]
    );
    assert_eq!(
        selected[1].status,
        sdable_core::action::ActionStatus::Failed
    );
}

#[test]
fn command_lookup_returns_only_actions_with_the_exact_originating_command() {
    use sdable_core::action::{
        ActionActor, ActionDefinition, ActionExecution, ActionKey, ActionStatus, ActionStep,
        ActionStepStatus,
    };
    let project = ProjectId::from("p".to_owned());
    let directory = tempfile::tempdir().unwrap();
    let mut repository = sdable_core::authority_storage::AuthorityRepository::create_project(
        &directory.path().join("project.sqlite3"),
        &project,
    )
    .unwrap();
    let change = repository
        .create_change(
            &project,
            "create".to_owned().into(),
            sdable_core::authority::CreateChangeInput {
                title: "scope".into(),
                description: "scope".into(),
                ..Default::default()
            },
        )
        .unwrap();
    let definition = ActionDefinition::registered(ActionKey::DefineChange);
    let action = |id: &str, command: &str| ActionExecution {
        id: id.to_owned().into(),
        project_id: project.clone(),
        change_id: Some(change.id.clone()),
        attempt_id: None,
        session_id: None,
        domain: definition.domain,
        actor: ActionActor::Human,
        kind: ActionKey::DefineChange,
        title: definition.title.into(),
        presentation: definition.presentation,
        status: ActionStatus::Active,
        started_at_ms: 1,
        updated_at_ms: 1,
        deadline_at_ms: 100,
        objective: None,
        trigger: None,
        supersedes_execution_id: None,
        material_basis: None,
        configuration_basis: None,
        result_reason: None,
        result_source_turn_id: None,
        source_command_id: Some(command.into()),
        confirmation_basis: None,
        steps: definition
            .steps
            .iter()
            .enumerate()
            .map(|(index, key)| ActionStep {
                key: (*key).into(),
                status: if index == 0 {
                    ActionStepStatus::Active
                } else {
                    ActionStepStatus::Pending
                },
                started_at_ms: (index == 0).then_some(1),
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
    };
    let scope = crate::control_plane::change::ActionReadScope::Change(change.id.clone());
    let wanted = action("wanted", "command:1");
    repository
        .seed_domains_for_test(&project, &scope.fixture_selection(), |work| {
            work.actions
                .put(wanted.clone())
                .map_err(sdable_core::error::ErrorInput::source)?;
            work.actions
                .put(action("other", "command:10"))
                .map_err(sdable_core::error::ErrorInput::source)?;
            Ok(())
        })
        .unwrap();
    assert_eq!(
        repository
            .actions_for_command(&project, "command:1")
            .unwrap(),
        vec![wanted]
    );
    assert!(
        repository
            .actions_for_command(&project, "unknown")
            .unwrap()
            .is_empty()
    );
}

#[test]
fn inline_receipt_replays_identical_summary_and_rejects_changed_summary() {
    let project = ProjectId::from("p".to_owned());
    let attempt = sdable_core::authority::AttemptId::from("a".to_owned());
    let directory = tempfile::tempdir().unwrap();
    let mut repository = sdable_core::authority_storage::AuthorityRepository::create_project(
        &directory.path().join("project.sqlite3"),
        &project,
    )
    .unwrap();
    let draft = repository
        .create_change(
            &project,
            "create".to_owned().into(),
            sdable_core::authority::CreateChangeInput {
                title: "Inline summary replay".into(),
                description: "Author summary remains an immutable observation input".into(),
                destination_ref: Some("main".into()),
                ..Default::default()
            },
        )
        .unwrap();
    let running = repository
        .begin_running_with_basis(
            &project,
            &draft.id,
            "run".to_owned().into(),
            draft.revision,
            attempt.clone(),
            draft.workspace.id.unwrap(),
            "main".into(),
            "head".into(),
            "catalog".into(),
            vec![],
        )
        .unwrap();
    let change = running.id;

    let mut input = EvidenceInput {
        kind: EvidenceKind::Terminal,
        summary: "Actual observation; native scope remains unverified".into(),
        content: "original output".into(),
    };
    let receipt = repository
        .submit_evidence(
            &project,
            &change,
            &attempt,
            None,
            input.clone(),
            vec![],
            "basis".into(),
            EvidenceProvenance {
                source: EvidenceSource::AgentReport,
                source_action_execution: None,
            },
            "inline-key".into(),
            None,
        )
        .unwrap();
    assert_eq!(
        repository
            .replay_agent_evidence(&project, &change, &input, &[], "inline-key")
            .unwrap()
            .unwrap(),
        receipt
    );
    let scope = crate::control_plane::change::ActionReadScope::Change(change.clone());
    let original = serde_json::to_value(
        &repository
            .read_fixture_domains(&project, &scope.fixture_selection())
            .unwrap()
            .evidence,
    )
    .unwrap();
    input.summary = "Different conclusion".into();
    let error = repository
        .replay_agent_evidence(&project, &change, &input, &[], "inline-key")
        .unwrap_err();
    assert!(
        matches!(error.find_source::<EvidenceError>(), Some(EvidenceError::CommandPayloadMismatch(key)) if key == "inline-key")
    );
    assert_eq!(
        original,
        serde_json::to_value(
            &repository
                .read_fixture_domains(&project, &scope.fixture_selection())
                .unwrap()
                .evidence
        )
        .unwrap()
    );
}
