#![cfg(test)]
use super::*;
use std::sync::mpsc;

#[cfg(target_os = "macos")]
#[test]
fn busy_child_does_not_delay_exit_intent_or_other_connection_eof() {
    let owners = Arc::new(AcpProcessOwners::default());
    let refuser = super::tests::spawn(&owners, "cat >/dev/null; while :; do sleep 1; done");
    let other = super::tests::spawn(&owners, "cat >/dev/null; exit 0");
    let held_child = refuser.child.lock().unwrap();
    let (begun, observed) = mpsc::channel();
    let beginning = Arc::clone(&owners);
    let begin = thread::spawn(move || begun.send(beginning.begin_exit()).unwrap());
    observed
        .recv_timeout(Duration::from_millis(200))
        .expect("exit intent must not wait for a held Child lock")
        .unwrap();
    begin.join().unwrap();

    let start = Instant::now();
    let normal = owners.request_close(Duration::from_millis(30)).unwrap();
    assert!(start.elapsed() < Duration::from_secs(1));
    assert!(
        normal
            .pending
            .iter()
            .any(|p| p.contains(&refuser.pid.to_string()))
    );
    assert!(
        !other.is_open(),
        "independent ACP connection must receive EOF"
    );
    assert!(owners.unsettled_count().unwrap() >= 1);

    let legacy = owners.shutdown(Duration::from_millis(20)).unwrap_err();
    assert!(legacy.as_error().to_string().contains("unconfirmed"));
    assert!(!refuser.is_settled());
    let force_start = Instant::now();
    let still_busy = owners.force_close(Duration::from_millis(40)).unwrap();
    assert!(force_start.elapsed() < Duration::from_secs(1));
    assert!(!still_busy.pending.is_empty());
    let remaining = refuser.remaining().unwrap().unwrap();
    assert_eq!(remaining.instance_id, refuser.instance_id);
    assert!(
        remaining.diagnostic.is_none(),
        "a held Child lock is pending, not a lost zombie identity"
    );
    assert!(!refuser.is_settled());
    drop(held_child);
    let forced = owners.force_close(Duration::from_secs(2)).unwrap();
    assert!(forced.pending.is_empty());
    assert_eq!(owners.unsettled_count().unwrap(), 0);
}

#[cfg(target_os = "macos")]
#[test]
fn explicit_force_waits_for_busy_owner_then_reaps_through_it() {
    let owners = Arc::new(AcpProcessOwners::default());
    let refuser = super::tests::spawn(&owners, "cat >/dev/null; while :; do sleep 1; done");
    owners.begin_exit().unwrap();
    let held_child = refuser.child.lock().unwrap();
    let normal_owner = Arc::clone(&owners);
    let normal = thread::spawn(move || normal_owner.request_close(Duration::from_millis(150)));
    thread::sleep(Duration::from_millis(20));
    let force_owner = Arc::clone(&owners);
    let force = thread::spawn(move || force_owner.force_close(Duration::from_secs(2)));
    let pending = normal.join().unwrap().unwrap();
    assert_eq!(pending.pending.len(), 1);
    drop(held_child);
    let forced = force.join().unwrap().unwrap();
    assert!(
        forced.pending.is_empty(),
        "force must retry after busy owner releases its permit"
    );
    assert_eq!(owners.unsettled_count().unwrap(), 0);
}

#[cfg(target_os = "macos")]
#[test]
fn explicit_force_retries_a_busy_owner_after_an_independent_owner_advances() {
    let owners = Arc::new(AcpProcessOwners::default());
    let busy = super::tests::spawn(&owners, "sleep 30");
    let independent = super::tests::spawn(&owners, "sleep 30");
    let normal = owners
        .close_group(None, None, None, Instant::now(), None)
        .unwrap();
    let permit = busy.advance.lock().unwrap();
    let advancing = Arc::clone(&owners);
    let forced = thread::spawn(move || {
        advancing
            .close_group(
                None,
                Some(&normal),
                Some(&normal.remaining),
                Instant::now() + Duration::from_secs(2),
                None,
            )
            .unwrap()
    });
    let deadline = Instant::now() + Duration::from_secs(1);
    while !independent.facts.lock().unwrap().force_started {
        assert!(
            Instant::now() < deadline,
            "busy owner must not deny independent force admission"
        );
        thread::sleep(Duration::from_millis(5));
    }
    drop(permit);
    let outcome = forced.join().unwrap();
    let busy_was_forced = busy.facts.lock().unwrap().force_started;
    let both_settled = busy.is_settled() && independent.is_settled();
    let _ = owners.force_close(Duration::from_secs(2));
    assert!(
        outcome.remaining.is_empty(),
        "{}",
        serde_json::to_value(outcome).unwrap()
    );
    assert!(busy_was_forced && both_settled);
}

#[cfg(target_os = "macos")]
#[test]
fn delayed_output_drain_does_not_starve_an_independent_force_close() {
    use std::io::{BufRead, BufReader};

    struct Cleanup {
        owners: Arc<AcpProcessOwners>,
        release: Option<mpsc::Sender<()>>,
    }
    impl Drop for Cleanup {
        fn drop(&mut self) {
            if let Some(release) = self.release.take() {
                let _ = release.send(());
            }
            let _ = self.owners.force_close(Duration::from_secs(3));
            let _ = self.owners.shutdown(Duration::from_secs(3));
        }
    }

    let owners = Arc::new(AcpProcessOwners::default());
    let (release, wait) = mpsc::channel();
    let mut cleanup = Cleanup {
        owners: Arc::clone(&owners),
        release: Some(release),
    };
    let mut command = Command::new("/bin/sh");
    command
        .args(["-c", "cat >/dev/null; exit 0"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let (draining, mut stdout, _stderr) = owners
        .spawn(
            &mut command,
            "delayed output fixture",
            "reader-held",
            provider_definition(AcpProviderId::Custom).local,
        )
        .unwrap();
    let (at_gate, reader_at_gate) = mpsc::channel();
    draining
        .start_reader(
            "acpIndependentForceReaderGate",
            move || {
                std::io::copy(&mut stdout, &mut std::io::sink()).map_err(ErrorInput::from)?;
                at_gate.send(()).map_err(ErrorInput::source)?;
                wait.recv().map_err(ErrorInput::source)
            },
            |_| {},
        )
        .unwrap();
    owners
        .close_group(
            Some(&["reader-held".into()]),
            None,
            None,
            Instant::now(),
            None,
        )
        .unwrap();
    reader_at_gate.recv_timeout(Duration::from_secs(2)).unwrap();
    let deadline = Instant::now() + Duration::from_secs(2);
    let original_status = loop {
        draining.observe_once().unwrap();
        let (resources, phase, status) = {
            let facts = draining.facts.lock().unwrap();
            (facts.resources_complete, facts.phase, facts.child_status)
        };
        if resources && phase == AcceptClosingPhase::OutputDrain {
            break status.expect("output drain follows actual Child reap");
        }
        assert!(
            Instant::now() < deadline,
            "first owner must reach output drain"
        );
        thread::sleep(Duration::from_millis(5));
    };
    assert!(original_status.success());
    assert!(!draining.facts.lock().unwrap().force_started);
    assert!(!draining.workers.readers_complete());

    let mut command = Command::new("/bin/sh");
    command
        .args(["-c", "cat >/dev/null; printf 'eof\\n'; exec sleep 30"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let (stubborn, stdout, _stubborn_stderr) = owners
        .spawn(
            &mut command,
            "independent force fixture",
            "force-required",
            provider_definition(AcpProviderId::Custom).local,
        )
        .unwrap();
    let (eof, observed_eof) = mpsc::channel();
    stubborn
        .start_reader(
            "acpIndependentForceEof",
            move || {
                let mut line = String::new();
                BufReader::new(stdout)
                    .read_line(&mut line)
                    .map_err(ErrorInput::from)?;
                eof.send(line).map_err(ErrorInput::source)
            },
            |_| {},
        )
        .unwrap();
    let normal = owners
        .close_group(None, None, None, Instant::now(), None)
        .unwrap();
    assert_eq!(
        observed_eof.recv_timeout(Duration::from_secs(2)).unwrap(),
        "eof\n"
    );
    assert!(
        stubborn
            .workers
            .wait_readers_until(Instant::now() + Duration::from_secs(2))
    );
    assert_eq!(normal.remaining.len(), 2);
    assert!(stubborn.facts.lock().unwrap().child_status.is_none());
    assert_ne!(
        crate::process_observation::observe(stubborn.pid as i32)
            .unwrap()
            .expect("second Child must still exist after EOF")
            .status,
        libc::SZOMB
    );

    let forced = owners
        .close_group(
            None,
            Some(&normal),
            Some(&normal.remaining),
            Instant::now() + Duration::from_secs(2),
            None,
        )
        .unwrap();
    let (drain_status, drain_resources, drain_phase, drain_forced) = {
        let facts = draining.facts.lock().unwrap();
        (
            facts.child_status,
            facts.resources_complete,
            facts.phase,
            facts.force_started,
        )
    };
    let independent_settled = stubborn.is_settled();
    let (independent_reaped, independent_resources, independent_forced) = {
        let facts = stubborn.facts.lock().unwrap();
        (
            facts.child_status.is_some(),
            facts.resources_complete,
            facts.force_started,
        )
    };
    println!(
        "{}",
        json!({"case":"independent-force-with-delayed-output", "remaining":forced.remaining,
            "drainingInstanceId":draining.instance_id, "independentInstanceId":stubborn.instance_id,
            "independentSettled":independent_settled, "independentChildReaped":independent_reaped,
            "independentResourcesComplete":independent_resources, "independentForceStarted":independent_forced,
            "drainPhase":drain_phase, "drainResourcesComplete":drain_resources,
            "drainChildStatusUnchanged":drain_status == Some(original_status), "drainForceStarted":drain_forced})
    );
    assert!(
        independent_settled && independent_reaped,
        "output drain must not consume another owner's force opportunity"
    );
    assert!(independent_resources && independent_forced);
    assert_eq!(forced.remaining.len(), 1);
    assert_eq!(forced.remaining[0].instance_id, draining.instance_id);
    assert_eq!(drain_phase, AcceptClosingPhase::OutputDrain);
    assert!(drain_resources && !drain_forced && !draining.is_settled());
    assert_eq!(drain_status, Some(original_status));

    cleanup.release.take().unwrap().send(()).unwrap();
    assert!(
        draining
            .workers
            .wait_readers_until(Instant::now() + Duration::from_secs(2))
    );
    let retried = owners
        .close_group(
            None,
            Some(&forced),
            None,
            Instant::now() + Duration::from_secs(2),
            None,
        )
        .unwrap();
    assert!(retried.remaining.is_empty());
    assert!(draining.is_settled() && stubborn.is_settled());
    let (status, forced_again) = {
        let facts = draining.facts.lock().unwrap();
        (facts.child_status, facts.force_started)
    };
    assert_eq!(status, Some(original_status));
    assert!(!forced_again);
}

#[cfg(target_os = "macos")]
#[test]
fn already_exited_cursor_is_not_notified_or_reaped_before_scope_verification() {
    use std::io::Write;
    use std::process::Stdio;

    let owners = Arc::new(AcpProcessOwners::default());
    let mut command = Command::new("/bin/sh");
    command
        .args(["-c", "read release; exit 143"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let (process, _stdout, _stderr) = owners
        .spawn(
            &mut command,
            "Cursor exit attribution fixture",
            "",
            provider_definition(AcpProviderId::Cursor).local,
        )
        .unwrap();
    writeln!(process.stdin.lock().unwrap().as_mut().unwrap(), "release").unwrap();
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        if crate::process_observation::observe(process.pid() as i32)
            .unwrap()
            .is_some_and(|member| member.status == libc::SZOMB)
        {
            break;
        }
        assert!(Instant::now() < deadline, "fixture child did not exit");
        thread::sleep(Duration::from_millis(5));
    }
    process.stdin.lock().unwrap().take();
    process.notify_provider().unwrap();
    assert!(!process.close_notified.load(Ordering::Acquire));
    assert!(process.facts.lock().unwrap().child_status.is_none());
    assert!(
        crate::process_observation::observe(process.pid() as i32)
            .unwrap()
            .is_some_and(|member| member.status == libc::SZOMB),
        "notification observation must preserve the resource-scope anchor"
    );

    let error = owners.shutdown(Duration::from_secs(2)).unwrap_err();
    assert!(error.as_error().to_string().contains("exited abnormally"));
    assert_eq!(
        process.facts.lock().unwrap().child_status.unwrap().code(),
        Some(143)
    );
    assert_eq!(owners.unsettled_count().unwrap(), 1);
    let failure = process.facts.lock().unwrap().failure.clone().unwrap();
    assert!(process.observe_once().is_err());
    assert_eq!(
        process
            .facts
            .lock()
            .unwrap()
            .failure
            .as_ref()
            .unwrap()
            .error_id(),
        failure.error_id()
    );
    owners.shutdown(Duration::from_secs(2)).unwrap();
    assert!(process.is_settled());
    assert_eq!(owners.unsettled_count().unwrap(), 0);
}

#[cfg(target_os = "macos")]
#[test]
fn provider_notification_failure_keeps_native_cause_and_owned_child_for_retry() {
    use super::super::providers::ProviderLocalHooks;
    use std::io::{BufRead, BufReader};

    struct RejectNotification(AtomicBool);
    impl providers::model_discovery::ProviderModelDiscovery for RejectNotification {}
    impl ProviderLocalHooks for RejectNotification {
        fn request_connection_close(&self, child: &Child) -> Result<(), ErrorInput> {
            if self.0.load(Ordering::Acquire) {
                return Err(ErrorInput::source(std::io::Error::new(
                    std::io::ErrorKind::PermissionDenied,
                    "fixture close notification denied",
                )));
            }
            #[cfg(unix)]
            if unsafe { libc::kill(child.id() as libc::pid_t, libc::SIGTERM) } != 0 {
                return Err(ErrorInput::source(std::io::Error::last_os_error()));
            }
            Ok(())
        }

        fn expected_connection_close(&self, status: std::process::ExitStatus) -> bool {
            #[cfg(unix)]
            {
                use std::os::unix::process::ExitStatusExt;
                return status.signal() == Some(libc::SIGTERM)
                    || status.code() == Some(128 + libc::SIGTERM);
            }
            #[cfg(not(unix))]
            {
                status.success()
            }
        }
    }
    static PROVIDER: RejectNotification = RejectNotification(AtomicBool::new(true));

    let controller = SessionController::default();
    struct Cleanup(Arc<AcpProcessOwners>);
    impl Drop for Cleanup {
        fn drop(&mut self) {
            let _ = self.0.force_close(Duration::from_secs(2));
        }
    }
    let _cleanup = Cleanup(Arc::clone(&controller.runtime.owners));
    let mut command = Command::new("node");
    command
        .args([
            "-e",
            "process.on('SIGTERM',()=>process.exit(143)); process.stdin.resume(); process.stdout.write('ready\\n'); setInterval(()=>{},1000);",
        ])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    let (process, stdout, _stderr) = controller
        .runtime
        .owners
        .spawn(&mut command, "notification fixture", "", &PROVIDER)
        .unwrap();
    let mut ready = String::new();
    BufReader::new(stdout).read_line(&mut ready).unwrap();
    assert_eq!(ready, "ready\n");

    controller.begin_exit().unwrap();
    let error = controller
        .request_close_agent_connections(Duration::from_millis(30))
        .unwrap_err();
    let mut cause: Option<&(dyn std::error::Error + 'static)> = Some(error.as_error());
    let mut native_cause = false;
    while let Some(error) = cause {
        native_cause |= error
            .downcast_ref::<std::io::Error>()
            .is_some_and(|error| error.kind() == std::io::ErrorKind::PermissionDenied);
        cause = error.source();
    }
    assert!(
        native_cause,
        "notification failure must retain its native source"
    );
    assert!(!process.is_settled());
    assert!(
        process
            .child
            .lock()
            .unwrap()
            .as_mut()
            .unwrap()
            .try_wait()
            .unwrap()
            .is_none(),
        "a failed normal notification must not force stop the child",
    );

    PROVIDER.0.store(false, Ordering::Release);
    let retry = controller
        .request_close_agent_connections(Duration::from_secs(2))
        .unwrap();
    assert!(retry.pending.is_empty());
    assert!(retry.recovery.is_empty());
    assert_eq!(controller.connection_work_count().unwrap(), 0);
}

#[test]
fn owned_close_failure_keeps_real_io_and_process_associations_through_log_readback() {
    const CHILD: &str = "SDABLE_DIAGNOSTIC_ACP_CLOSE_CHILD";
    if std::env::var_os(CHILD).is_some() {
        let root = tempfile::tempdir().unwrap();
        crate::runtime_log::host_diagnostics::install(root.path().to_owned(), "acp-producer-test")
            .unwrap();
        let owners = Arc::new(AcpProcessOwners::default());
        let process = super::tests::spawn(&owners, "cat >/dev/null; exit 0");
        process.prepare_normal().unwrap();
        let source = std::fs::File::open(root.path().join("missing-close-resource")).unwrap_err();
        let code = source.raw_os_error().unwrap();
        process
            .remember_failure(ErrorInput::source(source))
            .unwrap();
        let failure = process.facts.lock().unwrap().failure.clone().unwrap();
        let id = failure.error_id().unwrap().to_owned();
        let wire = serde_json::to_value(crate::response::CommandError::Failure(failure)).unwrap();
        let batch = crate::runtime_log::host_diagnostics::read(None);
        let record: Value = batch
            .content
            .lines()
            .map(|line| serde_json::from_str::<Value>(line).unwrap())
            .find(|record| record["data"]["errorId"] == id)
            .unwrap();
        assert_eq!(record["code"], wire["code"]);
        assert_eq!(record["data"]["sources"][0]["rawOsError"], code);
        for key in [
            "instanceId",
            "observationId",
            "phase",
            "connection",
            "operation",
        ] {
            assert_eq!(
                record["data"]["context"][key], wire["data"]["context"][key],
                "{key}"
            );
            assert!(!record["data"]["context"][key].is_null(), "{key}");
        }
        assert!(record["data"].get("projectionIncomplete").is_none());
        owners.force_close(Duration::from_secs(2)).unwrap();
        return;
    }
    let result = Command::new(std::env::current_exe().unwrap()).args(["--exact",
        "agent_runtime::acp_process::closing_tests::owned_close_failure_keeps_real_io_and_process_associations_through_log_readback"])
        .env(CHILD,"1").output().unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
fn app_close_observation_never_selects_connections_admitted_after_return() {
    use crate::control_plane::shutdown::StopMode;
    let owners = Arc::new(AcpProcessOwners::default());
    let original = super::tests::spawn(&owners, "cat >/dev/null; while :; do sleep 1; done");
    let observation = owners.request_stop(StopMode::Normal).unwrap();
    owners.resume_admission();
    let newer = super::tests::spawn(&owners, "cat >/dev/null; exit 0");
    // The old child stays alive after EOF. Allow the observer several polls even
    // under load and verify exactly which process remains in this close scope.
    let report = observation.wait_settled(Instant::now() + Duration::from_millis(250));
    assert_eq!(report.pending.len(), 1);
    assert!(report.pending[0].contains(&original.pid.to_string()));
    assert!(!original.is_open());
    assert!(
        newer.is_open(),
        "an old close scope must never send EOF to the new connection"
    );
    let cleanup = owners
        .request_stop(StopMode::Force)
        .unwrap()
        .wait_settled(Instant::now() + Duration::from_secs(3));
    assert!(cleanup.pending.is_empty());
}
