#![cfg(test)]
use super::*;
use crate::action::{ActionDefinition, ActionKey, ActionStepStatus};

#[test]
fn definition_plans_preserve_exact_historical_topology_and_reject_unknown_producers() {
    let mut old: Vec<_> = LEGACY_ROOTS
        .iter()
        .map(|key| ActionStep {
            key: (*key).into(),
            ..Default::default()
        })
        .collect();
    old[2].status = ActionStepStatus::Completed;
    old[2].started_at_ms = Some(3);
    old[2].finished_at_ms = Some(4);
    let bytes = serde_json::to_vec(&old).unwrap();
    let read: Vec<ActionStep> = serde_json::from_slice(&bytes).unwrap();
    validate(&read).unwrap();
    assert!(is_legacy(&read));
    assert_eq!(read, old);
    let mut historical = crate::action::test_support::sample_execution();
    historical.steps = read;
    historical.source_command_id = Some("legacy-definition:original-turn".into());
    historical.confirmation_basis = Some("original-proposal".into());
    historical.material_basis = Some("original-commit".into());
    let mut store = crate::action::ActionStore::default();
    let persisted = store.put(historical).unwrap();
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("actions.json");
    store.persist(&path).unwrap();
    assert_eq!(
        crate::action::ActionStore::load(&path)
            .unwrap()
            .execution(&persisted.id),
        Some(&persisted)
    );
    let new = ActionDefinition::registered(ActionKey::DefineChange).initial_steps();
    validate(&new).unwrap();
    assert!(!is_legacy(&new));
    assert_eq!(
        new.iter().map(|s| s.key.as_str()).collect::<Vec<_>>(),
        ROOTS
    );
    old[2].key = "unknownInitialization".into();
    assert!(validate(&old).is_err());
}

#[test]
fn creation_preview_reports_the_draft_before_any_change_identity() {
    let project: crate::ProjectId = "project".to_owned().into();
    let preview = creation_preview(
        &project,
        "project-plan-save:definition-save:plan".to_owned().into(),
        "definition-save:plan",
        "proposal-event",
        "material-commit",
        7,
    );
    assert!(preview.change_id.is_none());
    assert_eq!(
        preview.source_command_id.as_deref(),
        Some("definition-save:plan")
    );
    assert_eq!(
        preview
            .steps
            .iter()
            .filter(|step| step.parent_key.is_none())
            .map(|step| step.key.as_str())
            .collect::<Vec<_>>(),
        ROOTS
    );
    let draft = preview
        .steps
        .iter()
        .find(|step| step.key == "createDraft")
        .unwrap();
    assert_eq!(draft.status, ActionStepStatus::Active);
    assert_eq!(draft.started_at_ms, Some(7));
    assert!(
        preview
            .steps
            .iter()
            .filter(|step| step.key != "createDraft")
            .all(|step| { step.status == ActionStepStatus::Pending })
    );
    let description = preview
        .steps
        .iter()
        .find(|step| step.key == "recordDescription")
        .unwrap();
    assert_eq!(description.depends_on, Some(vec!["createDraft".to_owned()]));
    assert!(!is_legacy(&preview.steps));
    validate(&preview.steps).unwrap();
}

#[test]
fn exact_receipt_settles_whole_definition_tree_without_inventing_timing_or_writes() {
    use crate::action::{ActionStore, test_support::sample_execution};
    let mut action = sample_execution();
    action.steps.extend(DOCUMENTS.iter().map(|key| ActionStep {
        key: (*key).into(),
        parent_key: Some("writeDocuments".into()),
        ..Default::default()
    }));
    action
        .steps
        .iter_mut()
        .find(|s| s.key == "writeSpecs")
        .unwrap()
        .status = ActionStepStatus::Skipped;
    action
        .steps
        .iter_mut()
        .find(|s| s.key == "finish")
        .unwrap()
        .status = ActionStepStatus::Active;
    action.steps[0].status = ActionStepStatus::Completed;
    let failed = action
        .steps
        .iter_mut()
        .find(|step| step.key == "writeTasks")
        .unwrap();
    failed.status = ActionStepStatus::Failed;
    failed.started_at_ms = Some(20);
    failed.finished_at_ms = Some(21);
    failed.detail = Some("Interrupted before success receipt readback".into());
    failed.diagnostic = Some(serde_json::json!({"originalFailure":true}));
    let id = action.id.clone();
    let mut store = ActionStore::default();
    store.put(action).unwrap();
    let settled = store
        .reconcile_definition_receipt_using(&id, |_| Ok(Some(true)), 50)
        .unwrap();
    assert_eq!(settled.len(), 1);
    let result = store.execution(&id).unwrap();
    result.validate().unwrap();
    assert!(result.steps.iter().all(|s| matches!(
        s.status,
        ActionStepStatus::Completed | ActionStepStatus::Skipped
    )));
    assert_eq!(
        result
            .steps
            .iter()
            .find(|s| s.key == "writeSpecs")
            .unwrap()
            .status,
        ActionStepStatus::Skipped
    );
    assert!(
        result
            .steps
            .iter()
            .all(|s| s.started_at_ms.is_none() && s.finished_at_ms.is_none())
    );
    let settled = result
        .steps
        .iter()
        .find(|step| step.key == "writeTasks")
        .unwrap();
    assert!(settled.detail.is_none() && settled.diagnostic.is_none());
    assert!(
        store
            .reconcile_definition_receipt_using(&id, |_| Ok(Some(true)), 60)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn external_file_steps_are_recognized_under_the_same_write_parent() {
    let mut steps = ROOTS
        .iter()
        .map(|key| ActionStep {
            key: (*key).into(),
            ..Default::default()
        })
        .collect::<Vec<_>>();
    for (key, parent) in [
        ("createChange", "writeDocuments"),
        ("writeSpecs", "writeDocuments"),
        ("writeFiles", "writeDocuments"),
        ("writeSpec:custom", "writeSpecs"),
        ("writeFile:0", "writeFiles"),
    ] {
        steps.push(ActionStep {
            key: key.into(),
            parent_key: Some(parent.into()),
            ..Default::default()
        });
    }
    validate(&steps).unwrap();
    steps.push(ActionStep {
        key: "writeFile:not-an-index".into(),
        parent_key: Some("writeFiles".into()),
        ..Default::default()
    });
    assert!(validate(&steps).is_err());
}
