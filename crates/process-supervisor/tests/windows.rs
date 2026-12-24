#![cfg(test)]
#![cfg(windows)]
use process_supervisor::{Launch, child_exited, forced_exit, spawn};
use std::{
    env, fs,
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

fn command(case: &str) -> Command {
    let mut cmd = Command::new(env::current_exe().unwrap());
    cmd.args(["--exact", case])
        .stdout(Stdio::null())
        .stdin(Stdio::null());
    cmd
}

fn until(mut ready: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !ready() {
        assert!(Instant::now() < deadline);
        thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn job_still_owns_immediate_grandchild_after_parent_exits() {
    let case = "job_still_owns_immediate_grandchild_after_parent_exits";
    if let Some(marker) = env::var_os("SDABLE_JOB_LEAF") {
        fs::write(marker, std::process::id().to_string()).unwrap();
        thread::sleep(Duration::from_secs(30));
        return;
    }
    if let Some(marker) = env::var_os("SDABLE_JOB_MIDDLE") {
        let child = command(case)
            .env("SDABLE_JOB_LEAF", marker)
            .spawn()
            .unwrap();
        drop(child);
        return;
    }
    let root = tempfile::tempdir().unwrap();
    let marker = root.path().join("leaf");
    let Launch::Started(mut parent, group) =
        spawn(command(case).env("SDABLE_JOB_MIDDLE", &marker)).unwrap()
    else {
        panic!("launch failed")
    };
    until(|| child_exited(&parent).unwrap() && marker.exists());
    assert!(parent.wait().unwrap().success());
    assert!(!group.is_empty().unwrap());
    assert!(!group.force(Instant::now()).unwrap());
    assert!(!group.is_empty().unwrap());
    assert!(
        group
            .force(Instant::now() + Duration::from_secs(5))
            .unwrap()
    );
    assert!(group.is_empty().unwrap());
    assert!(group.force(Instant::now()).unwrap());
}

#[test]
fn explicit_force_is_scoped_to_one_job() {
    let case = "explicit_force_is_scoped_to_one_job";
    if env::var_os("SDABLE_JOB_SLEEP").is_some() {
        thread::sleep(Duration::from_secs(30));
        return;
    }
    let mut cmd = command(case);
    cmd.env("SDABLE_JOB_SLEEP", "1");
    let Launch::Started(mut first, group) = spawn(&mut cmd).unwrap() else {
        panic!("launch failed")
    };
    let Launch::Started(mut other, second) = spawn(&mut cmd).unwrap() else {
        panic!("launch failed")
    };
    assert!(
        group
            .force(Instant::now() + Duration::from_secs(5))
            .unwrap()
    );
    assert!(forced_exit(first.wait().unwrap()));
    assert!(!child_exited(&other).unwrap());
    assert!(
        second
            .force(Instant::now() + Duration::from_secs(5))
            .unwrap()
    );
    assert!(forced_exit(other.wait().unwrap()));
}

#[test]
fn registration_precedes_business_execution() {
    use process_supervisor::{bind_suspended, suspend};
    use std::os::windows::io::AsHandle;
    if let Some(path) = env::var_os("SDABLE_ACTIVATION_TEST") {
        fs::write(path, b"activated").unwrap();
        return;
    }
    let root = tempfile::tempdir().unwrap();
    let marker = root.path().join("activation");
    let mut cmd = command("registration_precedes_business_execution");
    cmd.env("SDABLE_ACTIVATION_TEST", &marker);
    suspend(&mut cmd);
    let mut child = cmd.spawn().unwrap();
    let (group, activation) = bind_suspended(child.as_handle()).unwrap();
    assert_eq!(group.leader(), child.id());
    thread::sleep(Duration::from_millis(150));
    assert!(!marker.exists());
    let created = group.leader_start().unwrap();
    assert!(created > 0);
    assert_eq!(group.leader_start().unwrap(), created);
    assert!(!group.is_empty().unwrap());
    activation.resume().unwrap();
    assert!(child.wait().unwrap().success());
    assert_eq!(fs::read(marker).unwrap(), b"activated");
    until(|| group.is_empty().unwrap());
}

#[test]
#[ignore = "requires the linked desktop Job watcher"]
fn receipt_survives_launcher_and_leader_exit() {
    use process_supervisor::{Group, bind_suspended, suspend};
    use std::os::windows::io::AsHandle;
    let root = tempfile::tempdir().unwrap();
    let marker = root.path().join("leaf");
    let mut cmd = command("job_still_owns_immediate_grandchild_after_parent_exits");
    cmd.env("SDABLE_JOB_MIDDLE", &marker);
    suspend(&mut cmd);
    let mut parent = cmd.spawn().unwrap();
    let pid = parent.id();
    let (group, activation) = bind_suspended(parent.as_handle()).unwrap();
    let mut watcher = Command::new(env::var_os("SDABLE_TEST_DESKTOP_BIN").unwrap());
    watcher.arg("--sdable-job-watch");
    let receipt = group.persistent_receipt(watcher).unwrap();
    assert!(Group::reopen(pid + 1, &receipt, true).is_err());
    assert!(Group::reopen(pid, "win-job-v1", true).is_err());
    assert!(!marker.exists());
    activation.resume().unwrap();
    until(|| child_exited(&parent).unwrap() && marker.exists());
    assert!(parent.wait().unwrap().success());
    drop(parent);
    drop(group);
    let recovered = Group::reopen(pid, &receipt, true).unwrap().unwrap();
    let leaf: u32 = fs::read_to_string(&marker).unwrap().parse().unwrap();
    let birth = process_supervisor::live_birth(leaf).unwrap().unwrap();
    let members = recovered.members().unwrap();
    // A Windows console helper may also belong to the Job. Match the actual
    // grandchild by both PID and creation time, and exclude the exited leader.
    assert!(members.contains(&(leaf, birth)));
    let samples = recovered.usage().unwrap();
    let sample = samples.iter().find(|row| row.pid == leaf).unwrap();
    assert_eq!(sample.created, birth);
    assert!(sample.rss_bytes > 0 && !sample.name.is_empty() && sample.cpu_cores.is_finite());
    assert!(!members.iter().any(|(member, _)| *member == pid));
    assert!(
        recovered
            .force(Instant::now() + Duration::from_secs(5))
            .unwrap()
    );
    assert!(recovered.is_empty().unwrap());
    assert_eq!(process_supervisor::live_birth(leaf).unwrap(), None);
}

#[test]
fn losing_launch_handles_before_keeper_registration_reaps_the_suspended_child() {
    use process_supervisor::{bind_suspended, suspend};
    use std::os::windows::io::AsHandle;
    let root = tempfile::tempdir().unwrap();
    let marker = root.path().join("unexpected");
    let mut cmd = command("registration_precedes_business_execution");
    cmd.env("SDABLE_ACTIVATION_TEST", &marker);
    suspend(&mut cmd);
    let mut child = cmd.spawn().unwrap();
    drop(bind_suspended(child.as_handle()).unwrap());
    until(|| child_exited(&child).unwrap());
    // Closing the last Job handle can terminate a suspended process with code zero.
    child.wait().unwrap();
    assert_eq!(process_supervisor::live_birth(child.id()).unwrap(), None);
    assert!(!marker.exists());
}
