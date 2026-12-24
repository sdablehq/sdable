#![cfg(test)]
use super::*;
use std::process::Stdio;

pub(super) fn spawn(owners: &AcpProcessOwners, body: &str) -> Arc<AcpProcess> {
    spawn_for_session(owners, body, "")
}

fn spawn_for_session(owners: &AcpProcessOwners, body: &str, session_id: &str) -> Arc<AcpProcess> {
    let mut command = Command::new("/bin/sh");
    command
        .args(["-c", body])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    owners
        .spawn(
            &mut command,
            "fixture",
            session_id,
            provider_definition(AcpProviderId::Custom).local,
        )
        .unwrap()
        .0
}

#[test]
fn session_owner_stops_orphaned_process_without_touching_other_session() {
    let owners = AcpProcessOwners::default();
    let first = spawn_for_session(&owners, "cat >/dev/null", "first");
    let second = spawn_for_session(&owners, "cat >/dev/null", "second");
    drop(first);
    owners.stop_session("first", |_| Ok(())).unwrap();
    assert_eq!(owners.unsettled_count().unwrap(), 1);
    assert!(!second.is_settled());
    owners.shutdown(Duration::from_secs(2)).unwrap();
}

#[test]
fn eof_waits_for_actual_exit_and_releases_successful_owner() {
    let owners = AcpProcessOwners::default();
    let process = spawn(&owners, "cat >/dev/null; sleep 0.12; exit 0");
    assert_eq!(owners.unsettled_count().unwrap(), 1);
    owners.fence().unwrap();
    let start = Instant::now();
    owners.shutdown(Duration::from_secs(2)).unwrap();
    assert!(start.elapsed() >= Duration::from_millis(100));
    assert!(
        process
            .child
            .lock()
            .unwrap()
            .as_mut()
            .unwrap()
            .try_wait()
            .unwrap()
            .unwrap()
            .success()
    );
    assert_eq!(owners.unsettled_count().unwrap(), 0);
}

#[cfg(target_os = "macos")]
#[test]
fn stubborn_acp_connection_requires_explicit_force_after_eof_grace() {
    let owners = AcpProcessOwners::default();
    let process = spawn(&owners, "sleep 30");
    let normal = owners
        .close_group(
            None,
            None,
            None,
            Instant::now() + Duration::from_millis(20),
            None,
        )
        .unwrap();
    assert_eq!(normal.remaining.len(), 1);
    assert!(!process.is_settled());
    assert!(!process.is_open());
    let forced = owners
        .close_group(
            None,
            Some(&normal),
            Some(&normal.remaining),
            Instant::now() + Duration::from_secs(2),
            None,
        )
        .unwrap();
    assert!(forced.remaining.is_empty());
    assert_eq!(owners.unsettled_count().unwrap(), 0);
}

#[test]
fn abnormal_exit_rejects_once_then_explicit_retry_reports_reaped_connection() {
    let owners = AcpProcessOwners::default();
    let process = spawn(&owners, "cat >/dev/null; exit 7");
    assert!(
        owners
            .shutdown(Duration::from_secs(2))
            .unwrap_err()
            .as_error()
            .to_string()
            .contains("abnormally")
    );
    assert_eq!(owners.unsettled_count().unwrap(), 1);
    owners.shutdown(Duration::from_secs(1)).unwrap();
    assert_eq!(
        process
            .child
            .lock()
            .unwrap()
            .as_mut()
            .unwrap()
            .try_wait()
            .unwrap()
            .unwrap()
            .code(),
        Some(7)
    );
    assert_eq!(owners.unsettled_count().unwrap(), 0);
}

#[test]
fn fence_rejects_new_registration_and_can_be_released_without_ever_used_lock() {
    let owners = AcpProcessOwners::default();
    owners.fence().unwrap();
    let mut command = Command::new("/bin/sh");
    command.args(["-c", "exit 0"]);
    assert!(
        owners
            .spawn(
                &mut command,
                "fixture",
                "",
                provider_definition(AcpProviderId::Custom).local
            )
            .is_err()
    );
    assert_eq!(owners.unsettled_count().unwrap(), 0);
    owners.resume_admission();
    spawn(&owners, "cat >/dev/null");
    owners.shutdown(Duration::from_secs(2)).unwrap();
    owners.resume_admission();
    spawn(&owners, "cat >/dev/null");
    owners.shutdown(Duration::from_secs(2)).unwrap();
    assert_eq!(owners.unsettled_count().unwrap(), 0);
}

#[test]
fn all_children_receive_eof_before_waiting_and_dropping_caches_keeps_owner() {
    let owners = AcpProcessOwners::default();
    let slow = spawn(&owners, "cat >/dev/null; sleep 0.2");
    let fast = spawn(&owners, "cat >/dev/null");
    drop(slow);
    let normal = owners.request_close(Duration::from_millis(40)).unwrap();
    assert_eq!(normal.pending.len(), 1);
    assert!(fast.settled.load(Ordering::Acquire));
    assert_eq!(owners.unsettled_count().unwrap(), 1);
    owners.shutdown(Duration::from_secs(1)).unwrap();
}

#[test]
fn busy_input_writer_cannot_make_shutdown_deadline_unbounded() {
    let owners = AcpProcessOwners::default();
    let process = spawn(&owners, "cat >/dev/null");
    let writer = process.stdin.lock().unwrap();
    let start = Instant::now();
    assert!(
        owners
            .shutdown(Duration::from_millis(30))
            .unwrap_err()
            .as_error()
            .to_string()
            .contains("unconfirmed")
    );
    assert!(start.elapsed() < Duration::from_secs(1));
    assert_eq!(owners.unsettled_count().unwrap(), 1);
    drop(writer);
    owners.shutdown(Duration::from_secs(2)).unwrap();
}

#[cfg(target_os = "macos")]
#[test]
fn interrupted_launch_rollback_reaps_without_notifying_and_releases_the_session() {
    let owners = AcpProcessOwners::default();
    let mut process = spawn_for_session(&owners, "exec sleep 20", "retry");
    {
        let mut state = owners.state.lock().unwrap();
        state.processes.clear();
        Arc::get_mut(&mut process).unwrap().startup_rollback = true;
        state.processes.push(Arc::clone(&process));
    }
    process.prepare_normal().unwrap();
    process.request_normal().unwrap();
    process
        .observe_until(Instant::now() + Duration::from_secs(3))
        .unwrap();
    assert!(process.is_settled());
    assert!(!process.close_notified.load(Ordering::Acquire));
    assert!(
        process
            .facts
            .lock()
            .unwrap()
            .child_status
            .is_some_and(|status| !status.success())
    );
    let next = spawn_for_session(&owners, "cat >/dev/null", "retry");
    owners.shutdown(Duration::from_secs(2)).unwrap();
    assert!(next.is_settled());
}
