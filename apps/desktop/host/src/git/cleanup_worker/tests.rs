#![cfg(test)]
use super::remove_contents;
#[cfg(unix)]
use std::{
    fs,
    os::unix::fs::{MetadataExt, symlink},
    path::Path,
};

#[cfg(unix)]
fn identity(path: &Path) -> (u64, u64) {
    let metadata = fs::metadata(path).unwrap();
    (metadata.dev(), metadata.ino())
}

#[test]
fn worker_subprocess() {
    if std::env::var_os("SDABLE_TEST_CLEANUP_CHILD").is_none() {
        return;
    }
    let path = std::path::PathBuf::from(std::env::var_os("SDABLE_TEST_CLEANUP_PATH").unwrap());
    let dev = std::env::var("SDABLE_TEST_CLEANUP_DEV")
        .unwrap()
        .parse()
        .unwrap();
    let ino = std::env::var("SDABLE_TEST_CLEANUP_INO")
        .unwrap()
        .parse()
        .unwrap();
    #[cfg(unix)]
    super::unix::nonblocking_stdout().unwrap();
    let result = remove_contents(&path, dev, ino, &mut std::io::stdout().lock());
    match result {
        Ok(()) => std::process::exit(0),
        Err(error) => {
            eprintln!("cleanup worker: {error}");
            std::process::exit(1);
        }
    }
}

#[cfg(unix)]
#[test]
fn removes_only_workspace_entries_and_reports_real_successes() {
    let parent = tempfile::tempdir().unwrap();
    let root = parent.path().join("workspace");
    let outside = parent.path().join("outside");
    fs::create_dir(&root).unwrap();
    fs::create_dir(&outside).unwrap();
    fs::write(root.join(".git"), "connection").unwrap();
    fs::write(outside.join("keep"), "external").unwrap();
    fs::create_dir(root.join("nested")).unwrap();
    fs::write(root.join("nested/file"), "data").unwrap();
    symlink(&outside, root.join("link")).unwrap();
    let (dev, ino) = identity(&root);
    let mut output = Vec::new();
    remove_contents(&root, dev, ino, &mut output).unwrap();
    assert_eq!(fs::read_to_string(root.join(".git")).unwrap(), "connection");
    assert_eq!(
        fs::read_to_string(outside.join("keep")).unwrap(),
        "external"
    );
    assert_eq!(fs::read_dir(&root).unwrap().count(), 1);
    let sample: serde_json::Value = serde_json::from_slice(&output).unwrap();
    assert_eq!(sample["successful_deletions"], 3);
    assert!(sample["last_success_monotonic_ns"].as_u64().unwrap() > 0);
    output.clear();
    remove_contents(&root, dev, ino, &mut output).unwrap();
    assert!(output.is_empty(), "missing entries are not counted");
}

#[cfg(unix)]
#[test]
fn rejects_changed_root_identity_before_removing_anything() {
    let root = tempfile::tempdir().unwrap();
    fs::write(root.path().join("keep"), "data").unwrap();
    let (dev, ino) = identity(root.path());
    let mut output = Vec::new();
    assert!(remove_contents(root.path(), dev, ino.wrapping_add(1), &mut output).is_err());
    assert!(root.path().join("keep").exists());
    assert!(output.is_empty());
}

#[cfg(unix)]
#[test]
fn rejects_root_replacement_before_reporting_completion() {
    struct ReplaceRoot {
        root: std::path::PathBuf,
        moved: std::path::PathBuf,
    }
    impl std::io::Write for ReplaceRoot {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            fs::rename(&self.root, &self.moved)?;
            fs::create_dir(&self.root)?;
            Ok(bytes.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let parent = tempfile::tempdir().unwrap();
    let root = parent.path().join("root");
    fs::create_dir(&root).unwrap();
    fs::write(root.join("file"), "content").unwrap();
    let (dev, ino) = identity(&root);
    let mut output = ReplaceRoot {
        root: root.clone(),
        moved: parent.path().join("moved"),
    };
    assert!(remove_contents(&root, dev, ino, &mut output).is_err());
    assert!(root.is_dir());
}
