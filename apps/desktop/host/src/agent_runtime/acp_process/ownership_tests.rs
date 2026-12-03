#![cfg(test)]
use super::*;
use std::io::{BufRead, Read};

struct Peer {
    owners: Arc<AcpProcessOwners>,
    process: Arc<AcpProcess>,
}
impl Peer {
    fn start(body: &str) -> (Self, ChildStdout, ChildStderr) {
        let owners = Arc::new(AcpProcessOwners::default());
        let mut command = Command::new("/bin/sh");
        command
            .args(["-c", body])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let (process, stdout, stderr) = owners
            .spawn(
                &mut command,
                "controlled fixture",
                "session",
                provider_definition(AcpProviderId::Custom).local,
            )
            .unwrap();
        (Self { owners, process }, stdout, stderr)
    }
    fn normal(&self, timeout: Duration, previous: Option<&AcceptClosing>) -> AcceptClosing {
        self.owners
            .close_group(
                Some(&["session".into()]),
                previous,
                None,
                Instant::now() + timeout,
                None,
            )
            .unwrap()
    }
}
impl Drop for Peer {
    fn drop(&mut self) {
        let _ = self.owners.force_close(Duration::from_secs(2));
    }
}

#[test]
fn normal_deadline_retains_owner_and_concurrent_repeat_joins_the_same_effects() {
    let (peer, _stdout, _stderr) = Peer::start("cat >/dev/null; sleep 0.15; exit 0");
    let first = peer.normal(Duration::from_millis(20), None);
    assert_eq!(first.remaining.len(), 1);
    assert!(!peer.process.is_settled());
    assert!(!peer.process.is_open());
    let owner = Arc::clone(&peer.owners);
    let other = Arc::clone(&peer.owners);
    let one = thread::spawn(move || {
        owner
            .close_group(
                Some(&["session".into()]),
                None,
                None,
                Instant::now() + Duration::from_secs(2),
                None,
            )
            .unwrap()
    });
    let two = thread::spawn(move || {
        other
            .close_group(
                Some(&["session".into()]),
                None,
                None,
                Instant::now() + Duration::from_secs(2),
                None,
            )
            .unwrap()
    });
    assert!(one.join().unwrap().remaining.is_empty());
    assert!(two.join().unwrap().remaining.is_empty());
    assert!(
        peer.normal(Duration::ZERO, Some(&first))
            .remaining
            .is_empty(),
        "saved completed external facts resolve record-only retry"
    );
    assert_eq!(
        peer.process
            .facts
            .lock()
            .unwrap()
            .child_status
            .unwrap()
            .code(),
        Some(0)
    );
}

#[test]
fn unreaped_root_and_pipe_holding_registered_child_require_precise_force() {
    let (peer, stdout, _stderr) = Peer::start("sleep 30 & echo $!; cat >/dev/null; exit 0");
    let mut output = BufReader::new(stdout);
    let mut child = String::new();
    output.read_line(&mut child).unwrap();
    let child_pid: i32 = child.trim().parse().unwrap();
    peer.process
        .start_reader(
            "acpPipeHoldingFixture",
            move || {
                let mut bytes = Vec::new();
                output
                    .read_to_end(&mut bytes)
                    .map(|_| ())
                    .map_err(ErrorInput::from)
            },
            |_| {},
        )
        .unwrap();
    let first = peer.normal(Duration::from_millis(80), None);
    assert_eq!(first.remaining.len(), 1);
    assert!(
        peer.process.facts.lock().unwrap().child_status.is_none(),
        "root creation identity stays held while child resources still need verification"
    );
    let root = crate::process_observation::observe(peer.process.pid as i32)
        .unwrap()
        .unwrap();
    assert_eq!(root.status, libc::SZOMB);
    assert!(!peer.process.workers.readers_complete());
    assert_eq!(
        unsafe { libc::kill(child_pid, 0) },
        0,
        "normal grace cannot kill the known pipe holder"
    );
    let repeated = peer.normal(Duration::from_millis(20), Some(&first));
    assert_eq!(
        repeated.remaining[0].instance_id,
        first.remaining[0].instance_id
    );
    let forced = peer
        .owners
        .close_group(
            Some(&["session".into()]),
            Some(&repeated),
            Some(&repeated.remaining),
            Instant::now() + Duration::from_secs(2),
            None,
        )
        .unwrap();
    assert!(forced.remaining.is_empty());
    assert!(peer.process.workers.readers_complete());
    assert_eq!(
        peer.process
            .facts
            .lock()
            .unwrap()
            .child_status
            .unwrap()
            .code(),
        Some(0),
        "old root was never killed again"
    );
}

#[test]
fn child_reaped_and_delayed_reader_are_independent_of_force_effects() {
    let (peer, _stdout, _stderr) = Peer::start("cat >/dev/null; exit 0");
    let (release, wait) = mpsc::channel();
    peer.process
        .start_reader(
            "acpDelayedReaderFixture",
            move || wait.recv().map_err(ErrorInput::source),
            |_| {},
        )
        .unwrap();
    let first = peer.normal(Duration::from_millis(80), None);
    assert_eq!(first.remaining[0].phase, AcceptClosingPhase::OutputDrain);
    let root_status = peer.process.facts.lock().unwrap().child_status;
    let forced = peer
        .owners
        .close_group(
            Some(&["session".into()]),
            Some(&first),
            Some(&first.remaining),
            Instant::now() + Duration::from_millis(30),
            None,
        )
        .unwrap();
    assert_eq!(forced.remaining[0].phase, AcceptClosingPhase::OutputDrain);
    assert_eq!(peer.process.facts.lock().unwrap().child_status, root_status);
    release.send(()).unwrap();
    assert!(
        peer.normal(Duration::from_secs(1), Some(&forced))
            .remaining
            .is_empty()
    );
}

#[test]
fn forged_force_observation_and_new_instance_do_not_gain_old_authority() {
    let (peer, _stdout, _stderr) = Peer::start("cat >/dev/null; sleep 30");
    let fake = AcceptClosingRemaining {
        session_id: "session".into(),
        instance_id: peer.process.instance_id.clone(),
        observation_id: "forged".into(),
        phase: AcceptClosingPhase::ChildReap,
        reason: "request".into(),
        diagnostic: None,
    };
    let rejected = peer
        .owners
        .close_group(
            Some(&["session".into()]),
            None,
            Some(&[fake]),
            Instant::now(),
            None,
        )
        .unwrap();
    assert!(rejected.remaining[0].diagnostic.is_some());
    assert!(
        peer.process.is_open(),
        "a rejected force must not initiate a normal close"
    );
    assert!(peer.process.facts.lock().unwrap().child_status.is_none());
    let first = peer.normal(Duration::from_millis(20), None);
    let (other, _output, _error) = Peer::start("cat >/dev/null");
    let unknown = other
        .owners
        .close_group(
            Some(&["session".into()]),
            Some(&first),
            Some(&first.remaining),
            Instant::now(),
            None,
        )
        .unwrap();
    assert_eq!(
        unknown.remaining[0].phase,
        AcceptClosingPhase::OwnershipUnknown
    );
    assert!(
        other.process.is_open(),
        "stale instance force never notifies a replacement"
    );
}

#[test]
fn restart_retains_unknown_previous_and_no_binding_without_previous_is_empty() {
    let owners = AcpProcessOwners::default();
    let previous = AcceptClosing {
        remaining: vec![AcceptClosingRemaining {
            session_id: "session".into(),
            instance_id: "prior-host-instance".into(),
            observation_id: "prior-normal".into(),
            phase: AcceptClosingPhase::ResourceVerification,
            reason: "unfinished".into(),
            diagnostic: None,
        }],
        observed_at_ms: 1,
    };
    let result = owners
        .close_group(
            Some(&["session".into()]),
            Some(&previous),
            None,
            Instant::now(),
            None,
        )
        .unwrap();
    assert_eq!(
        result.remaining[0].phase,
        AcceptClosingPhase::OwnershipUnknown
    );
    assert_eq!(
        result.remaining[0].instance_id,
        previous.remaining[0].instance_id
    );
    assert!(
        owners
            .close_group(Some(&["unbound".into()]), None, None, Instant::now(), None)
            .unwrap()
            .remaining
            .is_empty()
    );
}

#[test]
fn ordinary_work_permit_does_not_lose_an_admitted_close_intent() {
    let (peer, _stdout, _stderr) = Peer::start("cat >/dev/null; exit 0");
    let process = Arc::clone(&peer.process);
    let (began, started) = mpsc::channel();
    let (release, wait) = mpsc::channel();
    let work = thread::spawn(move || {
        process.with_admission(|| {
            began.send(()).unwrap();
            wait.recv().map_err(ErrorInput::source)
        })
    });
    started.recv_timeout(Duration::from_secs(1)).unwrap();
    let first = peer.normal(Duration::from_millis(20), None);
    assert_eq!(first.remaining.len(), 1);
    assert!(!first.remaining[0].observation_id.is_empty());
    assert!(
        peer.process.is_open(),
        "busy work retains input until its original writer releases the permit"
    );
    assert!(
        !peer.process.accepts_work(),
        "admitted close fences later work immediately"
    );
    release.send(()).unwrap();
    work.join().unwrap().unwrap();
    assert!(
        peer.normal(Duration::from_secs(1), Some(&first))
            .remaining
            .is_empty()
    );
    let rejected = peer.process.with_admission(|| Ok(())).unwrap_err();
    assert!(crate::control_plane::resource_closing::ResourceClosing::in_input(&rejected));
}

#[test]
fn session_admission_fence_is_released_only_after_the_index_tail_commits() {
    let (peer, _stdout, _stderr) = Peer::start("cat >/dev/null; exit 0");
    assert!(
        peer.normal(Duration::from_secs(1), None)
            .remaining
            .is_empty()
    );
    let mut command = Command::new("/bin/sh");
    command
        .args(["-c", "cat >/dev/null"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    assert!(
        peer.owners
            .spawn(
                &mut command,
                "replacement",
                "session",
                provider_definition(AcpProviderId::Custom).local
            )
            .is_err()
    );
    peer.owners
        .finish_session_close(&["session".into()])
        .unwrap();
    peer.owners
        .spawn(
            &mut command,
            "replacement",
            "session",
            provider_definition(AcpProviderId::Custom).local,
        )
        .unwrap();
}

#[test]
fn force_subset_preserves_unselected_owned_connection_and_its_real_observation() {
    let (peer, _stdout, _stderr) = Peer::start("cat >/dev/null; sleep 30");
    let mut command = Command::new("/bin/sh");
    command
        .args(["-c", "cat >/dev/null; sleep 30"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let (other, _output, _error) = peer
        .owners
        .spawn(
            &mut command,
            "other fixture",
            "other",
            provider_definition(AcpProviderId::Custom).local,
        )
        .unwrap();
    let first = peer
        .owners
        .close_group(
            Some(&["session".into(), "other".into()]),
            None,
            None,
            Instant::now() + Duration::from_millis(30),
            None,
        )
        .unwrap();
    assert_eq!(first.remaining.len(), 2);
    let requested = first
        .remaining
        .iter()
        .filter(|item| item.session_id == "session")
        .cloned()
        .collect::<Vec<_>>();
    let original_other = first
        .remaining
        .iter()
        .find(|item| item.session_id == "other")
        .unwrap();
    let forced = peer
        .owners
        .close_group(
            Some(&["session".into()]),
            Some(&first),
            Some(&requested),
            Instant::now() + Duration::from_secs(1),
            None,
        )
        .unwrap();
    assert_eq!(
        forced.remaining.len(),
        1,
        "{}",
        serde_json::to_value(&forced).unwrap()
    );
    assert_eq!(forced.remaining[0].instance_id, original_other.instance_id);
    assert_eq!(
        forced.remaining[0].observation_id,
        original_other.observation_id
    );
    assert_ne!(
        forced.remaining[0].phase,
        AcceptClosingPhase::OwnershipUnknown
    );
    assert_eq!(
        unsafe { libc::kill(other.pid as i32, 0) },
        0,
        "unselected instance must remain alive"
    );
}

#[test]
fn pre_effect_capture_survives_host_restart_and_does_not_authorize_force() {
    let (peer, _stdout, _stderr) = Peer::start("cat >/dev/null; sleep 30");
    let captured = peer
        .owners
        .prepare_group(&["session".into()], &["session".into()], None)
        .unwrap();
    assert_eq!(captured.remaining[0].instance_id, peer.process.instance_id);
    assert!(peer.process.is_open());
    assert!(!peer.process.facts.lock().unwrap().notification_started);
    let force = peer
        .owners
        .close_group(
            Some(&["session".into()]),
            Some(&captured),
            Some(&captured.remaining),
            Instant::now(),
            None,
        )
        .unwrap();
    assert!(force.remaining[0].diagnostic.is_some());
    assert!(
        peer.process.is_open(),
        "pre-effect observation is not a normal attempt or force authority"
    );
    let restarted = AcpProcessOwners::default();
    let recovered = restarted
        .prepare_group(&["session".into()], &["session".into()], Some(&captured))
        .unwrap();
    assert_eq!(
        recovered.remaining[0].phase,
        AcceptClosingPhase::OwnershipUnknown
    );
    assert_eq!(
        recovered.remaining[0].instance_id,
        captured.remaining[0].instance_id
    );
    let result = restarted
        .close_group(
            Some(&["session".into()]),
            Some(&recovered),
            None,
            Instant::now(),
            None,
        )
        .unwrap();
    assert_eq!(
        result.remaining[0].phase,
        AcceptClosingPhase::OwnershipUnknown
    );
}

#[test]
fn unresolved_scope_without_instance_is_unknown_but_disconnected_history_is_unbound() {
    let owner = AcpProcessOwners::default();
    let historical = owner
        .prepare_group(&["disconnected-history".into()], &[], None)
        .unwrap();
    assert!(historical.remaining.is_empty());
    let unresolved = owner
        .prepare_group(
            &["connected-without-owner".into()],
            &["connected-without-owner".into()],
            None,
        )
        .unwrap();
    assert_eq!(
        unresolved.remaining[0].phase,
        AcceptClosingPhase::OwnershipUnknown
    );
    assert!(unresolved.remaining[0].instance_id.is_empty());
    assert!(unresolved.remaining[0].observation_id.is_empty());
}

#[test]
fn fast_eof_has_real_start_and_finish_facts_for_the_common_transition_owner() {
    use sdable_core::action::{ActionStep, ActionStepStatus, progress};
    let (peer, _stdout, _stderr) = Peer::start("cat >/dev/null; exit 0");
    assert!(
        peer.normal(Duration::from_secs(1), None)
            .remaining
            .is_empty()
    );
    let facts = peer.process.facts.lock().unwrap();
    for phase in ["notification", "child", "resources", "output"] {
        let key = format!("{phase}:{}", facts.phase_attempts[phase]);
        let (start, _, end) = facts
            .phase_times
            .get(&key)
            .expect("the actual owner started this phase");
        let end = end.expect("the actual owner finished this phase");
        let mut steps = vec![ActionStep {
            key: key.clone(),
            ..Default::default()
        }];
        progress::observe_fact(
            &mut steps,
            &key,
            ActionStepStatus::Completed,
            end + 100,
            None,
            None,
            Some(*start),
            Some(end),
        )
        .unwrap();
        assert_eq!(steps[0].started_at_ms, Some(*start));
        assert_eq!(steps[0].finished_at_ms, Some(end));
        assert_eq!(steps[0].status, ActionStepStatus::Completed);
    }
}

#[test]
fn read_only_observation_sees_late_exit_without_reissuing_close_or_accept() {
    let (peer, _stdout, _stderr) = Peer::start("cat >/dev/null; sleep 0.12; exit 0");
    let first = peer.normal(Duration::from_millis(10), None);
    assert_eq!(first.remaining.len(), 1);
    let original_observation = first.remaining[0].observation_id.clone();
    let deadline = Instant::now() + Duration::from_secs(2);
    let latest = loop {
        let observed = peer.owners.observe_group(&first).unwrap();
        if observed.remaining.is_empty() {
            break observed;
        }
        assert_eq!(observed.remaining[0].observation_id, original_observation);
        assert!(
            Instant::now() < deadline,
            "the original owner must continue observing after the request ends"
        );
        thread::sleep(Duration::from_millis(10));
    };
    assert!(latest.remaining.is_empty());
    assert_eq!(
        peer.process.facts.lock().unwrap().observation_id,
        original_observation
    );
}

#[test]
fn pipe_acquisition_failure_transfers_normal_cleanup_before_returning_error() {
    let owners = AcpProcessOwners::default();
    let mut command = Command::new("/bin/sh");
    command
        .args(["-c", "cat >/dev/null; exit 0"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    let error = owners
        .spawn(
            &mut command,
            "missing output fixture",
            "acquisition",
            provider_definition(AcpProviderId::Custom).local,
        )
        .err()
        .unwrap();
    assert!(error.as_error().to_string().contains("stdout unavailable"));
    let process = owners.state.lock().unwrap().processes[0].clone();
    assert!(process.facts.lock().unwrap().notification_started);
    process
        .wait_idle_close(Instant::now() + Duration::from_secs(2))
        .unwrap();
    assert!(process.is_settled());
}

pub(crate) fn close_with_progress(
    producer: crate::control_plane::domain_progress::DomainProgressProducer,
) -> Result<AcceptClosing, ErrorInput> {
    let (peer, mut stdout, mut stderr) = Peer::start("cat >/dev/null; exit 0");
    peer.process.start_reader(
        "relationReadbackStdout",
        move || {
            std::io::copy(&mut stdout, &mut std::io::sink())
                .map(|_| ())
                .map_err(ErrorInput::from)
        },
        |_| {},
    )?;
    peer.process.start_reader(
        "relationReadbackStderr",
        move || {
            std::io::copy(&mut stderr, &mut std::io::sink())
                .map(|_| ())
                .map_err(ErrorInput::from)
        },
        |_| {},
    )?;
    peer.owners.close_group(
        Some(&["session".into()]),
        None,
        None,
        Instant::now() + Duration::from_secs(2),
        Some((&producer, "stopChangeSessions")),
    )
}
