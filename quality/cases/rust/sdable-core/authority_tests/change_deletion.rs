#![cfg(test)]
use super::*;

#[test]
fn delete_preserves_the_entire_plan_in_every_unfinished_stage() {
    for stage in [Stage::Draft, Stage::Running, Stage::Ready] {
        let mut store = AuthorityStore::default();
        let mut plan = store
            .create_change_with_description(
                &project(),
                CommandId::from(format!("create-{stage:?}")),
                "Keep title".into(),
                "Keep description".into(),
                vec!["spec".into()],
                Vec::new(),
                vec!["principle".into()],
                Some("main".into()),
            )
            .unwrap();
        plan.requirement_keys = vec!["requirement".into()];
        plan.requirements = vec![RequirementRecord {
            id: RequirementId::from("requirement".to_string()),
            change_id: plan.id.clone(),
            kind: RequirementKind::OpenSpec,
            spec: "spec".into(),
            operation: RequirementOperation::Added,
            content: "Keep requirement".into(),
            scenarios: vec!["Keep scenario".into()],
            content_fingerprint: "fingerprint".into(),
        }];
        plan.stage = stage;
        plan.definition_documents = Some(definition_documents());
        plan.open_spec_change_name = Some("keep-definition".into());
        plan.definition_fingerprint = Some("keep-fingerprint".into());
        plan.candidate_basis = Some("discard-execution-basis".into());
        store.changes.insert(plan.id.clone(), plan.clone());
        store.clock_ms = Some(123);
        let deleted = store.delete_change(&project(), &plan.id).unwrap();
        let mut expected = plan.clone();
        expected.stage = Stage::Cancelled;
        expected.stage_entered_at_ms = Some(123);
        expected.stage_entry_times.insert("Cancelled".into(), 123);
        expected.execution_state = ExecutionState::Idle;
        expected.attempt_id = None;
        expected.candidate_basis = None;
        expected.workspace.state = WorkspaceState::Removed;
        expected.workspace.revision += 1;
        assert_eq!(deleted, expected, "all plan fields must survive {stage:?}");
        assert_eq!(store.changes.get(&plan.id), Some(&expected));
        assert!(store.delete_change(&project(), &plan.id).is_err());
        store.remove_change(&project(), &plan.id).unwrap();
        assert!(!store.changes.contains_key(&plan.id));
    }
}

#[test]
fn done_and_wrong_operation_are_rejected_without_mutation() {
    for stage in [Stage::Draft, Stage::Running, Stage::Ready, Stage::Done] {
        let mut store = AuthorityStore::default();
        let mut change = store
            .create_change(
                &project(),
                CommandId::from("create".to_string()),
                "Keep".into(),
            )
            .unwrap();
        change.stage = stage;
        store.changes.insert(change.id.clone(), change.clone());
        let before = serde_json::to_value(&store).unwrap();
        assert!(store.remove_change(&project(), &change.id).is_err());
        if stage == Stage::Done {
            assert!(store.delete_change(&project(), &change.id).is_err());
        }
        assert_eq!(serde_json::to_value(&store).unwrap(), before);
    }
}

#[test]
fn deletion_is_guarded_by_project_and_stage_not_material_revision() {
    let mut store = AuthorityStore::default();
    let plan = store
        .create_change(
            &project(),
            CommandId::from("retry".to_string()),
            "Keep".into(),
        )
        .unwrap();
    assert!(
        store
            .delete_change(&ProjectId::from("other".to_string()), &plan.id)
            .is_err()
    );
    assert_eq!(store.changes.get(&plan.id), Some(&plan));
    let deleted = store.delete_change(&project(), &plan.id).unwrap();
    assert_eq!(deleted.revision, plan.revision);
    assert!(store.delete_change(&project(), &plan.id).is_err());
    assert_eq!(store.changes.get(&plan.id), Some(&deleted));
    store.remove_change(&project(), &plan.id).unwrap();
}

#[test]
fn generic_transition_cannot_replace_cleanup() {
    for stage in [Stage::Draft, Stage::Running, Stage::Ready] {
        let mut store = AuthorityStore::default();
        let mut plan = store
            .create_change(
                &project(),
                CommandId::from("transition".to_string()),
                "Keep".into(),
            )
            .unwrap();
        plan.stage = stage;
        plan.execution_state = ExecutionState::AwaitRun;
        store.changes.insert(plan.id.clone(), plan.clone());
        assert!(
            store
                .transition(
                    &project(),
                    &plan.id,
                    CommandId::from("old-cancel".to_string()),
                    plan.revision,
                    Stage::Cancelled,
                    TransitionOwner::W1,
                )
                .is_err()
        );
        assert_eq!(store.changes.get(&plan.id), Some(&plan));
    }
}
