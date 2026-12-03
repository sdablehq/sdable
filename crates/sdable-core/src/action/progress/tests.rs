#![cfg(test)]
use super::*;

fn step(key: &str, parent: Option<&str>) -> ActionStep {
    ActionStep {
        key: key.into(),
        parent_key: parent.map(str::to_owned),
        ..Default::default()
    }
}

#[test]
fn containment_rejects_duplicate_missing_and_cyclic_identity() {
    for invalid_plan in [
        vec![step("a", None), step("a", None)],
        vec![step("a", Some("other-execution"))],
        vec![step("a", Some("b")), step("b", Some("a"))],
    ] {
        let error = validate(&invalid_plan).unwrap_err();
        assert!(error.context.get("reason").is_some());
    }
}

#[test]
fn discovered_children_start_with_active_parent_and_keep_dependencies_separate() {
    let mut parent = step("cleanup", None);
    parent.status = ActionStepStatus::Active;
    let mut dependent = step("verify", Some("directory"));
    dependent.depends_on = Some(vec!["directory".into()]);
    let mut plan = admit_children(
        &[parent],
        "cleanup",
        vec![step("directory", None), dependent],
    )
    .unwrap();
    super::super::startup::transition(&mut plan, "directory", ActionStepStatus::Active, 10, None)
        .unwrap();
    assert_eq!(plan[0].status, ActionStepStatus::Active);
    assert!(
        super::super::startup::transition(&mut plan, "verify", ActionStepStatus::Active, 11, None)
            .is_err()
    );
    super::super::startup::transition(
        &mut plan,
        "directory",
        ActionStepStatus::Completed,
        12,
        None,
    )
    .unwrap();
    super::super::startup::transition(&mut plan, "verify", ActionStepStatus::Active, 13, None)
        .unwrap();
    super::super::startup::transition(&mut plan, "verify", ActionStepStatus::Completed, 14, None)
        .unwrap();
    assert_eq!(plan[0].status, ActionStepStatus::Active);
    assert_eq!(plan[1].parent_key.as_deref(), Some("cleanup"));
    assert_eq!(plan[2].parent_key.as_deref(), Some("directory"));
}

#[test]
fn rejected_discovery_preserves_existing_plan() {
    let existing = vec![step("parent", None)];
    let before = existing.clone();
    assert!(admit_children(&existing, "parent", vec![step("parent", None)]).is_err());
    assert_eq!(existing, before);
    let mut started = step("child", None);
    started.started_at_ms = Some(1);
    assert!(admit_children(&existing, "parent", vec![started]).is_err());
}

#[test]
fn sqlite_snapshot_preserves_hierarchy_diagnostic_and_rejects_stale_update() {
    use crate::{
        authority_storage::AuthorityRepository, project_storage::ProjectDatabase,
        work_storage::FixtureSelection,
    };
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("project.db");
    let mut action = super::super::test_support::sample_execution();
    action.change_id = None;
    action.session_id = None;
    ProjectDatabase::create(&path, &action.project_id).unwrap();
    let project = action.project_id.clone();
    let mut repository = AuthorityRepository::open_project(&path, &project).unwrap();
    let initial = repository.put_action(action).unwrap();
    let parent = "writeDocuments".to_string();
    let admitted =
        admit_children(&initial.steps, &parent, vec![step("writeProposal", None)]).unwrap();
    let primary = ErrorScope::named("agentTurnFailed").message("original producer failure");
    let diagnostic = serde_json::json!({"code":primary.code,"data":primary.diagnostic_data(),"message":primary.technical_detail});
    let stored = repository
        .update_action(
            &project,
            &initial.id,
            Some(initial.revision),
            20,
            |action| {
                action.steps = admitted;
                let child = action.steps.last_mut().unwrap();
                child.status = ActionStepStatus::Failed;
                child.started_at_ms = Some(12);
                child.finished_at_ms = Some(19);
                child.diagnostic = Some(diagnostic.clone());
                Ok(())
            },
        )
        .unwrap();
    let attempted = std::cell::Cell::new(false);
    assert!(
        repository
            .update_action(&project, &initial.id, Some(initial.revision), 21, |_| {
                attempted.set(true);
                Ok(())
            })
            .is_err()
    );
    assert!(!attempted.get());
    drop(repository);
    let reopened = AuthorityRepository::open_project(&path, &project).unwrap();
    let snapshot = reopened
        .read_fixture_domains(&project, &FixtureSelection::Action(initial.id.clone()))
        .unwrap();
    assert_eq!(snapshot.actions.execution(&initial.id), Some(&stored));
    assert_eq!(
        stored.steps.last().unwrap().diagnostic.as_ref(),
        Some(&diagnostic)
    );
    assert_eq!(stored.steps[0].status, ActionStepStatus::Active);
}

#[test]
fn completion_does_not_invent_child_effects() {
    let mut execution = super::super::test_support::sample_execution();
    let parent = execution.steps[0].key.clone();
    execution.steps =
        admit_children(&execution.steps, &parent, vec![step("not-executed", None)]).unwrap();
    execution.complete();
    assert_eq!(
        execution.steps.last().unwrap().status,
        ActionStepStatus::Pending
    );
    assert!(execution.validate().is_err());
}

#[test]
fn repeated_admission_keeps_actual_state_and_acknowledges_terminal_parent() {
    let mut parent = step("parent", None);
    parent.status = ActionStepStatus::Failed;
    let mut child = step("resource", Some("parent"));
    child.label = Some("exact instance".into());
    child.timeout_seconds = Some(30);
    child.status = ActionStepStatus::Failed;
    child.detail = Some("original detail".into());
    child.diagnostic = Some(serde_json::json!({"data":{"errorId":"original"}}));
    child.started_at_ms = Some(10);
    child.finished_at_ms = Some(20);
    let existing = vec![parent, child.clone()];
    let mut proposed = step("resource", None);
    proposed.label = child.label.clone();
    proposed.timeout_seconds = child.timeout_seconds;
    proposed.detail = Some("must not replace original".into());
    assert_eq!(
        admit_children(&existing, "parent", vec![proposed]).unwrap(),
        existing
    );
    assert!(admit_children(&existing, "parent", vec![step("new-resource", None)]).is_err());
}

#[test]
fn repeated_admission_rejects_conflicting_plan_and_duplicate_batch_atomically() {
    let mut child = step("resource", Some("parent"));
    child.label = Some("instance".into());
    child.timeout_seconds = Some(30);
    let existing = vec![step("parent", None), child.clone(), step("other", None)];
    for field in ["parent", "label", "timeout", "dependency"] {
        let mut proposed = child.clone();
        match field {
            "parent" => proposed.parent_key = Some("other".into()),
            "label" => proposed.label = Some("different".into()),
            "timeout" => proposed.timeout_seconds = Some(60),
            _ => proposed.depends_on = Some(vec!["other".into()]),
        }
        assert!(
            admit_children(&existing, "parent", vec![step("new", None), proposed]).is_err(),
            "{field}"
        );
    }
    assert!(admit_children(&existing, "parent", vec![child.clone(), child]).is_err());
    assert_eq!(existing.len(), 3);
}

#[test]
fn repeated_nested_subset_uses_already_admitted_parent_without_recreating_it() {
    let existing = vec![
        step("root", None),
        step("instance", Some("root")),
        step("phase", Some("instance")),
    ];
    assert_eq!(
        admit_children(&existing, "root", vec![step("phase", Some("instance"))]).unwrap(),
        existing
    );
    assert!(admit_children(&existing, "instance", vec![step("root", Some("instance"))]).is_err());
}

#[test]
fn actual_completed_fact_replays_original_transitions_and_preserves_time_on_readback() {
    let mut steps = vec![step("parent", None), step("phase", Some("parent"))];
    assert!(
        observe_fact(
            &mut steps,
            "phase",
            ActionStepStatus::Completed,
            900,
            None,
            None,
            None,
            None
        )
        .is_err()
    );
    assert!(
        observe_fact(
            &mut steps,
            "phase",
            ActionStepStatus::Completed,
            900,
            None,
            None,
            Some(100),
            None
        )
        .is_err()
    );
    assert!(
        observe_fact(
            &mut steps,
            "phase",
            ActionStepStatus::Completed,
            900,
            None,
            None,
            Some(100),
            Some(99)
        )
        .is_err()
    );
    assert_eq!(steps[1].status, ActionStepStatus::Pending);
    assert!(
        observe_fact(
            &mut steps,
            "phase",
            ActionStepStatus::Completed,
            900,
            Some("actual result".into()),
            None,
            Some(100),
            Some(130)
        )
        .unwrap()
    );
    assert_eq!(steps[1].started_at_ms, Some(100));
    assert_eq!(steps[1].finished_at_ms, Some(130));
    assert_eq!(steps[0].status, ActionStepStatus::Pending);
    let recovered: Vec<ActionStep> =
        serde_json::from_value(serde_json::to_value(&steps).unwrap()).unwrap();
    assert_eq!(recovered, steps);
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("actual-time.db");
    let mut action = super::super::test_support::sample_execution();
    action.change_id = None;
    action.session_id = None;
    let parent = "writeDocuments".to_string();
    action.steps =
        admit_children(&action.steps, &parent, vec![step("writeProposal", None)]).unwrap();
    observe_fact(
        &mut action.steps,
        "writeProposal",
        ActionStepStatus::Completed,
        900,
        None,
        None,
        Some(100),
        Some(130),
    )
    .unwrap();
    let project = action.project_id.clone();
    let id = action.id.clone();
    crate::project_storage::ProjectDatabase::create(&path, &project).unwrap();
    let mut repository =
        crate::authority_storage::AuthorityRepository::open_project(&path, &project).unwrap();
    repository.put_action(action).unwrap();
    drop(repository);
    let reopened =
        crate::authority_storage::AuthorityRepository::open_project(&path, &project).unwrap();
    let snapshot = reopened
        .read_fixture_domains(
            &project,
            &crate::work_storage::FixtureSelection::Action(id.clone()),
        )
        .unwrap();
    let actual = snapshot
        .actions
        .execution(&id)
        .unwrap()
        .steps
        .iter()
        .find(|step| step.key == "writeProposal")
        .unwrap();
    assert_eq!(
        (actual.started_at_ms, actual.finished_at_ms),
        (Some(100), Some(130))
    );
    let before = steps.clone();
    assert!(
        !observe_fact(
            &mut steps,
            "phase",
            ActionStepStatus::Completed,
            1000,
            None,
            None,
            Some(200),
            Some(220)
        )
        .unwrap()
    );
    assert!(
        observe_fact(
            &mut steps,
            "phase",
            ActionStepStatus::Active,
            1000,
            None,
            None,
            Some(200),
            None
        )
        .is_err()
    );
    assert_eq!(steps, before);
}

#[test]
fn duplicate_actual_active_fact_is_noop_and_does_not_replace_its_start() {
    let mut steps = vec![step("phase", None)];
    assert!(
        observe_fact(
            &mut steps,
            "phase",
            ActionStepStatus::Active,
            900,
            Some("waiting".into()),
            None,
            Some(100),
            None
        )
        .unwrap()
    );
    assert!(
        !observe_fact(
            &mut steps,
            "phase",
            ActionStepStatus::Active,
            1000,
            Some("waiting".into()),
            None,
            Some(100),
            None
        )
        .unwrap()
    );
    assert!(
        observe_fact(
            &mut steps,
            "phase",
            ActionStepStatus::Active,
            1000,
            Some("new detail".into()),
            None,
            Some(100),
            None
        )
        .unwrap()
    );
    assert_eq!(steps[0].started_at_ms, Some(100));
    assert!(
        observe_fact(
            &mut steps,
            "phase",
            ActionStepStatus::Active,
            1000,
            None,
            None,
            Some(101),
            None
        )
        .is_err()
    );
    assert_eq!(steps[0].started_at_ms, Some(100));
}

#[test]
fn optional_dependencies_preserve_wire_knowledge_and_historical_admission() {
    let unknown_wire = serde_json::json!({"key":"child","status":"pending"});
    let unknown: ActionStep = serde_json::from_value(unknown_wire.clone()).unwrap();
    assert_eq!(unknown.depends_on, None);
    assert_eq!(ActionStep::default().depends_on, None);
    assert_eq!(serde_json::to_value(&unknown).unwrap(), unknown_wire);
    for edges in [vec![], vec!["parent".to_owned()]] {
        let mut wire = unknown_wire.clone();
        wire["dependsOn"] = serde_json::json!(edges);
        let known: ActionStep = serde_json::from_value(wire.clone()).unwrap();
        assert_eq!(known.depends_on, Some(edges));
        assert_eq!(serde_json::to_value(&known).unwrap(), wire);
    }
    for malformed in [serde_json::Value::Null, serde_json::json!("parent")] {
        let mut wire = unknown_wire.clone();
        wire["dependsOn"] = malformed;
        assert!(serde_json::from_value::<ActionStep>(wire).is_err());
    }
    let existing = admit_children(&[step("parent", None)], "parent", vec![unknown]).unwrap();
    let mut current = step("child", None);
    current.depends_on = Some(Vec::new());
    let acknowledged = admit_children(&existing, "parent", vec![current]).unwrap();
    assert_eq!(
        acknowledged, existing,
        "recovery never fills historical unknown relations"
    );
    assert!(
        serde_json::to_value(&acknowledged[1])
            .unwrap()
            .get("dependsOn")
            .is_none()
    );
}
