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
    assert!(sample.rss_bytes > 0 && !sample.name.is_empty());
    assert!(!members.iter().any(|(member, _)| *member == pid));
    let observer = Group::reopen(pid, &receipt, false).unwrap().unwrap();
    assert_eq!(
        observer.request_force().unwrap_err().kind(),
        std::io::ErrorKind::PermissionDenied
    );
    recovered.request_force().unwrap();
    // A caller that arrives with no budget may finish only after the leaf exits.
    if recovered.force(Instant::now()).unwrap() {
        assert_ne!(process_supervisor::live_birth(leaf).unwrap(), Some(birth));
    }
    drop(recovered);
    let recovered = Group::reopen(pid, &receipt, true).unwrap().unwrap();
    recovered.request_force().unwrap();
    assert!(
        recovered
            .force(Instant::now() + Duration::from_secs(5))
            .unwrap()
    );
    assert!(recovered.is_empty().unwrap());
    assert!(observer.is_empty().unwrap());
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

#[test]
fn worker_does_not_pass_incoming_pipes_to_long_lived_services() {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Foundation::{GetHandleInformation, HANDLE_FLAG_INHERIT};
    let case = "worker_does_not_pass_incoming_pipes_to_long_lived_services";
    if env::var_os("SDABLE_PIPE_TEST").is_some() {
        process_supervisor::isolate_standard_pipes().unwrap();
        for handle in [
            std::io::stdin().as_raw_handle(),
            std::io::stdout().as_raw_handle(),
            std::io::stderr().as_raw_handle(),
        ] {
            let mut flags = 0;
            assert_ne!(unsafe { GetHandleInformation(handle, &mut flags) }, 0);
            assert_eq!(flags & HANDLE_FLAG_INHERIT, 0);
        }
        println!("still writable");
        return;
    }
    let output = command(case)
        .env("SDABLE_PIPE_TEST", "1")
        .arg("--nocapture")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    assert!(
        String::from_utf8(output.stdout)
            .unwrap()
            .contains("still writable")
    );
}

#[test]
fn listener_must_be_loopback_and_owned_by_this_live_job() {
    use std::net::TcpListener;
    if let Some(marker) = env::var_os("SDABLE_JOB_LISTENER") {
        let socket = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        fs::write(marker, socket.local_addr().unwrap().port().to_string()).unwrap();
        thread::sleep(Duration::from_secs(30));
        return;
    }
    let root = tempfile::tempdir().unwrap();
    let marker = root.path().join("ready");
    let foreign = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let mut cmd = command("listener_must_be_loopback_and_owned_by_this_live_job");
    cmd.env("SDABLE_JOB_LISTENER", &marker);
    let Launch::Started(mut child, group) = spawn(&mut cmd).unwrap() else {
        panic!("job launch failed")
    };
    let port = || fs::read_to_string(&marker).ok()?.parse::<u16>().ok();
    until(|| port().is_some());
    let (pid, start, path) = group.listener_image(port().unwrap()).unwrap().unwrap();
    assert_eq!(pid, child.id());
    assert_eq!(Some(start), process_supervisor::live_birth(pid).unwrap());
    assert_eq!(
        path.canonicalize().unwrap(),
        env::current_exe().unwrap().canonicalize().unwrap()
    );
    assert!(
        group
            .listener_image(foreign.local_addr().unwrap().port())
            .is_err()
    );
    assert!(group.verify_visible_window(pid, start, 0).is_err());
    assert!(group.verify_visible_window(pid, start + 1, 1).is_err());
    assert!(
        process_supervisor::private_pipe_ready(std::path::Path::new("untrusted"), &mut child)
            .is_err()
    );
    group
        .force(Instant::now() + Duration::from_secs(5))
        .unwrap();
    child.wait().unwrap();
    assert!(group.listener_image(port().unwrap()).unwrap().is_none());
}
