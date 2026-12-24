#![cfg(test)]
use std::{fs, process::Command};
use worktree_git::DirectoryIdentity;

#[test]
#[ignore = "requires a linked desktop host"]
fn actual_worker_requires_current_receipt_and_reports_removal() {
    let host = std::env::var_os("SDABLE_TEST_DESKTOP_BIN").unwrap();
    let temporary = tempfile::tempdir().unwrap();
    let work = temporary.path().join("测试 工作树");
    fs::create_dir(&work).unwrap();
    let (device, file) = DirectoryIdentity::read(&work).unwrap().local().unwrap();
    let run = |id: u128| {
        Command::new(&host)
            .arg("--sdable-cleanup-worker")
            .arg(&work)
            .arg(device.to_string())
            .arg(id.to_string())
            .output()
            .unwrap()
    };
    fs::write(work.join(".git"), "preserve").unwrap();
    fs::write(work.join("remove"), "temporary").unwrap();
    assert!(!run(file ^ 1).status.success());
    assert!(work.join("remove").exists());
    let output = run(file);
    assert!(output.status.success(), "{:?}", output.stderr);
    let result: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(result["successful_deletions"], 1);
    assert!(!work.join("remove").exists());
    assert_eq!(fs::read_to_string(work.join(".git")).unwrap(), "preserve");
}
