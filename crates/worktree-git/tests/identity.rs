#![cfg(test)]
use std::{fs, io};
use worktree_git::{DirectoryIdentity, remove_bound_contents};

#[test]
fn legacy_and_windows_receipts_have_distinct_lossless_encodings() {
    let unix = r#"{"device":17,"inode":123}"#;
    let old: DirectoryIdentity = serde_json::from_str(unix).unwrap();
    assert_eq!(serde_json::to_string(&old).unwrap(), unix);
    let win = DirectoryIdentity::Windows {
        volume: u64::MAX,
        file_id: u128::MAX.to_le_bytes(),
    };
    let encoded = serde_json::to_string(&win).unwrap();
    assert!(encoded.contains("windowsFileIdV1"));
    assert_eq!(
        serde_json::from_str::<DirectoryIdentity>(&encoded).unwrap(),
        win
    );
    assert_ne!(old.local().is_ok(), win.local().is_ok());
    assert!(
        serde_json::from_str::<DirectoryIdentity>(r#"{"device":1,"inode":2,"volume":3}"#).is_err()
    );
}

#[test]
fn cleanup_cannot_follow_a_reused_name() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("工作 区");
    fs::create_dir(&root).unwrap();
    let original = DirectoryIdentity::read(&root).unwrap();
    fs::rename(&root, temp.path().join("previous")).unwrap();
    fs::create_dir(&root).unwrap();
    fs::write(root.join("user"), b"preserve").unwrap();
    assert!(remove_bound_contents(&root, original, &mut io::sink()).is_err());
    assert_eq!(fs::read(root.join("user")).unwrap(), b"preserve");
}

#[cfg(windows)]
#[test]
fn sharing_violation_and_junction_preserve_foreign_material() {
    use std::os::windows::fs::OpenOptionsExt;
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("work");
    fs::create_dir(&root).unwrap();
    let id = DirectoryIdentity::read(&root).unwrap();
    let locked = root.join("locked");
    fs::write(&locked, b"busy").unwrap();
    let file = fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(&locked)
        .unwrap();
    assert!(remove_bound_contents(&root, id, &mut io::sink()).is_err());
    drop(file);
    remove_bound_contents(&root, id, &mut io::sink()).unwrap();
    assert!(!locked.exists());
    fs::create_dir(temp.path().join("outside")).unwrap();
    let protected = temp.path().join("outside/file");
    fs::write(&protected, b"keep").unwrap();
    assert!(
        std::process::Command::new("cmd.exe")
            .current_dir(temp.path())
            .args(["/d", "/c", "mklink", "/J", r"work\redirect", "outside"])
            .output()
            .unwrap()
            .status
            .success()
    );
    assert!(remove_bound_contents(&root, id, &mut io::sink()).is_err());
    assert_eq!(fs::read(&protected).unwrap(), b"keep");
}

#[test]
fn nested_repository_blocks_all_deletions_before_first_progress() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("work");
    fs::create_dir(&root).unwrap();
    let id = DirectoryIdentity::read(&root).unwrap();
    fs::write(root.join("a"), "keep sibling").unwrap();
    fs::create_dir_all(root.join("z/.git/objects")).unwrap();
    fs::write(root.join("z/.git/objects/local"), "unpublished").unwrap();
    let mut report = Vec::new();
    assert!(remove_bound_contents(&root, id, &mut report).is_err());
    assert!(report.is_empty());
    assert_eq!(fs::read(root.join("a")).unwrap(), b"keep sibling");
    assert_eq!(
        fs::read(root.join("z/.git/objects/local")).unwrap(),
        b"unpublished"
    );
}
