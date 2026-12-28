#![cfg(test)]
use super::*;
use crate::commands::definition_materials::DefinitionSteps;
use std::cell::RefCell;

struct Steps<'a> {
    controller: &'a ChangeController,
    action: &'a ActionExecution,
    observed: RefCell<Vec<ActionExecution>>,
}
impl DefinitionSteps for Steps<'_> {
    fn run<T>(
        &self,
        key: &str,
        work: impl FnOnce() -> Result<T, ErrorInput>,
    ) -> Result<T, ErrorInput> {
        self.controller
            .run_definition_step(self.action.id.as_str(), key, work, |a| {
                self.observed.borrow_mut().push(a.clone())
            })
    }
    fn group<T>(
        &self,
        key: &str,
        work: impl FnOnce() -> Result<T, ErrorInput>,
    ) -> Result<T, ErrorInput> {
        self.run(key, work)
    }
    fn children(&self, parent: &str, children: Vec<ActionStep>) -> Result<(), ErrorInput> {
        self.controller
            .admit_definition_children(self.action.id.as_str(), parent, children)
            .map(|_| ())
    }
    fn child<T>(
        &self,
        parent: &str,
        key: &str,
        label: &str,
        work: impl FnOnce() -> Result<T, ErrorInput>,
    ) -> Result<T, ErrorInput> {
        self.children(
            parent,
            vec![ActionStep {
                key: key.into(),
                label: Some(label.into()),
                depends_on: Some(vec![]),
                ..Default::default()
            }],
        )?;
        self.run(key, work)
    }
    fn skip(&self, key: &str, reason: &str) -> Result<(), ErrorInput> {
        self.controller
            .definition_step_fact(
                self.action.id.as_str(),
                key,
                ActionStepStatus::Skipped,
                Some(reason.into()),
                None,
            )
            .map(|_| ())
    }
}
fn writer(steps: &Steps<'_>, root: &std::path::Path, specs: &[&str]) -> Result<(), ErrorInput> {
    let documents = sdable_core::authority::DefinitionDocuments {
        references: Vec::new(),
        files: Vec::new(),
        contexts: Vec::new(),
        proposal: "proposal".into(),
        design: "design".into(),
        tasks: "tasks".into(),
        specs: specs
            .iter()
            .map(|slug| sdable_core::authority::DefinitionSpecDocument {
                capability: (*slug).into(),
                content: format!("spec {slug}"),
            })
            .collect(),
    };
    crate::commands::definition_documents::write_validation_documents_with_steps(
        crate::control_plane::process::command_executor().as_ref(),
        root,
        root,
        None,
        "plan",
        "description",
        "title",
        &documents,
        steps,
        None,
        None,
    )
}
fn workspace(root: &std::path::Path) -> std::path::PathBuf {
    let plan = root.join("openspec/changes/plan");
    std::fs::create_dir_all(&plan).unwrap();
    std::fs::write(plan.join(".openspec.yaml"), "schema: spec-driven\n").unwrap();
    plan
}

#[test]
fn actual_writer_settles_parent_after_capability_children_without_stale_revision() {
    let (dir, controller, action) = fixture();
    let plan = workspace(dir.path());
    let steps = Steps {
        controller: &controller,
        action: &action,
        observed: RefCell::new(vec![]),
    };
    writer(&steps, dir.path(), &["alpha", "alpha/beta"]).unwrap();
    assert_eq!(
        std::fs::read_to_string(plan.join("specs/alpha/beta/spec.md")).unwrap(),
        "spec alpha/beta"
    );
    let current = read(&controller, &action);
    assert_eq!(current.status, ActionStatus::Active);
    for key in [
        "writeDocuments",
        "createChange",
        "writeProposal",
        "writeSpecs",
        "writeSpec:alpha",
        "writeSpec:alpha/beta",
        "writeDesign",
        "writeTasks",
    ] {
        let node = current.steps.iter().find(|s| s.key == key).unwrap();
        assert_eq!(node.status, ActionStepStatus::Completed, "{key}");
        assert!(node.started_at_ms.is_some() && node.finished_at_ms.is_some());
    }
    let observations = steps.observed.borrow();
    let child_done = observations
        .iter()
        .find(|a| {
            a.steps
                .iter()
                .any(|s| s.key == "writeSpec:alpha/beta" && s.status == ActionStepStatus::Completed)
        })
        .unwrap();
    assert_eq!(
        child_done
            .steps
            .iter()
            .find(|s| s.key == "writeDocuments")
            .unwrap()
            .status,
        ActionStepStatus::Active
    );
    assert!(current.revision > child_done.revision);
    assert_eq!(
        current
            .steps
            .iter()
            .find(|s| s.key == "validate")
            .unwrap()
            .status,
        ActionStepStatus::Pending
    );
}

#[test]
fn actual_writer_no_specs_and_document_failure_keep_truthful_tree_and_error() {
    let (dir, controller, action) = fixture();
    let plan = workspace(dir.path());
    std::fs::create_dir(plan.join("design.md")).unwrap();
    let steps = Steps {
        controller: &controller,
        action: &action,
        observed: RefCell::new(vec![]),
    };
    let error = writer(&steps, dir.path(), &[]).unwrap_err();
    let original = ErrorScope::named("defineChangeFailed").capture(error);
    let failed = controller
        .fail_owned_definition_execution(
            &action.project_id,
            action.id.as_str(),
            &action_continuation(&controller, &action),
            false,
            &original,
        )
        .unwrap();
    assert_eq!(failed.error_code, Some(original.code));
    failed.validate().unwrap();
    for key in ["writeDesign", "writeDocuments"] {
        let node = failed.steps.iter().find(|s| s.key == key).unwrap();
        assert_eq!(node.status, ActionStepStatus::Failed);
        assert!(node.diagnostic.is_some());
    }
    let specs = failed.steps.iter().find(|s| s.key == "writeSpecs").unwrap();
    assert_eq!(specs.status, ActionStepStatus::Skipped);
    assert!(specs.detail.as_deref().unwrap().contains("No Spec delta"));
    assert!(!plan.join("specs").exists());
    assert_eq!(
        failed
            .steps
            .iter()
            .find(|s| s.key == "writeTasks")
            .unwrap()
            .status,
        ActionStepStatus::Pending
    );
    std::fs::remove_dir(plan.join("design.md")).unwrap();
    controller
        .reactivate_owned_definition_execution(
            &action.project_id,
            action.id.as_str(),
            &action_continuation(&controller, &action),
        )
        .unwrap();
    writer(&steps, dir.path(), &[]).unwrap();
    let resumed = read(&controller, &action);
    assert_eq!(resumed.id, action.id);
    assert_eq!(
        resumed
            .steps
            .iter()
            .find(|s| s.key == "writeDocuments")
            .unwrap()
            .status,
        ActionStepStatus::Completed
    );
}

#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "Test-only exact historical and unknown producer fixtures exercise production admission without exposing an arbitrary receipt writer"
)]
fn exact_legacy_plan_resumes_original_execution_and_unknown_plan_is_preserved() {
    let (_dir, controller, action) = fixture();
    let old = controller
        .fixture_update_actions(
            &action.project_id,
            &ActionReadScope::Execution(action.id.clone()),
            |store| {
                let mut old = store.execution(&action.id).unwrap().clone();
                old.steps = sdable_core::action::definition_plan::LEGACY_ROOTS
                    .iter()
                    .map(|key| ActionStep {
                        key: (*key).into(),
                        ..Default::default()
                    })
                    .collect();
                store.put(old).map_err(ErrorInput::from)
            },
        )
        .unwrap();
    controller
        .run_definition_step(old.id.as_str(), "prepareWorkspace", || Ok(()), |_| {})
        .unwrap();
    let primary = ErrorScope::named("defineChangeFailed").message("scratch failed");
    controller
        .fail_owned_definition_execution(
            &old.project_id,
            old.id.as_str(),
            &action_continuation(&controller, &old),
            false,
            &primary,
        )
        .unwrap();
    controller
        .reactivate_owned_definition_execution(
            &old.project_id,
            old.id.as_str(),
            &action_continuation(&controller, &old),
        )
        .unwrap();
    assert_eq!(
        read(&controller, &action).steps[1].status,
        ActionStepStatus::Pending
    );
    controller
        .run_definition_step(
            old.id.as_str(),
            "prepareWorkspace",
            || {
                assert_eq!(
                    read(&controller, &action).steps[1].status,
                    ActionStepStatus::Active
                );
                Ok(())
            },
            |_| {},
        )
        .unwrap();
    controller
        .run_definition_step(old.id.as_str(), "createChange", || Ok(()), |_| {})
        .unwrap();
    let resumed = read(&controller, &action);
    assert!(sdable_core::action::definition_plan::is_legacy(
        &resumed.steps
    ));
    assert_eq!(resumed.id, old.id);
    assert_eq!(resumed.steps[1].status, ActionStepStatus::Completed);
    assert!(
        controller
            .fixture_update_actions(
                &action.project_id,
                &ActionReadScope::Execution(action.id.clone()),
                |store| {
                    let mut unknown = resumed.clone();
                    unknown.steps[2].key = "unknown".into();
                    store.put(unknown).map_err(ErrorInput::from)
                }
            )
            .is_err()
    );
    assert_eq!(read(&controller, &action), resumed);
}
