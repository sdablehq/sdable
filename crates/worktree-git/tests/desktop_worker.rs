#![cfg(test)]
use std::{fs, process::Command};
use worktree_git::DirectoryIdentity;

#[test]
#[ignore = "requires a linked desktop host"]
fn actual_worker_requires_current_receipt_and_reports_removal() {
    let host = std::env::var_os("SDABLE_TEST_DESKTOP_BIN").unwrap();
    let temporary = tempfile::tempdir().unwrap();
    let work = temporary.path().canonicalize().unwrap().join("测试 工作树");
    fs::create_dir(&work).unwrap();
    let (device, file) = DirectoryIdentity::read(&work).unwrap().local().unwrap();
    let common = work.parent().unwrap().join("common");
    let admin = common.join("worktrees/first");
    fs::create_dir_all(&admin).unwrap();
    let marker = format!("gitdir: {}", admin.display());
    fs::write(admin.join("HEAD"), "ref: refs/heads/test").unwrap();
    fs::write(admin.join("commondir"), "../..").unwrap();
    fs::write(admin.join("gitdir"), work.join(".git").to_str().unwrap()).unwrap();
    let receipt = worktree_git::Receipt {
        path: work.clone(),
        common_dir: common,
        branch: "test".into(),
        head: None,
        workspace: Some(DirectoryIdentity::read(&work).unwrap()),
        registration: Some(DirectoryIdentity::read(&admin).unwrap()),
    };
    let run = |id: u128| {
        let mut command = Command::new(&host);
        command
            .arg("--sdable-cleanup-worker")
            .arg(&work)
            .arg(device.to_string())
            .arg(id.to_string());
        if cfg!(windows) {
            command.arg(
                serde_json::to_string(&worktree_git::Removal {
                    receipt: receipt.clone(),
                    checkout_head: "ref: refs/heads/test".into(),
                    operation: worktree_git::GitWorktreeOperation::None,
                })
                .unwrap(),
            );
        }
        command.output().unwrap()
    };
    fs::write(work.join(".git"), &marker).unwrap();
    fs::write(work.join("remove"), "temporary").unwrap();
    assert!(!run(file ^ 1).status.success());
    assert!(work.join("remove").exists());
    if cfg!(windows) {
        let loose = receipt.common_dir.join("refs/heads/test");
        fs::create_dir_all(loose.parent().unwrap()).unwrap();
        fs::write(&loose, "a".repeat(40)).unwrap();
        assert!(!run(file).status.success());
        assert!(work.join("remove").exists());
        fs::remove_file(loose).unwrap();
        let packed = receipt.common_dir.join("packed-refs");
        fs::write(&packed, format!("{} refs/heads/test\n", "a".repeat(40))).unwrap();
        assert!(!run(file).status.success());
        assert!(work.join("remove").exists());
        fs::remove_file(packed).unwrap();
        fs::write(admin.join("locked"), "busy").unwrap();
        assert!(!run(file).status.success());
        assert!(work.join("remove").exists());
        fs::remove_file(admin.join("locked")).unwrap();
        fs::write(work.join(".git"), "gitdir: elsewhere").unwrap();
        assert!(!run(file).status.success());
        assert!(work.join("remove").exists());
        fs::write(work.join(".git"), &marker).unwrap();
    }
    let output = run(file);
    assert!(output.status.success(), "{:?}", output.stderr);
    let result: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(result["successful_deletions"], 1);
    assert!(!work.join("remove").exists());
    assert_eq!(fs::read_to_string(work.join(".git")).unwrap(), marker);
}
