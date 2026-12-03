#![cfg(test)]
use super::super::acceptance_preflight::tests::QualificationFixture;
use super::*;
use std::{fs, path::Path, process::Command};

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

fn commit(path: &Path, content: &str) {
    fs::write(path.join("operation.txt"), content).unwrap();
    git(path, &["add", "operation.txt"]);
    git(
        path,
        &[
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.test",
            "commit",
            "-m",
            "operation",
        ],
    );
}

#[test]
fn execution_workspace_keeps_rebase_while_material_workspace_rejects_it() {
    let fixture = QualificationFixture::new();
    let change = fixture
        .controller
        .authority
        .read_owned(&fixture.project, |authority| {
            authority
                .change(&fixture.project, &fixture.change)
                .map_err(ErrorInput::from)
        })
        .unwrap();
    let workspace =
        verified_change_workspace(&crate::git::test_session(), &fixture.source, &change).unwrap();
    commit(&workspace.path, "candidate\n");
    commit(&fixture.source, "destination\n");
    let destination = crate::git::test_session()
        .resolve_ref(&fixture.source, "HEAD")
        .unwrap();
    assert!(matches!(
        crate::git::test_session()
            .synchronize_managed_worktree(&workspace.path, &destination)
            .unwrap(),
        crate::git::ManagedWorktreeSynchronization::Precondition(precondition)
            if precondition.data.kind == crate::git::GitPreconditionKind::WorkspaceConflict
    ));
    let working =
        verified_change_execution_workspace(&crate::git::test_session(), &fixture.source, &change)
            .unwrap();
    assert_eq!(working.path, workspace.path);
    assert_eq!(
        change_execution_directory(&crate::git::test_session(), &fixture.source, &change).unwrap(),
        workspace.path
    );
    assert!(
        crate::git::test_session()
            .workspace_resources(&working.path)
            .unwrap()
            .is_some()
    );
    let rejected = verified_change_workspace(&crate::git::test_session(), &fixture.source, &change)
        .unwrap_err();
    assert!(matches!(
        rejected
            .find_source::<crate::git::GitMaterialError>()
            .map(|error| error.root_failure()),
        Some(crate::git::GitMaterialError::WorkspaceOperationInProgress(
            _
        ))
    ));
    git(&working.path, &["rebase", "--abort"]);
    assert_eq!(
        verified_change_workspace(&crate::git::test_session(), &fixture.source, &change)
            .unwrap()
            .path,
        working.path
    );
}

#[expect(
    clippy::disallowed_methods,
    reason = "The synchronous fixture root awaits a real async consumer of the production Workspace adapter."
)]
fn execution_workspace_from_async(
    source: &Path,
    change: &ChangeRecord,
) -> Result<crate::git::VerifiedWorkspace, ErrorInput> {
    let source = source.to_path_buf();
    let change = change.clone();
    let git = crate::git::test_git();
    tauri::async_runtime::block_on(async move {
        tauri::async_runtime::spawn(async move {
            verified_change_execution_workspace_async(git, source, change).await
        })
        .await
        .unwrap()
    })
}

#[test]
fn async_execution_workspace_preserves_normal_and_paused_rebase_material() {
    let fixture = QualificationFixture::new();
    let change = fixture
        .controller
        .authority
        .read_owned(&fixture.project, |authority| {
            authority
                .change(&fixture.project, &fixture.change)
                .map_err(ErrorInput::from)
        })
        .unwrap();
    let workspace = execution_workspace_from_async(&fixture.source, &change).unwrap();
    assert_eq!(
        workspace.head,
        Some(
            crate::git::test_session()
                .resolve_ref_or_unborn(&workspace.path, "HEAD")
                .unwrap()
        )
    );
    commit(&workspace.path, "candidate\n");
    commit(&fixture.source, "destination\n");
    let session = crate::git::test_session();
    let destination = session.resolve_ref(&fixture.source, "HEAD").unwrap();
    assert!(matches!(
        session
            .synchronize_managed_worktree(&workspace.path, &destination)
            .unwrap(),
        crate::git::ManagedWorktreeSynchronization::Precondition(precondition)
            if precondition.data.kind == crate::git::GitPreconditionKind::WorkspaceConflict
    ));
    let before = session.read_material(&workspace.path).unwrap();
    assert!(!before.conflicts.is_empty());
    let working = execution_workspace_from_async(&fixture.source, &change).unwrap();
    let after = session.read_material(&workspace.path).unwrap();
    assert_eq!(working.path, workspace.path);
    assert_eq!(working.common_dir, workspace.common_dir);
    assert_eq!(after.head, before.head);
    assert_eq!(after.index, before.index);
    assert_eq!(after.operation_reference, before.operation_reference);
    assert_eq!(after.conflicts, before.conflicts);
    assert_eq!(after.reference, before.reference);
    git(&workspace.path, &["rebase", "--abort"]);
    assert_eq!(
        execution_workspace_from_async(&fixture.source, &change)
            .unwrap()
            .path,
        workspace.path
    );
}

#[test]
fn async_execution_workspace_keeps_typed_failure_and_allows_explicit_retry() {
    use sdable_core::error::{ErrorScope, ScopedError};
    let fixture = QualificationFixture::new();
    let change = fixture
        .controller
        .authority
        .read_owned(&fixture.project, |authority| {
            authority
                .change(&fixture.project, &fixture.change)
                .map_err(ErrorInput::from)
        })
        .unwrap();
    let workspace = execution_workspace_from_async(&fixture.source, &change).unwrap();
    let metadata = workspace.path.join(".git");
    let original = fs::read(&metadata).unwrap();
    fs::write(&metadata, "unknown material\n").unwrap();
    let result = execution_workspace_from_async(&fixture.source, &change);
    fs::write(&metadata, &original).unwrap();
    let failure = result.unwrap_err();
    let source = failure
        .find_source::<ScopedError>()
        .expect("Git producer retains its typed error");
    let identity = source.error_id().unwrap().to_owned();
    let code = source.code;
    let diagnostic = source.technical_detail.clone();
    let projected = ErrorScope::named("resume_change_execution").capture(failure);
    assert_eq!(projected.error_id(), Some(identity.as_str()));
    assert_eq!(projected.code, code);
    assert_eq!(projected.technical_detail, diagnostic);
    assert_eq!(
        projected.diagnostic_data()["scopes"]
            .as_array()
            .unwrap()
            .last()
            .unwrap()["scenario"],
        "resume_change_execution"
    );
    let retried = execution_workspace_from_async(&fixture.source, &change).unwrap();
    assert_eq!(retried.path, workspace.path);
    assert_eq!(retried.head, workspace.head);
    assert_eq!(fs::read(metadata).unwrap(), original);
}
