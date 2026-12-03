#![cfg(test)]
use super::*;
#[cfg(unix)]
use std::{io::Read, os::unix::process::CommandExt};

#[cfg(unix)]
#[test]
fn live_tilt_normal_close_preserves_owner_until_forced_group_reap() {
    assert_owned_group_close(false);
}

#[cfg(unix)]
#[test]
fn exited_tilt_leader_keeps_descendants_owned_until_forced_group_reap() {
    assert_owned_group_close(true);
}

#[cfg(unix)]
fn assert_owned_group_close(leader_exits: bool) {
    let root = tempfile::tempdir().unwrap();
    let mut spec = crate::workspace_tilt::tests::fixture(root.path(), "tilt-close");
    let path = ownership::owner_path(&spec.runtime_root, &spec.bindings[0]);
    spec.directory = path.parent().unwrap().join("close-generation");
    fs::create_dir_all(&spec.directory).unwrap();
    let owner = ownership::claim(&spec, &path).unwrap();
    ownership::prepare(&owner, &spec).unwrap();
    let mut command = Command::new("/bin/sh");
    let script = if leader_exits {
        "/bin/sh -c \"trap '' INT TERM; printf ready; while :; do sleep 1; done\" & exit 0"
    } else {
        "trap '' INT TERM; printf ready; while :; do sleep 1; done"
    };
    command
        .args(["-c", script])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .process_group(0);
    let mut child = command.spawn().unwrap();
    let mut ready = [0; 5];
    child.stdout.take().unwrap().read_exact(&mut ready).unwrap();
    ownership::record_pid(&owner, child.id()).unwrap();
    if leader_exits {
        child.wait().unwrap();
    }
    let mut session = Session {
        tilt_binary: spec.tilt_binary,
        child,
        port: 1,
        directory: spec.directory,
        resources: vec![],
        peak_rss: 0,
        peak_generation: None,
        started_at: Instant::now(),
        readers: Vec::new(),
        owner,
    };
    let pending = close_child_until(
        &mut session,
        CloseMode::Normal,
        Instant::now() + Duration::from_millis(100),
    );
    let before_force =
        serde_json::to_value(session.owner.verified_snapshot().unwrap().value).unwrap();
    let alive = session.child.try_wait().unwrap().is_none();
    let forced = close_child(&mut session, CloseMode::Force);
    assert_eq!(&ready, b"ready");
    assert!(!pending.unwrap());
    assert_eq!(alive, !leader_exits);
    assert_eq!(before_force["phase"], "spawned");
    assert!(forced.unwrap());
    assert!(session.child.try_wait().unwrap().is_some());
    ownership::stopped(&session.owner).unwrap();
    assert!(!ownership::recorded(&path));
}

#[test]
fn busy_tilt_owner_returns_pending_without_waiting_for_other_grace() {
    let _owner = SESSIONS.lock().unwrap();
    let start = Instant::now();
    assert!(sessions_for_close(CloseMode::Normal).unwrap().is_none());
    assert!(start.elapsed() < Duration::from_millis(100));
}

#[cfg(unix)]
#[test]
fn stopped_child_retains_tilt_owner_while_its_reader_is_pending() {
    use std::sync::mpsc;
    struct PendingReader(mpsc::Receiver<()>);
    impl Read for PendingReader {
        fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
            self.0.recv().unwrap();
            Ok(0)
        }
    }
    let root = tempfile::tempdir().unwrap();
    let mut spec = crate::workspace_tilt::tests::fixture(root.path(), "reader-close");
    let path = ownership::owner_path(&spec.runtime_root, &spec.bindings[0]);
    spec.directory = path.parent().unwrap().join("reader-generation");
    fs::create_dir_all(&spec.directory).unwrap();
    let owner = ownership::claim(&spec, &path).unwrap();
    ownership::prepare(&owner, &spec).unwrap();
    let mut child = Command::new("/bin/sh")
        .args(["-c", "exit 0"])
        .process_group(0)
        .spawn()
        .unwrap();
    ownership::record_pid(&owner, child.id()).unwrap();
    child.wait().unwrap();
    let (release, waiting) = mpsc::channel();
    let reader = crate::runtime_log::Drain::start(
        PendingReader(waiting),
        spec.directory.join("reader.log"),
        serde_json::json!({"attemptId":"reader-close"}),
    );
    let mut session = Session {
        tilt_binary: spec.tilt_binary,
        child,
        port: 1,
        directory: spec.directory,
        resources: vec![],
        peak_rss: 0,
        peak_generation: None,
        started_at: Instant::now(),
        owner,
        readers: vec![reader],
    };
    let pending = close_child_until(
        &mut session,
        CloseMode::Normal,
        Instant::now() + Duration::from_millis(20),
    );
    let still_owned = ownership::recorded(&path);
    release.send(()).unwrap();
    let closed = close_child_until(
        &mut session,
        CloseMode::Normal,
        Instant::now() + Duration::from_secs(2),
    );
    assert!(!pending.unwrap());
    assert!(still_owned);
    assert!(closed.unwrap());
    assert!(session.readers[0].failure().is_none());
    ownership::stopped(&session.owner).unwrap();
}
