#![cfg(test)]
use native_filesystem::*;
use std::{fs, io::Write};

#[test]
fn same_contents_do_not_authorize_a_replacement() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("资料 甲.db");
    let mut file = create_private(&path).unwrap();
    file.write_all(b"abc").unwrap();
    let old = identity(&file).unwrap();
    assert_eq!(old, file_identity(&path).unwrap());
    fs::rename(&path, root.path().join("old.db")).unwrap();
    fs::write(&path, "abc").unwrap();
    assert_ne!(file_identity(&path).unwrap(), old);
    assert_eq!(identity(&file).unwrap(), old);
    assert!(directory_identity(&path).is_err());
    assert!(file_identity(root.path()).is_err());
    assert!(open_regular(root.path()).is_err());
}

#[test]
fn publication_never_replaces_an_existing_directory() {
    let root = tempfile::tempdir().unwrap();
    let stage = root.path().join("stage");
    let live = root.path().join("live");
    fs::create_dir(&stage).unwrap();
    fs::create_dir(&live).unwrap();
    let id = directory_identity(&stage).unwrap();
    let other = directory_identity(&live).unwrap();
    assert!(rename_exclusive(&stage, &live).is_err());
    assert_eq!(directory_identity(&live).unwrap(), other);
    fs::remove_dir(&live).unwrap();
    rename_exclusive(&stage, &live).unwrap();
    assert_eq!(directory_identity(&live).unwrap(), id);
    assert_ne!(receipt(id), receipt(other));
    available_space(root.path()).unwrap();
    assert!(available_space(&stage).is_err());
}

#[test]
fn paths_retain_native_roots_and_components() {
    let root = tempfile::tempdir().unwrap();
    let project = project_component("project:abc");
    if cfg!(windows) {
        assert_eq!(project, "project-v1-project~3aabc");
        assert_ne!(project, project_component("project~3aabc"));
        assert_ne!(project, project_component("project:Abc"));
    } else {
        assert_eq!(project, "project:abc");
    }
    fs::create_dir(root.path().join(project)).unwrap();
    let nested = root
        .path()
        .join("目录 with spaces")
        .join("long".repeat(36))
        .join("more".repeat(36));
    fs::create_dir_all(&nested).unwrap();
    let path = nested.join("文件.txt");
    fs::write(&path, "a\r\nb").unwrap();
    assert_eq!(
        file_identity(&path).unwrap(),
        identity(&open_regular(&path).unwrap()).unwrap()
    );
    assert_ne!(
        directory_identity(&nested).unwrap(),
        directory_identity(root.path()).unwrap()
    );
    sync_file(&path).unwrap();
    let destination = nested.join("发布 file.txt");
    let id = file_identity(&path).unwrap();
    rename_exclusive(&path, &destination).unwrap();
    assert_eq!(file_identity(&destination).unwrap(), id);
    assert_eq!(fs::read(&destination).unwrap(), b"a\r\nb");
    available_space(&nested).unwrap();
    let same = nested.canonicalize().unwrap();
    assert_eq!(
        directory_identity(&same).unwrap(),
        directory_identity(&nested).unwrap()
    );
}

#[test]
fn linked_directories_are_not_authoritative() {
    let root = tempfile::tempdir().unwrap();
    let target = root.path().join("original");
    let link = root.path().join("redirect");
    fs::create_dir(&target).unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(&target, &link).unwrap();
    #[cfg(windows)]
    {
        let status = std::process::Command::new("cmd.exe")
            .current_dir(root.path())
            .args(["/d", "/c", "mklink", "/J", "redirect", "original"])
            .output()
            .unwrap()
            .status;
        assert!(status.success());
    }
    assert!(is_link(&fs::symlink_metadata(&link).unwrap()));
    assert!(directory_identity(&link).is_err());
    assert!(directory_identity(&target).is_ok());
}

#[test]
fn shared_and_exclusive_locks_compete_without_truncation() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("租约.lock");
    assert!(native_filesystem::open_lock(&path, true).is_err());
    let first = native_filesystem::open_lock(&path, false).unwrap();
    std::fs::write(&path, b"keep").unwrap();
    first.try_lock_shared().unwrap();
    let other = native_filesystem::open_lock(&path, true).unwrap();
    other.try_lock_shared().unwrap();
    let writer = native_filesystem::open_lock(&path, false).unwrap();
    assert!(matches!(
        writer.try_lock(),
        Err(std::fs::TryLockError::WouldBlock)
    ));
    drop((first, other));
    writer.try_lock().unwrap();
    drop(writer);
    assert_eq!(std::fs::read(path).unwrap(), b"keep");
}

#[test]
fn run_directory_round_trips_case_and_unicode_without_aliasing() {
    use native_filesystem::{run_component, run_identity};
    let root = tempfile::tempdir().unwrap();
    let id = "Test-17::页面~a";
    let key = run_component(id);
    assert_eq!(run_identity(&key).as_deref(), Some(id));
    assert!(run_identity(&run_component("../x::b")).is_none());
    assert!(run_identity(&run_component("a::")).is_none());
    let run = root.path().join(&key);
    fs::create_dir(&run).unwrap();
    fs::write(run.join("phase"), "ready").unwrap();
    assert_eq!(
        fs::read_to_string(root.path().join(run_component(id)).join("phase")).unwrap(),
        "ready"
    );
    if cfg!(windows) {
        assert_eq!(key, "run-v1-~54est-17~3a~3a~e9~a1~b5~e9~9d~a2~7ea");
        assert!(run_identity("run-v1-~61~3a~3ab").is_none());
        assert!(run_identity("run-v1-a~3a~3a~").is_none());
        assert!(!root.path().join(run_component("test-17::页面~a")).exists());
    } else {
        assert_eq!(key, id);
    }
}
