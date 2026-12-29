#![cfg(test)]
use super::*;
use std::{fs, path::Path, process::Command};

fn run(path: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .arg("-C")
        .arg(path)
        .args([
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.invalid",
            "-c",
            "commit.gpgsign=false",
            "-c",
            "core.hooksPath=/dev/null",
        ])
        .args(args)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap().trim().into()
}

fn setup() -> (tempfile::TempDir, Owner, GitSession) {
    let dir = tempfile::tempdir().unwrap();
    let owner = Owner {
        source: dir.path().join("source"),
        session: "first".into(),
        project: "p".into(),
        record: dir.path().join("private/first.json"),
    };
    fs::create_dir(&owner.source).unwrap();
    run(&owner.source, &["init", "-q", "-b", "trunk"]);
    run(&owner.source, &["commit", "--allow-empty", "-qm", "base"]);
    (dir, owner, git::test_session())
}

#[test]
fn workspace_tools_report_binding_writes_in_catalog_and_mcp() {
    assert!(!WORKSPACE_EFFECTS.is_read_only());
    let annotations = WORKSPACE_EFFECTS.annotations();
    assert_eq!(annotations["readOnlyHint"], false);
    assert!(annotations.get("idempotentHint").is_none());
    assert_eq!(
        serde_json::to_value(WORKSPACE_EFFECTS).unwrap(),
        annotations
    );
}

#[test]
fn isolates_sessions_resumes_and_coalesces_target_advances() {
    let (_dir, a, git) = setup();
    let b = Owner {
        source: a.source.clone(),
        record: a.record.with_file_name("second.json"),
        session: "second".into(),
        project: a.project.clone(),
    };
    assert_eq!(a.access(&git, false).unwrap()["status"], "none");
    let original = a.access(&git, true).unwrap();
    assert_eq!(original["target"], "refs/heads/trunk");
    assert_eq!(a.access(&git, true).unwrap(), original);
    let other = b.access(&git, true).unwrap();
    assert_ne!(original["path"], other["path"]);
    let path = Path::new(original["path"].as_str().unwrap());
    fs::write(path.join("local"), "only here").unwrap();
    assert!(!a.source.join("local").exists());
    assert!(a.pending(&git).unwrap().is_none());
    for _ in 0..2 {
        run(&a.source, &["commit", "--allow-empty", "-qm", "advance"]);
    }
    let target = run(&a.source, &["rev-parse", "HEAD"]);
    let pending = a.pending(&git).unwrap().unwrap();
    assert_eq!(pending.data["revision"], target);
    assert_eq!(pending.data["workspace"], original["workspace"]);
    let result = a.access(&git, false).unwrap();
    assert_eq!(result["dirty"], true);
    assert_eq!(result["head"], original["base"]);
    assert!(a.pending(&git).unwrap().is_none());
    assert!(b.pending(&git).unwrap().is_some());
    run(&a.source, &["switch", "-qc", "unrelated"]);
    run(&a.source, &["commit", "--allow-empty", "-qm", "other"]);
    assert!(a.pending(&git).unwrap().is_none());
}

#[test]
fn rewritten_target_cannot_close_or_acknowledge_a_workspace() {
    let (_dir, owner, git) = setup();
    let initial = owner.access(&git, true).unwrap();
    let path = Path::new(initial["path"].as_str().unwrap());
    run(path, &["commit", "--allow-empty", "-qm", "workspace"]);
    run(
        &owner.source,
        &["commit", "--allow-empty", "-qm", "independent"],
    );
    let observed = owner.access(&git, false).unwrap();
    run(&owner.source, &["switch", "-qc", "elsewhere"]);
    run(
        &owner.source,
        &["branch", "-f", "trunk", initial["branch"].as_str().unwrap()],
    );
    assert!(owner.access(&git, false).is_err());
    assert!(owner.pending(&git).is_err());
    run(
        &owner.source,
        &[
            "branch",
            "-f",
            "trunk",
            observed["revision"].as_str().unwrap(),
        ],
    );
    assert_eq!(
        owner.access(&git, false).unwrap()["workspace"],
        initial["workspace"]
    );
}

#[test]
fn workspace_lease_retries_are_bounded_and_resume_the_same_binding() {
    let (_dir, owner, git) = setup();
    let initial = owner.access(&git, true).unwrap();
    let mut writer = owner.store(false).unwrap();
    let mut waited = std::time::Duration::ZERO;
    assert!(
        owner
            .store_with_wait(true, |delay| waited += delay)
            .is_err()
    );
    assert_eq!(waited, std::time::Duration::from_millis(75));
    let next = owner
        .store_with_wait(false, |_| drop(writer.take()))
        .unwrap()
        .unwrap();
    assert_eq!(
        next.snapshot().unwrap().value.unwrap().id,
        initial["workspace"]
    );
}

#[test]
fn notifications_do_not_contend_for_the_workspace_writer_lease() {
    let (_dir, owner, git) = setup();
    owner.access(&git, true).unwrap();
    run(&owner.source, &["commit", "--allow-empty", "-qm", "other"]);
    let _writer = owner.store(false).unwrap().unwrap();
    assert!(owner.pending(&git).unwrap().is_some());
}

#[test]
fn missing_target_is_not_substituted_by_a_similarly_named_branch() {
    let (_dir, owner, git) = setup();
    owner.access(&git, true).unwrap();
    run(&owner.source, &["switch", "-qc", "alternate"]);
    run(&owner.source, &["commit", "--allow-empty", "-qm", "other"]);
    run(&owner.source, &["branch", "refs/heads/trunk"]);
    run(&owner.source, &["branch", "-m", "trunk", "retired"]);
    assert!(owner.pending(&git).is_err());
    assert!(owner.access(&git, false).is_err());
    run(&owner.source, &["branch", "-m", "retired", "trunk"]);
    assert!(owner.pending(&git).unwrap().is_none());
}

#[test]
fn detached_head_and_replaced_worktrees_fail_closed() {
    let (_dir, owner, git) = setup();
    run(&owner.source, &["switch", "--detach"]);
    assert!(owner.access(&git, true).is_err());
    run(&owner.source, &["switch", "trunk"]);
    let active = owner.access(&git, true).unwrap();
    let path = Path::new(active["path"].as_str().unwrap());
    run(path, &["switch", "-qc", "foreign"]);
    assert!(owner.access(&git, false).is_err());
    assert!(owner.access(&git, true).is_err());
    assert_eq!(run(path, &["branch", "--show-current"]), "foreign");
}

#[test]
fn only_clean_integrated_work_ends_the_binding() {
    let (_dir, owner, git) = setup();
    let initial = owner.access(&git, true).unwrap();
    let path = Path::new(initial["path"].as_str().unwrap());
    run(path, &["commit", "--allow-empty", "-qm", "task"]);
    assert!(owner.pending(&git).unwrap().is_none());
    assert_eq!(owner.access(&git, false).unwrap()["status"], "active");
    run(
        &owner.source,
        &["merge", "--ff-only", initial["branch"].as_str().unwrap()],
    );
    assert!(owner.pending(&git).unwrap().is_none());
    assert_eq!(owner.access(&git, false).unwrap()["status"], "merged");
    assert_eq!(owner.access(&git, false).unwrap()["status"], "none");
    assert_ne!(
        owner.access(&git, true).unwrap()["workspace"],
        initial["workspace"]
    );
    assert!(path.is_dir());
}
