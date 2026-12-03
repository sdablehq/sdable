#![cfg(test)]
use super::*;
use crate::control_plane::change::ActionReadScope;
use sdable_core::{
    action::{ActionDefinition, ActionExecutionId, ActionStore},
    authority::AuthorityStore,
};

struct Fixture {
    _root: tempfile::TempDir,
    source: std::path::PathBuf,
    git: crate::git::GitSession,
    controller: crate::control_plane::change::ChangeController,
    project: ProjectId,
    change: sdable_core::authority::ChangeRecord,
    original: ActionExecution,
    commit: String,
}

fn git_command(path: &std::path::Path, args: &[&str]) {
    let output = std::process::Command::new("git")
        .arg("-C")
        .arg(path)
        .args(args)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

impl Fixture {
    fn new(unknown: bool) -> Self {
        let root = tempfile::tempdir().unwrap();
        let source = root.path().join("source");
        std::fs::create_dir(&source).unwrap();
        git_command(&source, &["init", "-b", "main"]);
        git_command(
            &source,
            &[
                "-c",
                "user.name=Test",
                "-c",
                "user.email=test@example.test",
                "commit",
                "--allow-empty",
                "-m",
                "base",
            ],
        );
        let git = crate::commands::definition_materials::test_git();
        let commit = git.resolve_ref(&source, "HEAD").unwrap();
        let project = ProjectId::from("project:startup-compensation".to_owned());
        let mut authority = AuthorityStore::default();
        let change = authority
            .create_change_with_description(
                &project,
                CommandId::from("create".to_owned()),
                "Draft".into(),
                "Original".into(),
                vec![],
                vec![],
                vec![],
                Some("main".into()),
            )
            .unwrap();
        let controller =
            crate::control_plane::change::make_controller(authority, root.path().join("authority"));
        let definition = ActionDefinition::registered(ActionKey::ApproveAndRun);
        let mut steps = sdable_core::action::startup::plan(&[]).unwrap();
        steps[0].status = ActionStepStatus::Failed;
        steps[0].started_at_ms = Some(11);
        steps[0].finished_at_ms = Some(12);
        steps[0].detail = Some("preflight failure".into());
        steps[0].diagnostic = Some(serde_json::json!({"message":"original failure"}));
        if unknown {
            steps[1].status = ActionStepStatus::Failed;
        }
        let action = ActionExecution {
            id: ActionExecutionId::from("action:original".to_owned()),
            project_id: project.clone(),
            change_id: Some(change.id.clone()),
            attempt_id: None,
            session_id: None,
            domain: definition.domain,
            actor: ActionActor::Human,
            kind: ActionKey::ApproveAndRun,
            title: definition.title.into(),
            presentation: definition.presentation,
            status: ActionStatus::Failed,
            started_at_ms: 10,
            updated_at_ms: 12,
            deadline_at_ms: 1000,
            objective: None,
            trigger: None,
            supersedes_execution_id: None,
            material_basis: None,
            configuration_basis: None,
            result_reason: Some("preflight failed".into()),
            result_source_turn_id: None,
            source_command_id: Some("original".into()),
            confirmation_basis: None,
            steps,
            outputs: vec![],
            blocker: Some("original failure".into()),
            next_action: None,
            error_code: Some(sdable_core::action::ErrorCode::new(90003)),
            recoverable: true,
            result_summary: Some(
                serde_json::json!({"startupRequest":{"expectedRevision":change.revision,"expectedCommit":commit},"diagnostic":"original"}),
            ),
            projection_revision: None,
            revision: 0,
        };
        let original = controller
            .update_actions(
                &project,
                &ActionReadScope::Change(change.id.clone()),
                |actions: &mut ActionStore| actions.put(action).map_err(ErrorInput::from),
            )
            .unwrap();
        Self {
            _root: root,
            source,
            git,
            controller,
            project,
            change,
            original,
            commit,
        }
    }
    fn run(&self) -> Result<bool, ErrorInput> {
        settle_compensated_draft(
            &self.controller,
            &self.git,
            &self.source,
            &self.project,
            &self.change.id,
            &self.original,
        )
    }
    fn saved(&self) -> ActionExecution {
        self.controller
            .project_actions(&self.project)
            .unwrap()
            .execution(&self.original.id)
            .unwrap()
            .clone()
    }
}

#[test]
fn compensated_draft_settles_original_and_allows_new_plan() {
    let f = Fixture::new(false);
    assert!(f.run().unwrap());
    let saved = f.saved();
    assert_eq!(saved.status, ActionStatus::Cancelled);
    assert!(!saved.recoverable);
    assert_eq!(saved.steps[0], f.original.steps[0]);
    assert_eq!(saved.error_code, f.original.error_code);
    assert_eq!(saved.blocker, f.original.blocker);
    assert_eq!(saved.result_summary, f.original.result_summary);
    assert!(
        saved
            .steps
            .iter()
            .skip(1)
            .all(|step| step.status == ActionStepStatus::Skipped && step.started_at_ms.is_none())
    );
    assert!(
        sdable_core::action::startup::unfinished_plan(&[saved.clone()], &f.project, &f.change.id)
            .unwrap()
            .is_none()
    );
    let mut next = saved;
    next.id = ActionExecutionId::from("action:new".to_owned());
    next.source_command_id = Some("new-command".into());
    next.status = ActionStatus::Active;
    next.error_code = None;
    next.blocker = None;
    next.result_reason = None;
    next.steps = sdable_core::action::startup::plan(&[]).unwrap();
    let admitted = f
        .controller
        .update_actions(
            &f.project,
            &ActionReadScope::Change(f.change.id.clone()),
            |actions| actions.put(next).map_err(ErrorInput::from),
        )
        .unwrap();
    assert_eq!(admitted.source_command_id.as_deref(), Some("new-command"));
}

#[test]
fn unknown_or_stale_git_registration_preserves_original_action() {
    let unknown = Fixture::new(true);
    assert!(unknown.run().is_err());
    assert_eq!(unknown.saved(), unknown.original);
    let f = Fixture::new(false);
    let workspace = f
        .git
        .ensure_workspace_at_commit(
            &f.source,
            f.change.workspace.id.as_ref().unwrap().as_str(),
            &f.commit,
            None,
        )
        .unwrap();
    std::fs::remove_dir_all(&workspace.path).unwrap();
    assert!(f.run().is_err());
    assert_eq!(f.saved(), f.original);
    assert!(workspace.git_dir.exists());
    let branch_only = Fixture::new(false);
    let workspace = branch_only
        .git
        .ensure_workspace_at_commit(
            &branch_only.source,
            branch_only.change.workspace.id.as_ref().unwrap().as_str(),
            &branch_only.commit,
            None,
        )
        .unwrap();
    git_command(
        &branch_only.source,
        &["worktree", "remove", workspace.path.to_str().unwrap()],
    );
    assert!(!workspace.path.exists());
    assert!(
        branch_only
            .git
            .resolve_ref(
                &branch_only.source,
                &format!("refs/heads/{}", workspace.branch)
            )
            .is_ok()
    );
    assert!(branch_only.run().is_err());
    assert_eq!(branch_only.saved(), branch_only.original);
}

#[test]
fn compensated_running_settlement_preserves_action_identity() {
    let f = Fixture::new(false);
    let mut action = f.original.clone();
    let compensation = serde_json::json!({
        "kind": "agentTurnNotAdmitted",
        "turnId": "turn:original:session-turn",
        "attemptId": "attempt:original"
    });
    settle_compensated_action(&mut action, compensation, 42).unwrap();
    assert_eq!(action.id, f.original.id);
    assert_eq!(action.attempt_id, f.original.attempt_id);
    assert_eq!(action.session_id, f.original.session_id);
    assert_eq!(action.change_id, f.original.change_id);
    assert_eq!(action.status, ActionStatus::Cancelled);
    assert!(sdable_core::action::startup::is_safely_settled_compensated_startup(&action));
    assert!(
        sdable_core::action::startup::unfinished_plan(&[action], &f.project, &f.change.id)
            .unwrap()
            .is_none()
    );
}

#[test]
fn compensated_attempt_is_derived_from_command_and_current_binding() {
    let command = "start-command";
    let derived = compensated_attempt(ActionKey::ApproveAndRun, command, None).unwrap();
    assert_eq!(derived.as_str(), format!("attempt:{command}"));
    assert_eq!(
        compensated_attempt(ActionKey::ApproveAndRun, command, None),
        compensated_attempt(ActionKey::ApproveAndRun, command, None)
    );
    let bound = AttemptId::from("attempt:pre-bound".to_string());
    assert_eq!(
        compensated_attempt(ActionKey::ResumeChange, command, Some(&bound)).unwrap(),
        bound
    );
    assert!(compensated_attempt(ActionKey::ResumeChange, command, None).is_none());
    assert!(compensated_attempt(ActionKey::ImplementChange, command, Some(&bound)).is_none());
}
