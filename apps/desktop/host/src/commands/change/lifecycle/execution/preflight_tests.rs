#![cfg(test)]
use super::execution_preflight_for_runtime;
use crate::commands::definition_materials::test_git;
use crate::control_plane::behavior::BehaviorController;
use crate::git::VerifiedWorkspace;
use sdable_core::{
    ProjectId,
    authority::{
        AttemptId, CommandId, CreateChangeInput, ExecutionState, PreflightBlocker as B, WorkspaceId,
    },
    authority_storage::AuthorityRepository,
    change_runtime::ChangeRuntime,
    openspec::OpenSpecCatalog,
    principle::{PrincipleApplication, PrincipleRecord, basis_fingerprint},
    session::SessionStore,
};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

const SPEC: &str = "# Example\n\n### Requirement: Basis\n\nSystem SHALL preserve identity.\n\n#### Scenario: Resume\n\n- **WHEN** resumed\n- **THEN** retain basis\n";

fn git(path: &Path, args: &[&str]) {
    let output = Command::new("git")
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

struct Fixture {
    _root: tempfile::TempDir,
    source: PathBuf,
    workspace: VerifiedWorkspace,
    runtime: ChangeRuntime,
    behavior: BehaviorController,
    principles: Vec<PrincipleRecord>,
}

impl Fixture {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        let source = root.path().join("source");
        fs::create_dir(&source).unwrap();
        git(&source, &["init", "-b", "main"]);
        fs::create_dir_all(source.join("openspec/specs/example")).unwrap();
        fs::write(source.join("openspec/specs/example/spec.md"), SPEC).unwrap();
        git(&source, &["add", "."]);
        git(
            &source,
            &[
                "-c",
                "user.name=Test",
                "-c",
                "user.email=test@example.invalid",
                "commit",
                "-m",
                "basis",
            ],
        );
        let project = ProjectId::from("project:preflight".to_owned());
        let database = root.path().join("project.sqlite3");
        let mut repository = AuthorityRepository::create_project(&database, &project).unwrap();
        let draft = repository
            .create_change(
                &project,
                CommandId::from("create".to_owned()),
                CreateChangeInput {
                    title: "Resume".into(),
                    description: "Continue the confirmed goal".into(),
                    destination_ref: Some("main".into()),
                    ..Default::default()
                },
            )
            .unwrap();
        let global_path = root.path().join("global.sqlite3");
        let behavior = BehaviorController::new(
            crate::config_store::principle_fixture(&global_path),
            global_path,
            None,
        );
        behavior.register(&project, database).unwrap();
        let mut principles = Vec::new();
        for (scope, title) in [
            ("global", "Identity"),
            ("project", "Ownership"),
            ("global", "Recovery"),
        ] {
            principles.push(
                behavior
                    .create_principle(
                        &project,
                        scope,
                        PrincipleApplication::Base,
                        title.into(),
                        format!("Preserve {title}"),
                    )
                    .unwrap(),
            );
        }
        let head = test_git().resolve_ref(&source, "main").unwrap();
        let workspace = test_git()
            .ensure_workspace_at_commit(
                &source,
                draft.workspace.id.as_ref().unwrap().as_str(),
                &head,
                None,
            )
            .unwrap();
        let frozen = basis_fingerprint(
            &OpenSpecCatalog::read_baseline(&workspace.path)
                .unwrap()
                .physical_fingerprint(),
            &principles,
        );
        let running = repository
            .begin_running_with_basis(
                &project,
                &draft.id,
                CommandId::from("run".to_owned()),
                draft.revision,
                AttemptId::from("attempt:preflight".to_owned()),
                draft.workspace.id.unwrap(),
                "main".into(),
                head,
                frozen,
                principles.iter().map(|p| p.key.clone()).collect(),
            )
            .unwrap();
        let stopped = repository
            .stop_change(
                &project,
                &running.id,
                CommandId::from("stop".to_owned()),
                running.revision,
            )
            .unwrap();
        let (authority, work) = repository
            .read_change_fixture(&project, &stopped.id)
            .unwrap();
        let runtime = ChangeRuntime::build(
            stopped,
            &authority,
            &SessionStore::default(),
            &work.actions,
            &work.evidence,
            &work.candidates,
            &work.gates,
        );
        assert!(runtime.integrity.is_healthy());
        assert_eq!(runtime.change.execution_state, ExecutionState::Idle);
        Self {
            _root: root,
            source,
            workspace,
            runtime,
            behavior,
            principles,
        }
    }
    fn assert_eligible(&self) {
        let result =
            execution_preflight_for_runtime(&test_git(), &self.source, &self.runtime).unwrap();
        assert!(result.eligible, "{:?}", result.blockers);
        assert_eq!(
            result.worktree_path.as_deref(),
            self.workspace.path.to_str()
        );
    }
    fn current_fingerprint(&self) -> String {
        basis_fingerprint(
            &OpenSpecCatalog::read_baseline(&self.workspace.path)
                .unwrap()
                .physical_fingerprint(),
            &self
                .behavior
                .snapshot(&self.runtime.change.project_id)
                .unwrap()
                .applicable_to(&self.runtime.change.project_id),
        )
    }
}

#[test]
fn source_checkout_changes_do_not_enter_bound_execution_material() {
    let fixture = Fixture::new();
    let frozen = fixture.runtime.change.frozen_definition.clone();
    fs::write(
        fixture.source.join("openspec/specs/example/spec.md"),
        "uncommitted source content",
    )
    .unwrap();
    fixture.assert_eligible();
    assert_eq!(
        fs::read_to_string(
            fixture
                .workspace
                .path
                .join("openspec/specs/example/spec.md")
        )
        .unwrap(),
        SPEC
    );
    assert_eq!(fixture.runtime.change.frozen_definition, frozen);
}

#[test]
fn resume_admission_preserves_definition_with_current_spec_and_principle_differences() {
    let fixture = Fixture::new();
    let frozen = fixture.runtime.change.frozen_definition.clone().unwrap();
    let current = fixture
        .behavior
        .snapshot(&fixture.runtime.change.project_id)
        .unwrap()
        .applicable_to(&fixture.runtime.change.project_id);
    assert_ne!(
        current.iter().map(|p| &p.key).collect::<Vec<_>>(),
        fixture
            .principles
            .iter()
            .map(|p| &p.key)
            .collect::<Vec<_>>()
    );
    assert_ne!(fixture.current_fingerprint(), frozen.semantic_fingerprint);
    fixture.assert_eligible();
    let principle = &fixture.principles[0];
    let changed = fixture
        .behavior
        .update_principle(
            &fixture.runtime.change.project_id,
            &principle.key,
            principle.revision,
            "global",
            PrincipleApplication::Base,
            principle.title.clone(),
            "Changed current content".into(),
        )
        .unwrap();
    assert_ne!(changed.content, principle.content);
    assert!(changed.revision > principle.revision);
    fixture.assert_eligible();
    let revised = fixture
        .behavior
        .update_principle(
            &fixture.runtime.change.project_id,
            &changed.key,
            changed.revision,
            "global",
            PrincipleApplication::Base,
            changed.title.clone(),
            changed.content.clone(),
        )
        .unwrap();
    assert!(revised.revision > changed.revision);
    fixture.assert_eligible();
    fs::write(
        fixture
            .workspace
            .path
            .join("openspec/specs/example/spec.md"),
        SPEC.replace("preserve identity", "preserve current ownership"),
    )
    .unwrap();
    assert_ne!(fixture.current_fingerprint(), frozen.semantic_fingerprint);
    fixture.assert_eligible();
    assert_eq!(
        fixture.runtime.change.frozen_definition.as_ref(),
        Some(&frozen)
    );
    assert!(fixture.runtime.evidence.is_empty());
    assert!(fixture.runtime.candidates.is_empty());
}

#[test]
fn resume_preflight_preserves_owned_rebase_until_resolution() {
    let fixture = Fixture::new();
    for (path, content) in [
        (&fixture.workspace.path, "candidate\n"),
        (&fixture.source, "destination\n"),
    ] {
        fs::write(path.join("operation.txt"), content).unwrap();
        git(path, &["add", "operation.txt"]);
        git(
            path,
            &[
                "-c",
                "user.name=Test",
                "-c",
                "user.email=test@example.invalid",
                "commit",
                "-m",
                "operation",
            ],
        );
    }
    let session = test_git();
    let destination = session.resolve_ref(&fixture.source, "HEAD").unwrap();
    assert!(matches!(
        session
            .synchronize_managed_worktree(&fixture.workspace.path, &destination)
            .unwrap(),
        crate::git::ManagedWorktreeSynchronization::Precondition(precondition)
            if precondition.data.kind == crate::git::GitPreconditionKind::WorkspaceConflict
    ));
    let before = session.observe(&fixture.workspace.path).unwrap();
    let operation = session
        .observe_worktree_operation(&fixture.workspace.path)
        .unwrap();
    fixture.assert_eligible();
    let after = session.observe(&fixture.workspace.path).unwrap();
    assert_eq!(after.head, before.head);
    assert_eq!(after.conflicts, before.conflicts);
    assert_eq!(
        session
            .observe_worktree_operation(&fixture.workspace.path)
            .unwrap(),
        operation
    );
    assert!(matches!(
        session
            .verify_workspace(&fixture.source, &fixture.workspace.id)
            .unwrap_err()
            .root_failure(),
        crate::git::GitMaterialError::WorkspaceOperationInProgress(_)
    ));

    fs::write(fixture.workspace.path.join("operation.txt"), "resolved\n").unwrap();
    git(&fixture.workspace.path, &["add", "operation.txt"]);
    git(
        &fixture.workspace.path,
        &[
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.invalid",
            "-c",
            "core.editor=true",
            "rebase",
            "--continue",
        ],
    );
    fixture.assert_eligible();
    session
        .verify_workspace(&fixture.source, &fixture.workspace.id)
        .unwrap();
}

#[test]
fn required_definition_attempt_and_workspace_identity_still_block() {
    let mut fixture = Fixture::new();
    fixture.assert_eligible();
    let frozen = fixture.runtime.change.frozen_definition.take();
    assert!(
        execution_preflight_for_runtime(&test_git(), &fixture.source, &fixture.runtime)
            .unwrap()
            .blockers
            .contains(&B::NotFrozen)
    );
    fixture.runtime.change.frozen_definition = frozen;
    let attempt = fixture.runtime.attempt.take();
    assert!(
        execution_preflight_for_runtime(&test_git(), &fixture.source, &fixture.runtime)
            .unwrap()
            .blockers
            .contains(&B::NoAttempt)
    );
    fixture.runtime.attempt = attempt;
    fixture.runtime.attempt.as_mut().unwrap().workspace_id =
        Some(WorkspaceId::from("workspace:other".to_owned()));
    assert!(
        execution_preflight_for_runtime(&test_git(), &fixture.source, &fixture.runtime)
            .unwrap()
            .blockers
            .contains(&B::WorktreeMissing)
    );
    fixture.runtime.attempt.as_mut().unwrap().workspace_id =
        fixture.runtime.change.workspace.id.clone();
    fs::remove_file(fixture.workspace.path.join(".git")).unwrap();
    let error = execution_preflight_for_runtime(&test_git(), &fixture.source, &fixture.runtime)
        .unwrap_err();
    assert!(matches!(
        error
            .find_source::<crate::git::GitMaterialError>()
            .map(|error| error.root_failure()),
        Some(crate::git::GitMaterialError::WorkspaceIdentityMismatch(_))
    ));
    let original = error
        .find_source::<sdable_core::error::ScopedError>()
        .unwrap()
        .clone();
    let failure = super::startup_execution::StartupFailure::from(error).0;
    assert_eq!(failure.error_id(), original.error_id());
    assert_eq!(failure.code, original.code);
    assert_eq!(failure.technical_detail, original.technical_detail);
}

#[test]
fn absent_workspace_remains_a_missing_preflight_blocker() {
    let fixture = Fixture::new();
    fs::remove_dir_all(&fixture.workspace.path).unwrap();
    let preflight =
        execution_preflight_for_runtime(&test_git(), &fixture.source, &fixture.runtime).unwrap();
    assert_eq!(preflight.blockers, vec![B::WorktreeMissing]);
    assert!(preflight.worktree_path.is_none());
}

#[test]
fn initial_start_retains_destination_check_while_resume_uses_bound_workspace() {
    let mut fixture = Fixture::new();
    git(
        &fixture.source,
        &[
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.invalid",
            "commit",
            "--allow-empty",
            "-m",
            "advance",
        ],
    );
    fixture.assert_eligible();
    fixture.runtime.change.execution_state = ExecutionState::Active;
    fixture.assert_eligible();
    fixture.runtime.change.stage = sdable_core::authority::Stage::Draft;
    assert!(
        execution_preflight_for_runtime(&test_git(), &fixture.source, &fixture.runtime)
            .unwrap()
            .blockers
            .contains(&B::DestinationAdvanced)
    );

    fixture
        .runtime
        .change
        .frozen_definition
        .as_mut()
        .unwrap()
        .destination_ref = "missing-destination".into();
    let error = execution_preflight_for_runtime(&test_git(), &fixture.source, &fixture.runtime)
        .unwrap_err();
    assert!(
        error
            .find_source::<crate::git::GitMaterialError>()
            .is_some()
    );
}

#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "The synchronous fixture root awaits the original preflight owner on the admitted material worker from a real async task."
)]
fn async_material_worker_runs_original_execution_preflight() {
    let fixture = Fixture::new();
    let source = fixture.source.clone();
    let runtime = fixture.runtime.clone();
    let result = tauri::async_runtime::block_on(async move {
        tauri::async_runtime::spawn(async move {
            crate::control_plane::blocking::run("Execution qualification", move || {
                execution_preflight_for_runtime(&test_git(), &source, &runtime)
            })
            .await
        })
        .await
        .unwrap()
    })
    .unwrap();
    assert!(result.eligible, "{:?}", result.blockers);
    assert_eq!(
        result.worktree_path.as_deref(),
        fixture.workspace.path.to_str()
    );
    assert_eq!(result.attempt_id, fixture.runtime.change.attempt_id);
    assert_eq!(result.revision, fixture.runtime.change.revision);
}
