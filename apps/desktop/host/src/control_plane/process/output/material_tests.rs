#![cfg(test)]
#![cfg(unix)]
#![allow(
    clippy::disallowed_methods,
    reason = "Synchronous test roots enter the existing Host runtime and process owner."
)]
use super::*;
use std::{path::Path, sync::atomic::AtomicBool};

fn git(repository: &Path, args: &[&str]) -> Vec<u8> {
    let output = Command::new("git")
        .arg("-C")
        .arg(repository)
        .args(args)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    output.stdout
}

struct AcceptanceExecutor {
    started: Instant,
}
impl sdable_core::command_execution::CommandExecutor for AcceptanceExecutor {
    fn output(
        &self,
        command: Command,
        input: Option<Vec<u8>>,
        timeout: Duration,
        lease: Box<dyn Send>,
    ) -> Result<Output, ErrorInput> {
        tauri::async_runtime::block_on(run_controlled(
            command,
            input,
            self.started,
            timeout.min(Duration::from_secs(30)),
            Arc::new(AtomicBool::new(false)),
            lease,
            None,
        ))
    }
}
fn acceptance_executor() -> Arc<dyn sdable_core::command_execution::CommandExecutor> {
    Arc::new(AcceptanceExecutor {
        started: Instant::now(),
    })
}

#[test]
fn large_git_index_reaches_accept_snapshot_intact_and_failure_allows_retry() {
    if tests::isolated("large_git_index_reaches_accept_snapshot_intact_and_failure_allows_retry") {
        return;
    }
    let directory = tempfile::tempdir().unwrap();
    let repository = directory.path();
    git(repository, &["init", "-b", "main"]);
    git(repository, &["config", "user.name", "Test"]);
    git(repository, &["config", "user.email", "test@local"]);
    std::fs::create_dir(repository.join("tracked")).unwrap();
    for index in 0..3_000 {
        std::fs::write(
            repository.join(format!("tracked/{index:060}")),
            b"reviewed bytes\n",
        )
        .unwrap();
    }
    std::fs::write(repository.join(".gitignore"), b"zzz-ignored\n").unwrap();
    git(repository, &["add", "."]);
    git(repository, &["commit", "-m", "base"]);
    std::fs::write(repository.join("zzz-ignored"), b"force-added bytes\n").unwrap();
    git(repository, &["add", "-f", "zzz-ignored"]);
    std::fs::write(repository.join("untracked"), b"working bytes\n").unwrap();
    let original_head = git(repository, &["rev-parse", "HEAD"]);
    let original_index = std::fs::read(repository.join(".git/index")).unwrap();
    let expected = git(repository, &["ls-files", "--stage", "-z"]);
    assert!(expected.len() > 256 * 1024);
    let temporary = tempfile::tempdir().unwrap();
    let index = temporary.path().join("private-index");
    let executor = acceptance_executor();
    let service = crate::git::test_session().with_executor(executor.clone());
    {
        let mut command = Command::new("git");
        command
            .arg("-C")
            .arg(repository)
            .args(["ls-files", "--stage", "-z"]);
        let output = executor
            .output(command, None, Duration::from_secs(30), Box::new(()))
            .unwrap();
        assert_eq!(output.stdout.len(), expected.len(), "complete index bytes");
        assert!(
            output.stdout == expected,
            "index entries must remain byte-exact"
        );
        let fingerprint = service.material_fingerprint(repository).unwrap();
        let mut command = Command::new("git");
        command
            .arg("-C")
            .arg(repository)
            .env("GIT_INDEX_FILE", &index)
            .args(["update-index", "-z", "--index-info"]);
        let rejected = executor
            .output(
                command,
                Some(b"100644 incomplete\0".to_vec()),
                Duration::from_secs(30),
                Box::new(()),
            )
            .unwrap();
        assert!(!rejected.status.success());
        assert!(String::from_utf8_lossy(&rejected.stderr).contains("malformed index info"));
        assert!(!index.exists());
        assert_eq!(ownership::active_process_count(), 0);
        let commit = service
            .snapshot_accept_material(repository, &fingerprint, &index)
            .unwrap();
        assert!(!index.exists());
        assert_eq!(
            git(repository, &["show", &format!("{commit}:zzz-ignored")]),
            b"force-added bytes\n"
        );
        assert_eq!(
            git(repository, &["show", &format!("{commit}:untracked")]),
            b"working bytes\n"
        );
        let files = git(repository, &["ls-tree", "-r", "--name-only", "-z", &commit]);
        assert_eq!(files.iter().filter(|byte| **byte == 0).count(), 3_003);
        assert_eq!(
            service.material_fingerprint(repository).unwrap(),
            fingerprint
        );
    }
    assert_eq!(git(repository, &["rev-parse", "HEAD"]), original_head);
    assert_eq!(
        std::fs::read(repository.join(".git/index")).unwrap(),
        original_index
    );
    assert_eq!(ownership::active_process_count(), 0);
}

#[test]
fn concurrent_binary_streams_preserve_complete_results_even_on_nonzero_exit() {
    if tests::isolated("concurrent_binary_streams_preserve_complete_results_even_on_nonzero_exit") {
        return;
    }
    let directory = tempfile::tempdir().unwrap();
    let stdout: Vec<u8> = (0..700_000).map(|index| (index % 256) as u8).collect();
    let stderr: Vec<u8> = (0..800_000)
        .map(|index| (255 - index % 256) as u8)
        .collect();
    let stdout_path = directory.path().join("stdout");
    let stderr_path = directory.path().join("stderr");
    std::fs::write(&stdout_path, &stdout).unwrap();
    std::fs::write(&stderr_path, &stderr).unwrap();
    let mut command = Command::new("/bin/sh");
    command
        .args([
            "-c",
            "cat \"$1\" & cat \"$2\" >&2 & wait; exit 7",
            "binary-output",
        ])
        .arg(&stdout_path)
        .arg(&stderr_path);
    let output = tauri::async_runtime::block_on(run_output_with_timeout(
        command,
        None,
        Duration::from_secs(5),
        "binary output",
        None,
        false,
    ))
    .unwrap();
    assert_eq!(output.status.code(), Some(7));
    assert_eq!(output.stdout.len(), stdout.len());
    assert_eq!(output.stderr.len(), stderr.len());
    assert!(output.stdout == stdout, "stdout changed");
    assert!(output.stderr == stderr, "stderr changed");
    assert_eq!(ownership::active_process_count(), 0);
}

#[test]
fn spool_io_failure_preserves_cause_and_allows_recovery() {
    const TEST: &str = "spool_io_failure_preserves_cause_and_allows_recovery";
    const FIXTURE: &str = "SDABLE_TEST_OUTPUT_SPOOL_DIRECTORY";
    let Some(spool_directory) = std::env::var_os(FIXTURE) else {
        let directory = tempfile::tempdir().unwrap();
        let missing = directory.path().join("missing");
        let output = Command::new(std::env::current_exe().unwrap())
            .args([TEST, "--test-threads=1", "--nocapture"])
            .env(FIXTURE, &missing)
            .env("TMPDIR", &missing)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{} {}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        return;
    };
    let run = || {
        let mut command = Command::new("/bin/sh");
        command.args(["-c", "head -c 400000 /dev/zero"]);
        tauri::async_runtime::block_on(run_output_with_timeout(
            command,
            None,
            Duration::from_secs(5),
            "spool IO recovery",
            None,
            false,
        ))
    };
    let error = run().expect_err("missing spool directory must not return partial success");
    assert_eq!(
        error.find_source::<std::io::Error>().unwrap().kind(),
        std::io::ErrorKind::NotFound
    );
    let produced = ErrorScope::named("processTaskFailed").capture(error);
    let consumed = ErrorScope::named("prepare_accept").capture(produced.clone());
    assert_eq!(consumed.error_id(), produced.error_id());
    assert_eq!(consumed.code, produced.code);
    assert_eq!(ownership::active_process_count(), 0);
    std::fs::create_dir(&spool_directory).unwrap();
    let output = run().unwrap();
    assert!(output.status.success());
    assert_eq!(output.stdout.len(), 400_000);
    assert!(output.stdout.iter().all(|byte| *byte == 0));
    assert_eq!(ownership::active_process_count(), 0);
    assert_eq!(std::fs::read_dir(&spool_directory).unwrap().count(), 0);
}
