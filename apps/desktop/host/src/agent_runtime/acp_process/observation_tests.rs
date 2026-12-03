#![cfg(test)]
use super::*;
use crate::process_observation::{observe, tests::with_failure};
use std::io::BufRead;

struct Cleanup(Arc<AcpProcessOwners>);
impl Drop for Cleanup {
    fn drop(&mut self) {
        let _ = self.0.force_close(Duration::from_secs(2));
    }
}

fn exited(pid: u32) {
    let deadline = Instant::now() + Duration::from_secs(2);
    while observe(pid as i32).unwrap().unwrap().status != libc::SZOMB {
        assert!(Instant::now() < deadline);
        thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn final_fork_after_eof_keeps_root_identity_until_reparented_child_ends() {
    let owners = Arc::new(AcpProcessOwners::default());
    let _cleanup = Cleanup(Arc::clone(&owners));
    let directory = tempfile::tempdir().unwrap();
    let release = directory.path().join("release");
    let mut command = Command::new("/bin/sh");
    command
        .args([
            "-c",
            "cat >/dev/null; (while [ ! -f \"$1\" ]; do sleep 0.01; done) & echo $!; exit 0",
            "fixture",
        ])
        .arg(&release)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let (process, stdout, _stderr) = owners
        .spawn(
            &mut command,
            "final fork",
            "",
            provider_definition(AcpProviderId::Custom).local,
        )
        .unwrap();
    let original = observe(process.pid as i32).unwrap().unwrap().identity;
    process.prepare_normal().unwrap();
    process.request_normal().unwrap();
    process.observe_once().unwrap();
    let mut line = String::new();
    BufReader::new(stdout).read_line(&mut line).unwrap();
    let child: i32 = line.trim().parse().unwrap();
    exited(process.pid);
    process.observe_once().unwrap();
    assert_eq!(
        observe(process.pid as i32).unwrap().unwrap().identity,
        original
    );
    assert_eq!(observe(child).unwrap().unwrap().parent, 1);
    assert!(process.facts.lock().unwrap().child_status.is_none());
    std::fs::write(release, b"release the reparented child").unwrap();
    owners.shutdown(Duration::from_secs(2)).unwrap();
    assert!(process.is_settled());
    assert!(observe(process.pid as i32).unwrap().is_none());
}

#[test]
fn observation_failure_preserves_anchor_and_explicit_retry_settles_same_owner() {
    const CHILD: &str = "SDABLE_PROCESS_OBSERVATION_DIAGNOSTIC_CHILD";
    if std::env::var_os(CHILD).is_none() {
        let result = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "agent_runtime::acp_process::observation_tests::observation_failure_preserves_anchor_and_explicit_retry_settles_same_owner", "--nocapture"])
            .env(CHILD, "1").output().unwrap();
        assert!(
            result.status.success(),
            "{}\n{}",
            String::from_utf8_lossy(&result.stdout),
            String::from_utf8_lossy(&result.stderr)
        );
        print!("{}", String::from_utf8_lossy(&result.stdout));
        return;
    }
    let diagnostics = tempfile::tempdir().unwrap();
    crate::runtime_log::host_diagnostics::install(
        diagnostics.path().to_owned(),
        "process-observation-test",
    )
    .unwrap();
    let owners = Arc::new(AcpProcessOwners::default());
    let _cleanup = Cleanup(Arc::clone(&owners));
    let process = super::tests::spawn(&owners, "cat >/dev/null; exit 0");
    let original = observe(process.pid as i32).unwrap().unwrap().identity;
    let first = with_failure(process.pid as i32, libc::EPERM, || {
        owners
            .close_group(
                None,
                None,
                None,
                Instant::now() + Duration::from_secs(1),
                None,
            )
            .unwrap()
    });
    assert_eq!(first.remaining.len(), 1);
    assert_eq!(
        first.remaining[0].phase,
        AcceptClosingPhase::ResourceVerification
    );
    let failure = process.facts.lock().unwrap().failure.clone().unwrap();
    assert_eq!(
        failure.error_id().unwrap(),
        first.remaining[0].diagnostic.as_ref().unwrap()["data"]["errorId"]
    );
    let wire =
        serde_json::to_value(crate::response::CommandError::Failure(failure.clone())).unwrap();
    assert_eq!(wire["data"]["errorId"], failure.error_id().unwrap());
    assert!(
        wire["data"]["sources"]
            .as_array()
            .unwrap()
            .iter()
            .any(|s| s["rawOsError"] == libc::EPERM)
    );
    exited(process.pid);
    assert_eq!(
        observe(process.pid as i32).unwrap().unwrap().identity,
        original
    );
    assert!(process.facts.lock().unwrap().child_status.is_none());
    let retry = owners
        .close_group(
            None,
            Some(&first),
            None,
            Instant::now() + Duration::from_secs(2),
            None,
        )
        .unwrap();
    assert!(retry.remaining.is_empty());
    assert!(process.is_settled());
    assert!(process.facts.lock().unwrap().failure.is_none());
    assert!(!process.facts.lock().unwrap().failed_attempts.is_empty());
    let batch = crate::runtime_log::host_diagnostics::read(None);
    let record: Value = batch
        .content
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).unwrap())
        .find(|record| record["data"]["errorId"] == failure.error_id().unwrap())
        .unwrap();
    assert_eq!(record["code"], wire["code"]);
    assert_eq!(record["data"]["sources"], wire["data"]["sources"]);
    for key in [
        "instanceId",
        "observationId",
        "phase",
        "connection",
        "operation",
    ] {
        assert_eq!(record["data"]["context"][key], wire["data"]["context"][key]);
        assert!(!record["data"]["context"][key].is_null());
    }
    println!(
        "{}",
        json!({"case":"observation-failure-retry", "instanceId":process.instance_id,
        "errorId":failure.error_id(), "phase":first.remaining[0].phase,
        "rawOsError":libc::EPERM, "originalIdentityHeld":true,
        "settledAfterExplicitRetry":process.is_settled(), "originalDiagnosticRetained":true})
    );
    assert!(
        owners
            .close_group(None, Some(&retry), None, Instant::now(), None)
            .unwrap()
            .remaining
            .is_empty()
    );
}

#[test]
fn force_still_closes_readable_members_when_another_member_cannot_be_observed() {
    let owners = Arc::new(AcpProcessOwners::default());
    let _cleanup = Cleanup(Arc::clone(&owners));
    let mut command = Command::new("/bin/sh");
    command
        .args([
            "-c",
            "sleep 30 & echo $!; sleep 30 & echo $!; cat >/dev/null; exit 0",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let (process, stdout, _stderr) = owners
        .spawn(
            &mut command,
            "partial force",
            "",
            provider_definition(AcpProviderId::Custom).local,
        )
        .unwrap();
    let mut reader = BufReader::new(stdout);
    let mut line = String::new();
    reader.read_line(&mut line).unwrap();
    let unreadable: i32 = line.trim().parse().unwrap();
    line.clear();
    reader.read_line(&mut line).unwrap();
    let readable: i32 = line.trim().parse().unwrap();
    let first = with_failure(unreadable, libc::EIO, || {
        let first = owners
            .close_group(None, None, None, Instant::now(), None)
            .unwrap();
        exited(process.pid);
        let forced = owners
            .close_group(
                None,
                Some(&first),
                Some(&first.remaining),
                Instant::now() + Duration::from_secs(1),
                None,
            )
            .unwrap();
        assert!(!forced.remaining.is_empty());
        forced
    });
    assert_ne!(observe(unreadable).unwrap().unwrap().status, libc::SZOMB);
    assert!(
        process.facts.lock().unwrap().force_started,
        "the explicit request must reach its original owner"
    );
    let deadline = Instant::now() + Duration::from_secs(1);
    while observe(readable)
        .unwrap()
        .is_some_and(|member| member.status != libc::SZOMB)
    {
        assert!(
            Instant::now() < deadline,
            "independent verified member did not exit after authorized force"
        );
        thread::sleep(Duration::from_millis(5));
    }
    assert!(process.facts.lock().unwrap().child_status.is_none());
    let normal_retry = owners
        .close_group(None, Some(&first), None, Instant::now(), None)
        .unwrap();
    let complete = owners
        .close_group(
            None,
            Some(&normal_retry),
            Some(&normal_retry.remaining),
            Instant::now() + Duration::from_secs(2),
            None,
        )
        .unwrap();
    assert!(complete.remaining.is_empty());
}
