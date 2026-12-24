#![cfg(test)]
use super::*;
use crate::commands::definition_materials::{test_git, test_output};

use std::{
    process::{Command, Stdio},
    sync::atomic::{AtomicUsize, Ordering},
    time::{Duration, Instant},
};

mod business_scope;
mod cancellation;
mod generation;
mod lock_lifecycle;
mod progress;
mod recovery_isolation;
mod runtime;
mod support;
use support::{
    recover_material, with_material, with_material_and_steps, with_material_outcome,
    with_material_outcome_and_steps,
};

fn material_output(
    execution: &Arc<Execution>,
    command: &mut Command,
    input: Option<Vec<u8>>,
    timeout: Duration,
) -> Result<std::process::Output, ErrorInput> {
    let command = std::mem::replace(command, Command::new("/usr/bin/true"));
    process::executor(Arc::clone(execution)).output(command, input, timeout, Box::new(()))
}

fn git(source: &Path, args: &[&str]) -> String {
    let output = Command::new("git")
        .arg("-C")
        .arg(source)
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

fn repository() -> (tempfile::TempDir, String) {
    let root = tempfile::tempdir().unwrap();
    git(root.path(), &["init", "-q"]);
    git(root.path(), &["config", "user.name", "Definition Test"]);
    git(
        root.path(),
        &["config", "user.email", "definition@example.test"],
    );
    fs::write(root.path().join("original.txt"), "original material").unwrap();
    git(root.path(), &["add", "original.txt"]);
    git(root.path(), &["commit", "-qm", "initial"]);
    let commit = git(root.path(), &["rev-parse", "HEAD"]);
    support::test_project(root.path());
    (root, commit)
}

fn read_record(source: &Path, owner: &str) -> record::Record {
    let scope = support::active_scope(&test_git(), source, owner);
    sdable_core::managed_storage::read_current_typed(
        &scope.record,
        &sdable_core::managed_storage::Identity::runtime(
            "definition-temporary-material",
            scope.key,
            1,
        ),
        record::valid,
    )
    .unwrap()
    .value
}

fn clean(source: &Path, owner: &str) {
    let (project, database) = support::test_project(source);
    assert!(
        sdable_core::session::DefinitionPlanRepository::open(&database, &project)
            .unwrap()
            .material_generation(owner)
            .unwrap()
            .is_none()
    );
    let root = source.join(".sdable/runtime/definition");
    if root.exists() {
        assert_eq!(fs::read_dir(root).unwrap().count(), 0);
    }
    assert!(
        git(
            source,
            &[
                "for-each-ref",
                "--format=%(refname)",
                "refs/heads/sdable/definition-generation-"
            ]
        )
        .is_empty()
    );
    assert_eq!(
        fs::read_to_string(source.join("original.txt")).unwrap(),
        "original material"
    );
}

#[test]
fn normal_success_content_refusal_and_failure_explicitly_cleanup() {
    let (root, commit) = repository();
    for (owner, mode) in [
        ("session:success", 0),
        ("change:refusal", 1),
        ("change:failure", 2),
    ] {
        let result = with_material(
            &test_git(),
            root.path(),
            owner,
            &commit,
            "HEAD",
            |_git, workspace, executor| {
                fs::write(workspace.join("scratch.txt"), "temporary").unwrap();
                let output = test_output(
                    executor,
                    Command::new("/bin/sh")
                        .args(["-c", "printf 'observed'; printf 'diagnostic' >&2"])
                        .current_dir(workspace),
                    None,
                )?;
                assert_eq!(output.stdout, b"observed");
                assert_eq!(output.stderr, b"diagnostic");
                match mode {
                    1 => Err(ErrorInput::source(sdable_core::error::OperationRejection {
                        message: "invalid delta".into(),
                        data: None,
                        source: None,
                    })),
                    2 => Err(ErrorScope::named("agentTurnFailed")
                        .message("actual failure")
                        .into()),
                    _ => Ok("owned result"),
                }
            },
        );
        match mode {
            0 => assert_eq!(result.unwrap(), "owned result"),
            1 => assert!(result.unwrap_err().is_rejection()),
            _ => assert!(result.is_err()),
        }
        clean(root.path(), owner);
    }
}

#[test]
fn commands_cannot_import_user_schema_or_config_overrides() {
    let (root, commit) = repository();
    let outside = tempfile::tempdir().unwrap();
    fs::create_dir_all(outside.path().join("openspec/schemas")).unwrap();
    fs::write(
        outside.path().join("openspec/config.json"),
        "external config",
    )
    .unwrap();
    let owner = "change:isolated-schema";
    with_material( &test_git(), root.path(), owner, &commit, "HEAD", |_git, workspace, executor| {
        let expected = workspace.parent().unwrap().join("io/xdg");
        let output = test_output(executor,
            Command::new("/bin/sh")
                .args(["-c", "printf '%s\\n%s\\n' \"$XDG_DATA_HOME\" \"$XDG_CONFIG_HOME\"; test ! -e \"$XDG_DATA_HOME/openspec/config.json\""])
                .env("XDG_DATA_HOME", outside.path())
                .env("XDG_CONFIG_HOME", outside.path())
                .current_dir(workspace), None,
        )?;
        assert!(output.status.success());
        assert_eq!(String::from_utf8(output.stdout).unwrap(), format!("{}\n{}\n", expected.display(), expected.display()));
        Ok(())
    }).unwrap();
    clean(root.path(), owner);
    assert_eq!(
        fs::read_to_string(outside.path().join("openspec/config.json")).unwrap(),
        "external config"
    );
}

#[test]
fn raw_outcome_preserves_committed_result_and_retry_only_cleans_resources() {
    let (root, commit) = repository();
    let owner = "change:committed";
    let calls = AtomicUsize::new(0);
    let outcome = with_material_outcome(
        &test_git(),
        root.path(),
        owner,
        &commit,
        "HEAD",
        |_git, workspace, _executor| {
            calls.fetch_add(1, Ordering::SeqCst);
            fs::write(root.path().join("business-receipt"), "receipt:123").unwrap();
            fs::write(
                workspace.parent().unwrap().join("io/retain-unknown"),
                "retain",
            )
            .unwrap();
            Ok("receipt:123")
        },
    );
    assert_eq!(outcome.operation.unwrap(), "receipt:123");
    assert!(outcome.cleanup.is_err());
    let scope = support::active_scope(&test_git(), root.path(), owner);
    assert!(!read_record(root.path(), owner).cleanup_complete);
    fs::remove_file(scope.io.join("retain-unknown")).unwrap();
    recover_material(&test_git(), root.path(), owner).unwrap();
    recover_material(&test_git(), root.path(), owner).unwrap();
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    assert_eq!(
        fs::read_to_string(root.path().join("business-receipt")).unwrap(),
        "receipt:123"
    );
    clean(root.path(), owner);
}

#[cfg(unix)]
#[test]
fn raw_committed_result_does_not_hide_an_ignored_probe_execution_failure() {
    let (root, commit) = repository();
    let owner = "change:committed-probe-failure";
    let original = root.path().join("original.txt");
    let outcome = with_material_outcome(
        &test_git(),
        root.path(),
        owner,
        &commit,
        "HEAD",
        |_git, workspace, executor| {
            fs::write(root.path().join("saved-receipt"), "receipt:original").unwrap();
            let capture = workspace.parent().unwrap().join("io/stdout");
            fs::remove_file(&capture).unwrap();
            std::os::unix::fs::symlink(&original, &capture).unwrap();
            let _ = test_output(
                executor,
                Command::new("/bin/echo")
                    .arg("probe")
                    .current_dir(workspace),
                None,
            )
            .ok();
            Ok("receipt:original")
        },
    );
    assert_eq!(outcome.operation.unwrap(), "receipt:original");
    assert!(outcome.execution_failure.is_some());
    assert!(outcome.cleanup.is_err());
    let scope = support::active_scope(&test_git(), root.path(), owner);
    assert_eq!(fs::read_to_string(original).unwrap(), "original material");
    fs::remove_file(scope.io.join("stdout")).unwrap();
    recover_material(&test_git(), root.path(), owner).unwrap();
    clean(root.path(), owner);
}

#[test]
fn primary_identity_and_independent_cleanup_diagnostic_survive_together() {
    let (root, commit) = repository();
    let owner = "change:primary";
    let primary = ErrorScope::named("agentTurnFailed").message("original failure");
    let identity = primary.error_id().unwrap().to_owned();
    let result: Result<(), _> = with_material(
        &test_git(),
        root.path(),
        owner,
        &commit,
        "HEAD",
        |_git, workspace, _executor| {
            fs::write(workspace.parent().unwrap().join("io/unknown"), "keep").unwrap();
            Err(primary.into())
        },
    );
    let error = ErrorScope::named("defineChangeFailed").capture(result.unwrap_err());
    assert_eq!(error.error_id(), Some(identity.as_str()));
    assert!(
        !error.diagnostic_data()["handlingErrors"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    let scope = support::active_scope(&test_git(), root.path(), owner);
    let generation = read_record(root.path(), owner).generation;
    for _ in 0..2 {
        assert!(
            with_material(
                &test_git(),
                root.path(),
                owner,
                &commit,
                "HEAD",
                |_git, _, _executor| Ok(())
            )
            .is_err()
        );
    }
    assert_eq!(read_record(root.path(), owner).generation, generation);
    assert!(scope.io.join("unknown").exists());
    fs::remove_file(scope.io.join("unknown")).unwrap();
    recover_material(&test_git(), root.path(), owner).unwrap();
    clean(root.path(), owner);
}

#[test]
fn invalid_material_and_callback_unwind_still_run_the_cleanup_tail() {
    let (root, commit) = repository();
    let result = with_material(
        &test_git(),
        root.path(),
        "session:invalid",
        &"f".repeat(40),
        "HEAD",
        |_git, _, _executor| Ok(()),
    );
    assert!(result.is_err());
    clean(root.path(), "session:invalid");
    let result: Result<(), _> = with_material(
        &test_git(),
        root.path(),
        "session:panic",
        &commit,
        "HEAD",
        |_git, _, _executor| panic!("intentional material callback panic"),
    );
    assert!(result.is_err());
    clean(root.path(), "session:panic");
}

#[test]
fn cleanup_finishes_exact_orphan_branch_without_pruning_other_worktrees() {
    let (root, commit) = repository();
    let other = test_git()
        .ensure_workspace_at_commit(root.path(), "other-change", &commit, Some("HEAD"))
        .unwrap();
    let (_scope, record, store) =
        support::seeded(&test_git(), root.path(), "change:orphan", &commit);
    drop(store);
    git(root.path(), &["branch", &record.branch, &commit]);
    recover_material(&test_git(), root.path(), "change:orphan").unwrap();
    clean(root.path(), "change:orphan");
    assert!(other.path.join("original.txt").exists());
    assert_eq!(
        test_git()
            .resolve_ref(root.path(), &format!("refs/heads/{}", other.branch))
            .unwrap(),
        commit
    );
    test_git()
        .remove_temporary_workspace(root.path(), "other-change", &commit)
        .unwrap();
}

#[cfg(unix)]
#[test]
fn temporary_allocation_does_not_execute_mutable_source_checkout_hooks() {
    use std::os::unix::fs::PermissionsExt;
    let (root, commit) = repository();
    let owner = "change:hooks";
    let marker_directory = tempfile::tempdir().unwrap();
    let marker = marker_directory.path().join("hook-executed");
    let hook = root.path().join(".git/hooks/post-checkout");
    fs::write(
        &hook,
        format!(
            "#!/bin/sh\nprintf unexpected > '{}'\n",
            marker.to_string_lossy().replace('\'', "'\\''")
        ),
    )
    .unwrap();
    fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).unwrap();
    let expected_hook = hook.canonicalize().unwrap();
    let source_snapshot = || {
        (
            fs::read(&hook).unwrap(),
            fs::metadata(&hook).unwrap().permissions().mode(),
            fs::read(root.path().join(".git/config")).unwrap(),
            git(root.path(), &["rev-parse", "HEAD"]),
            git(root.path(), &["ls-files", "--stage"]),
        )
    };
    let before = source_snapshot();
    let outcome = with_material_outcome::<()>(
        &test_git(),
        root.path(),
        owner,
        &commit,
        "HEAD",
        |_, _, _executor| panic!("rejected allocation must never invoke business work"),
    );
    let failure = outcome.operation.unwrap_err();
    let rejected = failure
        .find_source::<crate::git::GitMaterialError>()
        .unwrap();
    assert!(matches!(
        rejected.root_failure(),
        crate::git::GitMaterialError::UnsupportedExtension { operation, extension }
            if operation == "worktree" && extension.contains(expected_hook.to_string_lossy().as_ref())
    ));
    let classified = ErrorScope::named("defineChangeFailed").capture(failure);
    assert_eq!(classified.code.get(), 90903);
    outcome.cleanup.unwrap();
    assert!(outcome.execution_failure.is_none());
    for attempt in 0..3 {
        if attempt > 0 {
            recover_material(&test_git(), root.path(), owner).unwrap();
        }
        clean(root.path(), owner);
        assert!(!marker.exists());
        assert_eq!(source_snapshot(), before);
    }
}

#[test]
fn recovery_removes_only_the_exact_missing_directory_registration() {
    let (root, commit) = repository();
    let owner = "change:missing-directory";
    let (scope, record, store) = support::seeded(&test_git(), root.path(), owner, &commit);
    use_lease::UseLease::acquire(&scope, false)
        .unwrap()
        .release()
        .unwrap();
    test_git()
        .ensure_workspace_at_commit(root.path(), &record.workspace_id, &commit, Some("HEAD"))
        .unwrap();
    fs::remove_dir_all(&record.workspace).unwrap();
    drop(store);
    recover_material(&test_git(), root.path(), owner).unwrap();
    clean(root.path(), owner);
}

#[test]
fn unknown_ownership_active_pid_and_redirected_material_are_preserved() {
    let (root, commit) = repository();
    let owner = "change:retained";
    let (scope, record, store) = support::seeded(&test_git(), root.path(), owner, &commit);
    use_lease::UseLease::acquire(&scope, false)
        .unwrap()
        .release()
        .unwrap();
    let snapshot = store.verified_snapshot().unwrap();
    store
        .update(&snapshot.revision, |record| {
            record.process = Some(crate::resource_owner::ProcessIdentity {
                supervisor_pid: std::process::id(),
                supervisor_started_at: "different birth".into(),
            });
            Ok(())
        })
        .unwrap();
    drop(store);
    assert!(recover_material(&test_git(), root.path(), owner).is_err());
    assert!(scope.record.exists());
    let store = scope.existing(owner).unwrap().unwrap();
    let snapshot = store.verified_snapshot().unwrap();
    store
        .update(&snapshot.revision, |record| {
            record.process = None;
            record.launch_pending = true;
            Ok(())
        })
        .unwrap();
    drop(store);
    fs::remove_file(scope.record.with_extension("use.lock")).unwrap();
    assert!(recover_material(&test_git(), root.path(), owner).is_err());
    use_lease::UseLease::acquire(&scope, false)
        .unwrap()
        .release()
        .unwrap();
    let store = scope.existing(owner).unwrap().unwrap();
    let snapshot = store.verified_snapshot().unwrap();
    store
        .update(&snapshot.revision, |record| {
            record.launch_pending = false;
            Ok(())
        })
        .unwrap();
    drop(store);
    fs::create_dir_all(record.workspace.parent().unwrap()).unwrap();
    let outside = tempfile::tempdir().unwrap();
    fs::write(outside.path().join("original"), "keep").unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(outside.path(), &record.workspace).unwrap();
    #[cfg(windows)]
    std::os::windows::fs::symlink_dir(outside.path(), &record.workspace).unwrap();
    assert!(recover_material(&test_git(), root.path(), owner).is_err());
    assert_eq!(
        fs::read_to_string(outside.path().join("original")).unwrap(),
        "keep"
    );
    #[cfg(unix)]
    fs::remove_file(record.workspace).unwrap();
    #[cfg(windows)]
    fs::remove_dir(record.workspace).unwrap();
    recover_material(&test_git(), root.path(), owner).unwrap();
    let unknown = root.path().join(".sdable/worktree/definition-unknown");
    fs::create_dir_all(&unknown).unwrap();
    fs::write(unknown.join("keep"), "unknown provenance").unwrap();
    with_material(
        &test_git(),
        root.path(),
        owner,
        &commit,
        "HEAD",
        |_git, _, _executor| Ok(()),
    )
    .unwrap();
    assert!(unknown.join("keep").exists());
}

#[test]
fn captures_without_an_owner_are_not_adopted_or_deleted_by_a_new_execution() {
    let (root, commit) = repository();
    let owner = "session:unknown-captures";
    let scope = support::registered_scope(&test_git(), root.path(), owner, &commit);
    fs::create_dir(&scope.io).unwrap();
    fs::write(scope.io.join("stdout"), "unknown original material").unwrap();
    let calls = AtomicUsize::new(0);
    assert!(
        with_material(
            &test_git(),
            root.path(),
            owner,
            &commit,
            "HEAD",
            |_git, _, _executor| {
                calls.fetch_add(1, Ordering::SeqCst);
                Ok(())
            }
        )
        .is_err()
    );
    assert_eq!(calls.load(Ordering::SeqCst), 0);
    assert!(!scope.record.exists());
    assert_eq!(
        fs::read_to_string(scope.io.join("stdout")).unwrap(),
        "unknown original material"
    );
}

const PROBE: &str = "commands::definition_materials::temporary::tests::forced_exit_probe";

#[test]
fn forced_exit_probe() {
    let Ok(source) = std::env::var("SDABLE_DEFINITION_MATERIAL_PROBE_SOURCE") else {
        return;
    };
    let owner = std::env::var("SDABLE_DEFINITION_MATERIAL_PROBE_OWNER").unwrap();
    let mode = std::env::var("SDABLE_DEFINITION_MATERIAL_PROBE_MODE").unwrap();
    let source = PathBuf::from(source);
    let commit = git(&source, &["rev-parse", "HEAD"]);
    with_material(
        &test_git(),
        &source,
        &owner,
        &commit,
        "HEAD",
        |_git, workspace, executor| {
            fs::write(
                source.join("probe-ready"),
                workspace.as_os_str().as_encoded_bytes(),
            )
            .unwrap();
            match mode.as_str() {
                "exit" => std::process::exit(73),
                "hold" => std::thread::sleep(Duration::from_secs(30)),
                "pending" => {
                    test_output(
                        executor,
                        Command::new("/bin/sleep").arg("30").current_dir(workspace),
                        None,
                    )?;
                }
                _ => {
                    test_output(
                        executor,
                        Command::new("/bin/sh")
                            .args([
                                "-c",
                                "printf active > \"$1\"; exec /bin/sleep 30",
                                "definition-probe",
                            ])
                            .arg(source.join("command-started"))
                            .current_dir(workspace),
                        None,
                    )?;
                }
            }
            Ok(())
        },
    )
    .unwrap();
}

fn spawn_probe(source: &Path, owner: &str, mode: &str) -> std::process::Child {
    Command::new(std::env::current_exe().unwrap())
        .args(["--exact", PROBE, "--nocapture"])
        .env("SDABLE_DEFINITION_MATERIAL_PROBE_SOURCE", source)
        .env("SDABLE_DEFINITION_MATERIAL_PROBE_OWNER", owner)
        .env("SDABLE_DEFINITION_MATERIAL_PROBE_MODE", mode)
        .stdout(Stdio::null())
        .stderr(Stdio::inherit())
        .spawn()
        .unwrap()
}

fn wait_for(mut ready: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(15);
    while !ready() {
        assert!(
            Instant::now() < deadline,
            "probe did not reach its controlled boundary"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn forced_host_exit_is_recovered_after_its_registered_subprocess_really_exits() {
    let (root, commit) = repository();
    let owner = "change:forced-command";
    let mut child = spawn_probe(root.path(), owner, "command");
    wait_for(|| {
        root.path().join("command-started").exists()
            && read_record(root.path(), owner).process.is_some()
    });
    let record = read_record(root.path(), owner);
    let process = record.process.unwrap();
    child.kill().unwrap();
    child.wait().unwrap();
    assert!(
        with_material(
            &test_git(),
            root.path(),
            owner,
            &commit,
            "HEAD",
            |_git, _, _executor| Ok(())
        )
        .is_err()
    );
    assert!(record.workspace.exists());
    assert_eq!(
        read_record(root.path(), owner).generation,
        record.generation
    );
    crate::resource_owner::stop_owned_group(&process, crate::resource_owner::CloseMode::Explicit)
        .unwrap();
    recover_material(&test_git(), root.path(), owner).unwrap();
    clean(root.path(), owner);
}

#[test]
fn cross_process_lease_preserves_active_execution_then_allows_exact_recovery() {
    let (root, commit) = repository();
    let owner = "session:held-scope";
    let mut child = spawn_probe(root.path(), owner, "hold");
    wait_for(|| root.path().join("probe-ready").exists());
    let record = read_record(root.path(), owner);
    let error = with_material(
        &test_git(),
        root.path(),
        owner,
        &commit,
        "HEAD",
        |_git, _, _executor| Ok(()),
    )
    .unwrap_err();
    assert!(
        error
            .find_source::<sdable_core::managed_storage::StorageError>()
            .is_some()
    );
    assert!(record.workspace.exists());
    child.kill().unwrap();
    child.wait().unwrap();
    recover_material(&test_git(), root.path(), owner).unwrap();
    clean(root.path(), owner);
    let mut child = spawn_probe(root.path(), "change:exit-without-drop", "exit");
    assert_eq!(child.wait().unwrap().code(), Some(73));
    recover_material(&test_git(), root.path(), "change:exit-without-drop").unwrap();
    clean(root.path(), "change:exit-without-drop");
}

#[cfg(unix)]
#[test]
fn interrupted_birth_registration_requires_the_inherited_gate_lease_to_end() {
    use std::os::unix::process::CommandExt;
    struct ResumeGate {
        pid: u32,
        anchor: Option<std::process::Child>,
    }
    impl Drop for ResumeGate {
        fn drop(&mut self) {
            unsafe {
                libc::kill(self.pid as i32, libc::SIGCONT);
            }
            if let Some(mut anchor) = self.anchor.take() {
                let _ = anchor.kill();
                let _ = anchor.wait();
            }
        }
    }
    let (root, _commit) = repository();
    let owner = "change:pending-gate";
    let mut host = spawn_probe(root.path(), owner, "pending");
    wait_for(|| root.path().join("pending-pid").exists());
    let pid = fs::read_to_string(root.path().join("pending-pid"))
        .unwrap()
        .parse::<u32>()
        .unwrap();
    let identity = crate::resource_owner::process_identity(pid).unwrap();
    let anchor = Command::new("/bin/sleep")
        .arg("30")
        .process_group(pid as i32)
        .spawn()
        .unwrap();
    let mut resume = ResumeGate {
        pid,
        anchor: Some(anchor),
    };
    assert_eq!(unsafe { libc::kill(pid as i32, libc::SIGSTOP) }, 0);
    wait_for(|| {
        crate::resource_owner::owned_group_members(&identity).is_ok_and(|members| {
            members
                .iter()
                .any(|member| member.pid == pid && member.status.starts_with('T'))
        })
    });
    let record = read_record(root.path(), owner);
    assert!(record.launch_pending && record.process.is_none());
    host.kill().unwrap();
    host.wait().unwrap();
    let held = recover_material(&test_git(), root.path(), owner);
    let material_was_retained = record.workspace.exists();
    assert_eq!(unsafe { libc::kill(pid as i32, libc::SIGCONT) }, 0);
    wait_for(|| {
        crate::resource_owner::owned_group_members(&identity)
            .is_ok_and(|members| members.iter().all(|member| member.pid != pid))
    });
    let mut anchor = resume.anchor.take().unwrap();
    anchor.kill().unwrap();
    anchor.wait().unwrap();
    drop(resume);
    wait_for(|| {
        crate::resource_owner::owned_group_members(&identity)
            .is_ok_and(|members| members.is_empty())
    });
    let recovered = recover_material(&test_git(), root.path(), owner);
    assert!(
        held.is_err(),
        "a stopped gate must retain its inherited occupancy lock"
    );
    assert!(material_was_retained);
    recovered.unwrap();
    clean(root.path(), owner);
}
