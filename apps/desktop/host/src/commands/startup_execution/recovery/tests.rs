#![cfg(test)]
use super::*;
use sdable_core::runtime::{
    AttemptServiceBinding, ChangeRuntimeSelection, RuntimeStore, ServiceRuntimeState,
};

#[test]
fn agent_step_only_pending_without_timestamps_is_unstarted() {
    let mut step = sdable_core::action::ActionStep {
        status: ActionStepStatus::Pending,
        ..Default::default()
    };
    assert!(agent_step_is_proven_unstarted(&step));
    step.started_at_ms = Some(1);
    assert!(!agent_step_is_proven_unstarted(&step));
    step.started_at_ms = None;
    for status in [
        ActionStepStatus::Active,
        ActionStepStatus::Failed,
        ActionStepStatus::Completed,
        ActionStepStatus::Skipped,
    ] {
        step.status = status;
        assert!(!agent_step_is_proven_unstarted(&step));
    }
}

#[test]
fn original_workspace_decision_uses_sqlite_receipt_and_git_identity_not_current_head() {
    use sdable_core::authority::{AttemptId, CommandId, CreateChangeInput};
    use sdable_core::authority_storage::AuthorityRepository;
    let directory = tempfile::tempdir().unwrap();
    let source = directory.path().join("source");
    std::fs::create_dir(&source).unwrap();
    let git = |path: &std::path::Path, args: &[&str]| {
        let output = std::process::Command::new("git")
            .current_dir(path)
            .args(args)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8(output.stdout).unwrap().trim().to_owned()
    };
    git(&source, &["init"]);
    git(
        &source,
        &[
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.invalid",
            "commit",
            "--allow-empty",
            "-m",
            "initial",
        ],
    );
    let head = git(&source, &["rev-parse", "HEAD"]);
    let project = ProjectId::from("project:recovery".to_string());
    let mut repo =
        AuthorityRepository::create_project(&directory.path().join("project.sqlite3"), &project)
            .unwrap();
    let draft = repo
        .create_change(
            &project,
            CommandId::from("create".to_string()),
            CreateChangeInput {
                title: "recovery".into(),
                description: "recovery".into(),
                destination_ref: Some("main".into()),
                ..Default::default()
            },
        )
        .unwrap();
    let workspace_id = draft.workspace.id.clone().unwrap();
    let git_owner = crate::git::test_session();
    let workspace = git_owner
        .ensure_workspace_at_commit(&source, workspace_id.as_str(), &head, None)
        .unwrap();
    let attempt_id = AttemptId::from("attempt:original".to_string());
    let command = CommandId::from("original:start".to_string());
    let running = repo
        .update_change(
            &project,
            &draft.id,
            std::slice::from_ref(&command),
            &[],
            |store| {
                store
                    .begin_running_with_basis(
                        &project,
                        &draft.id,
                        command.clone(),
                        draft.revision,
                        attempt_id.clone(),
                        workspace_id.clone(),
                        "main".into(),
                        head.clone(),
                        "semantic".into(),
                        vec![],
                    )
                    .map_err(Into::into)
            },
        )
        .unwrap();
    let receipt = repo
        .definition_revision_result(&project, &running.id, &command)
        .unwrap()
        .unwrap();
    assert_eq!(receipt, running);
    let attempt = repo.attempt(&attempt_id).unwrap().unwrap();
    let observed = git_owner
        .verify_workspace(&source, workspace_id.as_str())
        .unwrap();
    assert!(matches_original_workspace_basis(
        &receipt,
        Some(&attempt),
        &observed,
        Some(&head)
    ));
    git(
        &workspace.path,
        &[
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.invalid",
            "commit",
            "--allow-empty",
            "-m",
            "prepared",
        ],
    );
    let prepared = git_owner
        .verify_workspace(&source, workspace_id.as_str())
        .unwrap();
    assert_ne!(prepared.head, observed.head);
    assert!(matches_original_workspace_basis(
        &receipt,
        Some(&attempt),
        &prepared,
        Some(&head)
    ));
    assert!(!matches_original_workspace_basis(
        &receipt,
        Some(&attempt),
        &prepared,
        Some("different")
    ));
    let mut wrong_attempt = attempt;
    wrong_attempt.target_ref = "other".into();
    assert!(!matches_original_workspace_basis(
        &receipt,
        Some(&wrong_attempt),
        &prepared,
        Some(&head)
    ));
}

#[test]
fn service_observation_matching_rejects_changed_generation_or_state() {
    let service = crate::preview_provider::tests::service();
    let selection = ChangeRuntimeSelection {
        project_id: "p".to_string().into(),
        change_id: "c".to_string().into(),
        inherit_project_defaults: false,
        selected_service_ids: vec![service.id.clone()],
        revision: 1,
        updated_at_ms: 1,
    };
    let mut store = RuntimeStore::default();
    let basis = store
        .adopt_runtime_basis(
            &selection,
            "attempt".to_string().into(),
            vec![service.clone()],
            Some("node".into()),
            1,
        )
        .unwrap();
    let mut observed = AttemptServiceBinding::new(&basis, &service, "/tmp/workspace".into());
    observed.state = ServiceRuntimeState::Ready;
    observed.orchestration_directory = Some("/tmp/generation-one".into());
    let original = observed.clone();
    assert!(matches_observed_service(
        &basis,
        &service.id,
        &original,
        &observed
    ));
    observed.runtime_instance_name.push_str("-other");
    assert!(!matches_observed_service(
        &basis,
        &service.id,
        &original,
        &observed
    ));
    observed = original.clone();
    observed.orchestration_directory = Some("/tmp/generation-two".into());
    assert!(!matches_observed_service(
        &basis,
        &service.id,
        &original,
        &observed
    ));
    observed = original.clone();
    observed.worktree_path = "/tmp/other".into();
    assert!(!matches_observed_service(
        &basis,
        &service.id,
        &original,
        &observed
    ));
    observed = original.clone();
    observed.state = ServiceRuntimeState::Unknown;
    assert!(!matches_observed_service(
        &basis,
        &service.id,
        &original,
        &observed
    ));
}

#[test]
fn supervisor_continuation_requires_pristine_steps_and_original_bindings() {
    let service = crate::preview_provider::tests::service();
    let selection = ChangeRuntimeSelection {
        project_id: "p".to_string().into(),
        change_id: "c".to_string().into(),
        inherit_project_defaults: false,
        selected_service_ids: vec![service.id.clone()],
        revision: 1,
        updated_at_ms: 1,
    };
    let mut store = RuntimeStore::default();
    let basis = store
        .adopt_runtime_basis(
            &selection,
            "attempt".to_string().into(),
            vec![service.clone()],
            Some("node".into()),
            1,
        )
        .unwrap();
    let workspace = std::path::Path::new("/tmp/workspace");
    let bindings = store.begin_runtime_services(&basis, workspace).unwrap();
    let mut steps = sdable_core::action::startup::plan(&[service]).unwrap();
    let expected = steps
        .iter()
        .filter(|s| s.key.starts_with("service:"))
        .map(|s| s.key.clone())
        .collect();
    assert!(supervisor_steps_unstarted(
        ActionKey::ApproveAndRun,
        &steps,
        &expected
    ));
    assert!(!supervisor_steps_unstarted(
        ActionKey::ResumeChange,
        &steps,
        &expected
    ));
    assert!(bindings_are_unstarted(&basis, &bindings, workspace));
    steps
        .iter_mut()
        .find(|s| s.key == "runtimeRecovery")
        .unwrap()
        .status = ActionStepStatus::Completed;
    assert!(!supervisor_steps_unstarted(
        ActionKey::ApproveAndRun,
        &steps,
        &expected
    ));
    steps
        .iter_mut()
        .find(|s| s.key == "runtimeRecovery")
        .unwrap()
        .status = ActionStepStatus::Failed;
    assert!(!supervisor_steps_unstarted(
        ActionKey::ApproveAndRun,
        &steps,
        &expected
    ));
    steps
        .iter_mut()
        .find(|s| s.key == "runtimeRecovery")
        .unwrap()
        .status = ActionStepStatus::Pending;
    steps
        .iter_mut()
        .find(|s| s.key == "tiltStartup")
        .unwrap()
        .started_at_ms = Some(1);
    assert!(!supervisor_steps_unstarted(
        ActionKey::ApproveAndRun,
        &steps,
        &expected
    ));
    let mut changed = bindings;
    changed[0].orchestration_directory = Some("/tmp/unknown".into());
    assert!(!bindings_are_unstarted(&basis, &changed, workspace));
}
