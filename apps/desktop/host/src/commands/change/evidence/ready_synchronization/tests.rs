#![cfg(test)]
use super::*;
use crate::commands::ready_request::test_support::ReadyFixture;
use sdable_core::action::ready_request::ReadyRequestStatus;
use sdable_core::error::ErrorScope;
use std::process::Command;
pub(super) fn git(path: &Path, args: &[&str]) -> String {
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
    String::from_utf8(output.stdout).unwrap().trim().to_owned()
}
#[test]
fn material_change_is_a_continue_result_and_handling_failure_keeps_its_identity() {
    let changed = crate::git::GitMaterialError::check_material_basis(
        "old", "new", "Working material changed",
    ).unwrap_err();
    let result = material_change_or_fault(ErrorInput::source(changed.clone())).unwrap();
    assert_eq!(result["status"], "continue");
    assert_eq!(result["reason"], "basisChanged");
    assert!(result.get("errorId").is_none());

    let handling = ErrorScope::named("gitOperationFailed").message("cleanup failed");
    let handling_id = handling.error_id().unwrap().to_owned();
    let error = ErrorInput::combined(
        "Git material observation and cleanup",
        vec![ErrorInput::source(changed), handling.into()],
    );
    let error = material_change_or_fault(error).unwrap_err();
    let diagnostic = ErrorScope::named("gitOperationFailed").capture(error).diagnostic_data();
    assert_eq!(diagnostic["handlingErrors"][0]["data"]["errorId"], handling_id);
}

#[test]
fn ready_preflight_synchronizes_or_reports_conflict() {
    for conflict in [false, true] {
        let fixture = tempfile::tempdir().unwrap();
        let source = fixture.path().join("repo");
        std::fs::create_dir(&source).unwrap();
        git(&source, &["init", "-b", "main"]);
        git(&source, &["config", "user.name", "Fixture"]);
        git(&source, &["config", "user.email", "fixture@example.test"]);
        std::fs::write(source.join("base"), "original\n").unwrap();
        git(&source, &["add", "."]);
        git(&source, &["commit", "-m", "base"]);
        let work = fixture.path().join("workspace");
        git(
            &source,
            &["worktree", "add", "-b", "work", work.to_str().unwrap()],
        );
        std::fs::write(
            work.join(if conflict { "base" } else { "work" }),
            "workspace\n",
        )
        .unwrap();
        git(&work, &["add", "."]);
        git(&work, &["commit", "-m", "workspace"]);
        std::fs::write(
            source.join(if conflict { "base" } else { "destination" }),
            "destination\n",
        )
        .unwrap();
        git(&source, &["add", "."]);
        git(&source, &["commit", "-m", "destination"]);
        let target = git(&source, &["rev-parse", "HEAD"]);
        let owner = crate::git::Git::new(crate::control_plane::process::command_executor());
        let native = owner.session();
        let resources = native.workspace_resources(&work).unwrap().unwrap();
        let material = native.read_material(&work).unwrap();
        let workspace = crate::git::VerifiedWorkspace {
            id: "fixture".into(),
            path: resources.workspace.clone(),
            common_dir: resources.common_dir.clone(),
            git_dir: resources.git_dir,
            branch: "work".into(),
            head: material.head,
        };
        let basis = native.synchronization_basis(&workspace, &target).unwrap();
        let outcome = native
            .with_workspace_write(
                &resources.workspace,
                crate::git::ReceiptOwner {
                    project_id: ProjectId::from("ready-preflight".to_owned()),
                    command_id: "preflight-sync".into(),
                },
                |operation| Ok(operation.synchronize_workspace(&basis)),
            )
            .unwrap();
        let result = synchronization_result(outcome).unwrap();
        assert_eq!(result["status"], "continue");
        assert_eq!(
            result["reason"],
            if conflict {
                "workspaceConflict"
            } else {
                "destinationAdvanced"
            }
        );
        if conflict {
            assert_eq!(result["kind"], "workspaceConflict");
            assert!(result.get("conflictingPaths").is_none());
            assert_eq!(result["conflicts"], serde_json::json!(["base"]));
            assert_eq!(result["conflictCount"], 1);
            assert!(
                result.get("failure").is_none(),
                "a conflict precondition carries no fault identity"
            );
            assert!(!native.read_material(&work).unwrap().conflicts.is_empty());
        } else {
            assert!(
                native
                    .candidate_contains_destination(
                        &work,
                        &target,
                        native.read_material(&work).unwrap().head.as_deref()
                    )
                    .unwrap()
            );
        }
    }
}

#[test]
fn ready_preflight_reports_untracked_workspace_material_as_continue() {
    let fixture = tempfile::tempdir().unwrap();
    let source = fixture.path().join("dirty-repo");
    std::fs::create_dir(&source).unwrap();
    git(&source, &["init", "-b", "main"]);
    git(&source, &["config", "user.name", "Fixture"]);
    git(&source, &["config", "user.email", "fixture@example.test"]);
    std::fs::write(source.join("base"), "original\n").unwrap();
    git(&source, &["add", "."]);
    git(&source, &["commit", "-m", "base"]);
    let work = fixture.path().join("dirty-workspace");
    git(
        &source,
        &["worktree", "add", "-b", "work", work.to_str().unwrap()],
    );
    let material_paths: Vec<String> = (0..6)
        .map(|index| format!("openspec/changes/dirty-{index}/proposal.md"))
        .collect();
    for path in &material_paths {
        let full = work.join(path);
        std::fs::create_dir_all(full.parent().unwrap()).unwrap();
        std::fs::write(full, "material\n").unwrap();
    }
    std::fs::write(source.join("destination"), "destination\n").unwrap();
    git(&source, &["add", "."]);
    git(&source, &["commit", "-m", "destination"]);
    let target = git(&source, &["rev-parse", "HEAD"]);
    let workspace_head = git(&work, &["rev-parse", "HEAD"]);
    let owner = crate::git::Git::new(crate::control_plane::process::command_executor());
    let native = owner.session();
    let resources = native.workspace_resources(&work).unwrap().unwrap();
    let material = native.read_material(&work).unwrap();
    let workspace = crate::git::VerifiedWorkspace {
        id: "fixture".into(),
        path: resources.workspace.clone(),
        common_dir: resources.common_dir.clone(),
        git_dir: resources.git_dir,
        branch: "work".into(),
        head: material.head,
    };
    let basis = native.synchronization_basis(&workspace, &target).unwrap();
    let outcome = native
        .with_workspace_write(
            &resources.workspace,
            crate::git::ReceiptOwner {
                project_id: ProjectId::from("ready-preflight".to_owned()),
                command_id: "preflight-dirty".into(),
            },
            |operation| Ok(operation.synchronize_workspace(&basis)),
        )
        .unwrap();
    let result = synchronization_result(outcome).unwrap();
    assert_eq!(result["status"], "continue");
    assert_eq!(result["reason"], "workspaceDirty");
    assert_eq!(result["kind"], "workspaceDirty");
    assert_eq!(result["trackedCount"], 0);
    assert_eq!(result["untrackedCount"], 6);
    assert_eq!(result["conflictCount"], 0);
    assert_eq!(result["untracked"], serde_json::json!(material_paths));
    assert!(result["observedAtMs"].as_u64().unwrap() > 0);
    assert!(
        result["observationBasis"]
            .as_str()
            .unwrap()
            .contains("git status")
    );
    assert!(result.get("failure").is_none());
    assert_eq!(git(&work, &["rev-parse", "HEAD"]), workspace_head);
    let status = git(
        &work,
        &["status", "--porcelain=v2", "--untracked-files=all"],
    );
    assert_eq!(
        status.lines().filter(|line| line.starts_with("? ")).count(),
        6,
        "the observation must not stage, commit, clean or reset material"
    );
    for path in &material_paths {
        assert!(work.join(path).exists(), "{path} must be preserved");
    }
}

#[test]
fn ready_sync_keeps_git_environment_failure_on_the_fault_channel() {
    let failure = synchronization_result(Err(crate::git::GitMaterialError::ReadFailed(
        "Git is unavailable".into(),
    )))
    .unwrap_err();
    assert!(!failure.is_rejection());
}

#[test]
fn ready_sync_maps_git_request_violation_to_an_ordinary_refusal() {
    let failure = synchronization_result(Err(
        crate::git::GitMaterialError::WorkspaceIdentityMismatch("another workspace".into()),
    ))
    .unwrap_err();
    assert!(failure.is_rejection());
}

struct FailDiagnosticAfterRebase {
    native: Arc<dyn sdable_core::command_execution::CommandExecutor>,
    secondary: ErrorInput,
    failed_rebase: std::sync::atomic::AtomicBool,
    readbacks: std::sync::atomic::AtomicUsize,
    native_diagnostic: std::sync::Mutex<Option<String>>,
}
impl sdable_core::command_execution::CommandExecutor for FailDiagnosticAfterRebase {
    fn output(
        &self,
        command: Command,
        input: Option<Vec<u8>>,
        timeout: std::time::Duration,
        lease: Box<dyn Send>,
    ) -> Result<std::process::Output, ErrorInput> {
        use std::sync::atomic::Ordering;
        if self.failed_rebase.load(Ordering::Acquire) {
            self.readbacks.fetch_add(1, Ordering::Relaxed);
            return Err(self.secondary.clone());
        }
        let rebase = command.get_args().any(|arg| arg == "rebase");
        let output = self.native.output(command, input, timeout, lease)?;
        if rebase && output.status.code() == Some(1) {
            *self.native_diagnostic.lock().unwrap() = Some(
                String::from_utf8(output.stderr.clone())
                    .unwrap()
                    .trim()
                    .to_owned(),
            );
            self.failed_rebase.store(true, Ordering::Release);
        }
        Ok(output)
    }
}

fn assert_failed_rebase_diagnostic_reaches_original_ready(scoped_secondary: bool) {
    use std::{sync::atomic::Ordering, time::Duration};
    let fixture = ReadyFixture::new();
    let source = fixture.path.parent().unwrap().join("diagnostic-repo");
    std::fs::create_dir(&source).unwrap();
    git(&source, &["init", "-b", "main"]);
    git(&source, &["config", "user.name", "Fixture"]);
    git(&source, &["config", "user.email", "fixture@example.test"]);
    std::fs::write(source.join("content"), "original\n").unwrap();
    git(&source, &["add", "."]);
    git(&source, &["commit", "-m", "base"]);
    let work = fixture.path.parent().unwrap().join("diagnostic-workspace");
    git(
        &source,
        &["worktree", "add", "-b", "work", work.to_str().unwrap()],
    );
    std::fs::write(work.join("content"), "workspace\n").unwrap();
    git(&work, &["add", "."]);
    git(&work, &["commit", "-m", "workspace"]);
    std::fs::write(source.join("content"), "destination\n").unwrap();
    git(&source, &["add", "."]);
    git(&source, &["commit", "-m", "destination"]);
    let target = git(&source, &["rev-parse", "HEAD"]);
    let secondary = if scoped_secondary {
        crate::control_plane::process::execution_timed_out(
            "Git diagnostic read",
            Duration::from_millis(1),
            Duration::from_millis(2),
            None,
        )
    } else {
        ErrorInput::source(std::fs::read(source.join("absent-diagnostic-input")).unwrap_err())
    };
    let secondary_identity = secondary
        .find_source::<sdable_core::error::ScopedError>()
        .map(|error| {
            (
                error.code,
                error.error_id().unwrap().to_owned(),
                error.technical_detail.clone(),
            )
        });
    let executor = Arc::new(FailDiagnosticAfterRebase {
        native: crate::control_plane::process::command_executor(),
        secondary,
        failed_rebase: false.into(),
        readbacks: 0.into(),
        native_diagnostic: Default::default(),
    });
    let owner = crate::git::Git::new(executor.clone());
    let native = owner.session();
    let resources = native.workspace_resources(&work).unwrap().unwrap();
    let material = native.read_material(&work).unwrap();
    let workspace = crate::git::VerifiedWorkspace {
        id: "fixture".into(),
        path: resources.workspace.clone(),
        common_dir: resources.common_dir.clone(),
        git_dir: resources.git_dir,
        branch: "work".into(),
        head: material.head,
    };
    let basis = native.synchronization_basis(&workspace, &target).unwrap();
    let request = fixture.reopened();
    let failure = native
        .with_workspace_write(
            &resources.workspace,
            crate::git::ReceiptOwner {
                project_id: fixture.project.clone(),
                command_id: request.request_id.clone(),
            },
            |operation| synchronization_result(operation.synchronize_workspace(&basis)),
        )
        .unwrap_err();
    assert!(
        executor.failed_rebase.load(Ordering::Acquire),
        "real rebase must fail before injecting diagnostic failures"
    );
    assert_eq!(
        executor.readbacks.load(Ordering::Relaxed),
        2,
        "both initial diagnostic and outer readback must fail"
    );
    let native_detail = executor.native_diagnostic.lock().unwrap().clone().unwrap();
    assert!(!native_detail.is_empty());
    let original = failure
        .find_source::<sdable_core::error::ScopedError>()
        .unwrap();
    assert_eq!(
        original.code,
        ErrorScope::named("gitOperationFailed").descriptor().code
    );
    assert_eq!(
        original.technical_detail,
        format!("Git command failed: {native_detail}")
    );
    let original_id = original.error_id().unwrap().to_owned();
    let consumed = ErrorScope::named("agentToolFailed").capture(failure);
    assert_eq!(consumed.error_id(), Some(original_id.as_str()));
    assert_eq!(
        consumed.code,
        ErrorScope::named("gitOperationFailed").descriptor().code
    );
    assert_eq!(
        consumed.technical_detail,
        format!("Git command failed: {native_detail}")
    );
    let diagnostic = consumed.diagnostic_data();
    let handling = diagnostic["handlingErrors"].as_array().unwrap();
    assert!(!handling.is_empty());
    if let Some((code, id, detail)) = secondary_identity {
        assert_ne!(
            original_id, id,
            "a classified diagnostic failure cannot become the primary"
        );
        assert!(
            handling
                .iter()
                .any(|error| error["code"] == serde_json::json!(code)
                    && error["data"]["errorId"] == id
                    && error["message"] == detail)
        );
    } else {
        assert!(handling.iter().any(|error| {
            error["data"]["sources"]
                .as_array()
                .is_some_and(|sources| sources.iter().any(|source| source["ioKind"] == "NotFound"))
        }));
    }
    super::super::ready_request::settle_ready_result(
        &fixture.change,
        &fixture.project,
        &fixture.id,
        "one",
        Err(consumed.clone()),
    )
    .unwrap();
    let saved = fixture.reopened();
    assert_eq!(saved.request_id, request.request_id);
    assert_eq!(saved.status, ReadyRequestStatus::Failed);
    assert_eq!(
        saved.error.as_deref(),
        Some(consumed.technical_detail.as_str())
    );
    let result = saved.result.unwrap();
    assert_eq!(result["code"], serde_json::json!(consumed.code));
    assert_eq!(result["message"], consumed.technical_detail);
    assert_eq!(
        result["data"], diagnostic,
        "the original Ready receipt must retain primary identity and handling diagnostics"
    );
}

#[test]
fn rebase_failure_keeps_native_primary_when_diagnostic_io_fails_through_ready_receipt() {
    assert_failed_rebase_diagnostic_reaches_original_ready(false);
}

#[test]
fn rebase_failure_keeps_native_primary_when_diagnostic_process_error_is_already_classified() {
    assert_failed_rebase_diagnostic_reaches_original_ready(true);
}
