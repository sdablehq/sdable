#![cfg(test)]
use std::{
    io::{BufRead, BufReader},
    process::{Command, Stdio},
};
use writer_lock::{LockError, WriterLease, lock_path_for};

const HELPER: &str = env!("CARGO_BIN_EXE_bundle-writer-lock");

#[test]
fn ready_means_exclusive_until_stdin_closes() {
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("nested/operation");
    let mut child = Command::new(HELPER)
        .arg(&target)
        .arg("1000")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut line = String::new();
    BufReader::new(child.stdout.take().unwrap())
        .read_line(&mut line)
        .unwrap();
    assert_eq!(line, "READY\n");
    assert!(matches!(
        WriterLease::try_acquire(&target),
        Err(LockError::Busy)
    ));
    assert!(
        lock_path_for(&target)
            .unwrap()
            .ends_with("nested/operation.lock")
    );
    drop(child.stdin.take());
    assert!(child.wait().unwrap().success());
    let lease = WriterLease::try_acquire(&target).unwrap();
    let result = Command::new(HELPER)
        .arg(&target)
        .arg("20")
        .output()
        .unwrap();
    assert!(!result.status.success());
    assert!(result.stdout.is_empty());
    assert!(String::from_utf8_lossy(&result.stderr).contains("Timed out"));
    lease.release().unwrap();
}

#[cfg(unix)]
#[test]
fn parent_aliases_contend_and_lock_symlinks_are_rejected() {
    use std::os::unix::fs::symlink;
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("operation");
    symlink(dir.path(), dir.path().join("alias")).unwrap();
    let lease = WriterLease::try_acquire(&target).unwrap();
    let alias = dir.path().join("alias/operation");
    assert!(matches!(
        WriterLease::try_acquire(&alias),
        Err(LockError::Busy)
    ));
    drop(lease);
    assert!(WriterLease::try_acquire(&alias).is_ok());
    let other = dir.path().join("other");
    symlink(
        lock_path_for(&target).unwrap(),
        lock_path_for(&other).unwrap(),
    )
    .unwrap();
    assert!(matches!(
        WriterLease::try_acquire(&other),
        Err(LockError::InvalidIdentity)
    ));
}

#[test]
fn non_file_lock_is_rejected_and_sync_requires_an_absolute_directory() {
    let root = tempfile::tempdir().unwrap();
    let target = root.path().join("管理 data");
    std::fs::create_dir(lock_path_for(&target).unwrap()).unwrap();
    assert!(matches!(
        WriterLease::try_acquire(&target),
        Err(LockError::InvalidIdentity)
    ));
    let sync = |path: &std::path::Path| {
        Command::new(HELPER)
            .arg("--sync-directory")
            .arg(path)
            .output()
            .unwrap()
    };
    let result = sync(root.path());
    assert!(result.status.success());
    assert_eq!(result.stdout, b"SYNCED\n");
    assert!(!sync(std::path::Path::new(".")).status.success());
    std::fs::write(&target, b"data").unwrap();
    assert!(!sync(&target).status.success());
}
