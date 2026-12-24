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
        fs::write(marker, b"started").unwrap();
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
