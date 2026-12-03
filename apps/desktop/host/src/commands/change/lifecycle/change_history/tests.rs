#![cfg(test)]
use super::*;
use sdable_core::{
    change_history::{HistoryApplicability, HistorySource, HistorySummary},
    evidence::{EvidenceKind, EvidenceRecord},
};

fn image_event(reference: String) -> HistoryEvent {
    let digest =
        sdable_core::evidence::resources::content_hash(EvidenceKind::Image, &reference).unwrap();
    let record: EvidenceRecord = serde_json::from_value(serde_json::json!({
        "id": "e-1", "projectId": "p", "changeId": "c", "attemptId": "a-1",
        "kind": "image", "summary": null, "content": reference,
        "contentHash": digest
    }))
    .unwrap();
    HistoryEvent {
        history_version: 1,
        summary: HistorySummary {
            event_id: "event-1".into(),
            project_id: ProjectId::from("p".to_string()),
            change_id: ChangeId::from("c".to_string()),
            sequence: 1,
            kind: "evidenceRecorded".into(),
            schema_version: sdable_core::change_history::SCHEMA_VERSION,
            source: HistorySource::Evidence {
                evidence_id: record.id.clone(),
            },
            occurred_at_ms: None,
            recorded_at_ms: 1,
        },
        data: HistoryData::EvidenceRecorded { record },
        applicability: HistoryApplicability::Unknown,
    }
}

#[test]
fn history_original_uses_authorized_resource_and_fails_closed_on_missing_or_changed_file() {
    let images = tempfile::tempdir().unwrap();
    let other = tempfile::tempdir().unwrap();
    let original = "data:image/png;base64,AQID";
    let reference = sdable_core::evidence::resources::retain(images.path(), original).unwrap();
    assert!(read_history_image(other.path(), &mut image_event(reference.clone())).is_err());
    let mut event = image_event(reference.clone());
    read_history_image(images.path(), &mut event).unwrap();
    let HistoryData::EvidenceRecorded { record } = event.data else {
        panic!("evidence event expected")
    };
    assert_eq!(record.content, original);
    let path = std::fs::read_dir(images.path())
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    std::fs::write(&path, "changed original").unwrap();
    let rejected =
        read_history_image(images.path(), &mut image_event(reference.clone())).unwrap_err();
    assert!(
        rejected
            .as_error()
            .to_string()
            .contains("History event event-1")
    );
    let diagnostic =
        sdable_core::error::ErrorScope::named("get_change_history_detail").capture(rejected);
    assert!(
        diagnostic.diagnostic_data()["sources"]
            .to_string()
            .contains("digest mismatch")
    );
    std::fs::remove_file(path).unwrap();
    let unavailable = read_history_image(images.path(), &mut image_event(reference)).unwrap_err();
    assert!(unavailable.as_error().to_string().contains("unavailable"));
    assert_eq!(
        unavailable.find_source::<std::io::Error>().unwrap().kind(),
        std::io::ErrorKind::NotFound
    );
}

#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "Test-only fixture constructs historical or faulted receipts to exercise the production owner boundary"
)]
fn real_work_producer_serializes_materialized_pages_and_keeps_owner_failure_identity() {
    use sdable_core::{
        action::{
            ActionActor, ActionDefinition, ActionExecution, ActionKey, ActionStatus, ActionStep,
            ActionStepStatus,
        },
        authority::{CommandId, CreateChangeInput},
        authority_storage::AuthorityRepository,
        change_history::{
            HistoryMemberQuery, HistoryMemberTarget, HistoryNodeQuery, HistoryStepQuery,
        },
    };
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("project.sqlite3");
    let p = ProjectId::from("p".to_string());
    let mut repository = AuthorityRepository::create_project(&path, &p).unwrap();
    let change = repository
        .create_change(
            &p,
            CommandId::from("create".to_string()),
            CreateChangeInput {
                title: "History contract test".into(),
                description: "Explicit local test material".into(),
                ..Default::default()
            },
        )
        .unwrap();
    let definition = ActionDefinition::registered(ActionKey::DefineChange);
    let mut action = ActionExecution {
        id: "real-work".to_string().into(),
        project_id: p.clone(),
        change_id: Some(change.id.clone()),
        attempt_id: None,
        session_id: None,
        domain: definition.domain,
        actor: ActionActor::Human,
        kind: ActionKey::DefineChange,
        title: definition.title.into(),
        presentation: definition.presentation,
        status: ActionStatus::Active,
        started_at_ms: 10,
        updated_at_ms: 11,
        deadline_at_ms: 100,
        objective: None,
        trigger: None,
        supersedes_execution_id: None,
        material_basis: None,
        configuration_basis: None,
        result_reason: None,
        result_source_turn_id: None,
        source_command_id: None,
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
                started_at_ms: (index == 0).then_some(10),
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
    let original_steps = action.steps.clone();
    let scope = ActionReadScope::Change(change.id.clone());
    repository
        .seed_domains_for_test(&p, &scope.fixture_selection(), |work| {
            work.actions
                .put(action.clone())
                .map_err(sdable_core::error::ErrorInput::source)
        })
        .unwrap();
    let initial = repository
        .change_history_nodes(&p, &change.id, &HistoryNodeQuery::default())
        .unwrap();
    let node = initial
        .items
        .iter()
        .find(|n| {
            matches!(
                n.content,
                sdable_core::change_history::HistoryNodeContent::Action { .. }
            )
        })
        .unwrap();
    let node_id = node.id.clone();
    let committed_action = repository
        .read_fixture_domains(&p, &scope.fixture_selection())
        .unwrap()
        .actions
        .execution(&action.id)
        .unwrap()
        .clone();
    action.kind = ActionKey::ImplementChange;
    action.steps = vec![action.steps[0].clone()];
    action.steps[0].key = "implement".into();
    action.steps[0].status = ActionStepStatus::Failed;
    action.steps[0].finished_at_ms = Some(12);
    action.status = ActionStatus::Failed;
    action.error_code = Some(sdable_core::action::ErrorCode::new(90001));
    action.updated_at_ms = 12;
    let error = repository
        .seed_domains_for_test(&p, &scope.fixture_selection(), |work| {
            work.actions
                .put(action.clone())
                .map_err(sdable_core::error::ErrorInput::source)
        })
        .unwrap_err();
    assert!(
        matches!(
            error.find_source::<sdable_core::action::ActionStoreError>(),
            Some(sdable_core::action::ActionStoreError::IdentityConflict(_))
        ),
        "expected Action owner conflict, got {error:?}"
    );
    let owner_id = error
        .find_source::<sdable_core::error::ScopedError>()
        .unwrap()
        .error_id()
        .unwrap()
        .to_string();
    let diagnostic = crate::response::transport_error(
        sdable_core::error::ErrorScope::named("get_change_history_nodes"),
        error,
    );
    assert_eq!(diagnostic.error_id(), Some(owner_id.as_str()));
    assert_eq!(
        diagnostic.code,
        sdable_core::error::ErrorScope::named("actionIdentityConflict")
            .descriptor()
            .code
    );
    let wire = serde_json::to_value(crate::response::CommandError::Failure(diagnostic)).unwrap();
    assert_eq!(wire["data"]["context"]["expected"]["kind"], "defineChange");
    assert_eq!(wire["data"]["context"]["actual"]["kind"], "implementChange");
    assert_eq!(wire["data"]["context"]["executionId"], action.id.as_str());
    assert_eq!(
        repository
            .read_fixture_domains(&p, &scope.fixture_selection())
            .unwrap()
            .actions
            .execution(&action.id),
        Some(&committed_action)
    );
    assert_eq!(
        serde_json::to_value(
            repository
                .change_history_nodes(&p, &change.id, &HistoryNodeQuery::default())
                .unwrap()
        )
        .unwrap(),
        serde_json::to_value(&initial).unwrap()
    );
    action.kind = ActionKey::DefineChange;
    action.steps = original_steps;
    action.error_code = None;
    action.status = ActionStatus::Completed;
    action.steps[0].status = ActionStepStatus::Completed;
    action.steps[0].finished_at_ms = Some(12);
    repository
        .seed_domains_for_test(&p, &scope.fixture_selection(), |work| {
            work.actions
                .put(action.clone())
                .map_err(sdable_core::error::ErrorInput::source)
        })
        .unwrap();
    let main = repository
        .change_history_nodes(&p, &change.id, &HistoryNodeQuery::default())
        .unwrap();
    let node = main.items.iter().find(|n| n.id == node_id).unwrap();
    assert_eq!(node.member_count, 4);
    assert_eq!(node.step_count, 1);
    assert!(node.end_recorded);
    assert_eq!(node.duration_ms, Some(2));
    let steps = repository
        .change_history_steps(
            &p,
            &change.id,
            &HistoryStepQuery {
                history_version: 1,
                node_id: node_id.clone(),
                limit: 30,
                cursor: None,
            },
        )
        .unwrap();
    assert_eq!(steps.items.len(), 1);
    assert_eq!(steps.items[0].status, ActionStepStatus::Completed);
    let members = repository
        .change_history_members(
            &p,
            &change.id,
            &HistoryMemberQuery {
                history_version: 1,
                target: HistoryMemberTarget::Node { node_id },
                limit: 30,
                cursor: None,
            },
        )
        .unwrap();
    assert_eq!(members.items.len(), 4);
    let detail = repository
        .change_history_detail(&p, &change.id, &node.anchor_event_id, 1)
        .unwrap();
    let payload = serde_json::to_value(&main).unwrap();
    assert!(payload.get("timeline").is_none());
    assert!(payload["items"][1].get("eventIds").is_none());
    assert!(payload["items"][1].get("steps").is_none());
    assert_eq!(payload["historyVersion"], 1);
    assert_eq!(payload["items"][1]["content"]["key"], "defineChange");
    drop(repository);
    let reopened = AuthorityRepository::open_project(&path, &p).unwrap();
    assert_eq!(
        serde_json::to_value(
            reopened
                .change_history_nodes(&p, &change.id, &HistoryNodeQuery::default())
                .unwrap()
        )
        .unwrap(),
        payload
    );
    if let Ok(destination) = std::env::var("SDABLE_HISTORY_CONTRACT_OUTPUT") {
        std::fs::write(
            destination,
            serde_json::to_vec_pretty(
                &serde_json::json!({"change":change,"main":main,"steps":steps,"members":members,"detail":detail}),
            )
            .unwrap(),
        )
        .unwrap();
    }
}
