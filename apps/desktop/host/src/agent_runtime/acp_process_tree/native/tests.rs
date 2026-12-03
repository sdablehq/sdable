#![cfg(test)]
use super::*;

fn member(pid: i32, parent: u32, status: u32) -> Member {
    Member {
        identity: Identity {
            pid,
            seconds: 100,
            micros: pid as i64,
        },
        parent,
        group: 100,
        status,
    }
}
fn scope() -> Scope {
    let root = member(100, 2, libc::SRUN).identity;
    Scope {
        root,
        known: BTreeMap::from([(100, root)]),
        completed: BTreeMap::new(),
        root_reaped: false,
        unknown: false,
    }
}

#[test]
fn partial_scan_keeps_other_members_and_recovers_with_the_unreaped_anchor() {
    let mut scope = scope();
    let error = scope
        .refresh_with(
            |pid| match pid {
                100 => Ok(Some(member(100, 2, libc::SZOMB))),
                101 => Err(ErrorInput::source(std::io::Error::from_raw_os_error(
                    libc::EPERM,
                ))),
                102 => Ok(Some(member(102, 1, libc::SRUN))),
                _ => unreachable!(),
            },
            |_| Ok(vec![100, 101, 102]),
        )
        .unwrap_err();
    assert_eq!(
        error
            .find_source::<std::io::Error>()
            .unwrap()
            .raw_os_error(),
        Some(libc::EPERM)
    );
    assert!(scope.known.contains_key(&102));
    assert!(!scope.known.contains_key(&101));
    assert!(!scope.unknown);
    assert!(
        scope
            .refresh_with(
                |pid| Ok(Some(member(pid, 1, libc::SZOMB))),
                |_| Ok(vec![100, 101, 102])
            )
            .unwrap()
    );
    assert!(scope.known.contains_key(&101));
}

#[test]
fn root_read_failure_is_retryable_but_real_identity_loss_is_not() {
    let mut scope = scope();
    assert!(
        scope
            .refresh_with(
                |pid| if pid == 100 {
                    Err(ErrorInput::source(std::io::Error::from_raw_os_error(
                        libc::EIO,
                    )))
                } else {
                    Ok(Some(member(pid, 1, libc::SRUN)))
                },
                |_| Ok(vec![101])
            )
            .is_err()
    );
    assert!(!scope.unknown);
    assert!(
        scope
            .refresh_with(
                |pid| Ok(Some(member(pid, 1, libc::SZOMB))),
                |_| Ok(vec![100, 101])
            )
            .unwrap()
    );
    assert!(scope.refresh_with(|_| Ok(None), |_| Ok(vec![])).is_err());
    assert!(scope.unknown);
    assert!(
        !scope
            .refresh_with(|pid| Ok(Some(member(pid, 1, libc::SZOMB))), |_| Ok(vec![]))
            .unwrap()
    );
}

#[test]
fn replaced_root_and_escaped_registered_member_do_not_gain_authority() {
    let mut replaced = scope();
    assert!(
        replaced
            .refresh_with(
                |pid| {
                    let mut m = member(pid, 1, libc::SRUN);
                    m.identity.seconds += 1;
                    Ok(Some(m))
                },
                |_| Ok(vec![100, 101])
            )
            .is_err()
    );
    assert!(!replaced.known.contains_key(&101));
    let mut escaped = scope();
    escaped
        .known
        .insert(101, member(101, 100, libc::SRUN).identity);
    assert!(
        !escaped
            .refresh_with(
                |pid| {
                    let mut m = member(pid, 1, libc::SZOMB);
                    if pid == 101 {
                        m.group = 101;
                        m.status = libc::SRUN;
                    }
                    Ok(Some(m))
                },
                |_| Ok(vec![100])
            )
            .unwrap()
    );
    assert!(escaped.unknown);
}

#[test]
fn final_descendant_fork_between_enumeration_and_exit_requires_another_observation() {
    let mut scope = scope();
    let mut scans = 0;
    assert!(
        !scope
            .refresh_with(
                |pid| Ok(Some(member(pid, 1, libc::SZOMB))),
                |_| {
                    scans += 1;
                    Ok(if scans == 1 {
                        vec![100, 101]
                    } else {
                        vec![100, 101, 102]
                    })
                }
            )
            .unwrap()
    );
    assert!(scope.known.contains_key(&102));
    assert!(
        scope
            .refresh_with(
                |pid| Ok(Some(member(pid, 1, libc::SZOMB))),
                |_| Ok(vec![100, 101, 102])
            )
            .unwrap()
    );
    assert!(scope.known.contains_key(&102));
}

#[test]
fn final_scan_rechecks_birth_instead_of_reusing_a_zombie_pid() {
    let mut scope = scope();
    let mut child_reads = 0;
    assert!(
        !scope
            .refresh_with(
                |pid| {
                    let mut m = member(pid, 1, libc::SZOMB);
                    if pid == 101 {
                        child_reads += 1;
                        if child_reads > 1 {
                            m.identity.seconds += 1;
                            m.status = libc::SRUN;
                        }
                    }
                    Ok(Some(m))
                },
                |_| Ok(vec![100, 101])
            )
            .unwrap()
    );
    assert_eq!(child_reads, 2);
}

#[test]
fn a_member_discovered_in_the_final_scan_is_still_tracked_after_escape() {
    let mut scope = scope();
    let mut scans = 0;
    assert!(
        !scope
            .refresh_with(
                |pid| {
                    Ok(Some(member(
                        pid,
                        1,
                        if pid == 102 { libc::SRUN } else { libc::SZOMB },
                    )))
                },
                |_| {
                    scans += 1;
                    Ok(if scans == 1 {
                        vec![100, 101]
                    } else {
                        vec![100, 102]
                    })
                }
            )
            .unwrap()
    );
    assert!(scope.known.contains_key(&102));
    assert!(
        !scope
            .refresh_with(
                |pid| {
                    let mut m = member(pid, 1, libc::SZOMB);
                    if pid == 102 {
                        m.group = 102;
                        m.status = libc::SRUN;
                    }
                    Ok(Some(m))
                },
                |_| Ok(vec![100])
            )
            .unwrap()
    );
    assert!(scope.unknown);
}

#[test]
fn a_completed_member_is_not_reopened_by_an_unrelated_later_pid_read() {
    let mut scope = scope();
    assert!(
        scope
            .refresh_with(
                |pid| {
                    if pid == 102 {
                        Err(ErrorInput::source(std::io::Error::from_raw_os_error(
                            libc::EIO,
                        )))
                    } else {
                        Ok(Some(member(pid, 1, libc::SZOMB)))
                    }
                },
                |_| Ok(vec![100, 101, 102])
            )
            .is_err()
    );
    assert_eq!(scope.completed.get(&101), scope.known.get(&101));
    assert!(
        scope
            .refresh_with(
                |pid| {
                    assert_ne!(
                        pid, 101,
                        "completed identity outside the group is no longer a read obligation"
                    );
                    Ok(Some(member(pid, 1, libc::SZOMB)))
                },
                |_| Ok(vec![100, 102])
            )
            .unwrap()
    );
}

#[test]
fn waiting_for_one_stop_does_not_delay_an_independent_stopped_member() {
    let frozen = [
        member(101, 100, libc::SRUN).identity,
        member(102, 100, libc::SRUN).identity,
    ];
    let mut settled = Vec::new();
    let mut killed = Vec::new();
    let errors = Scope::close_stopped(
        &frozen,
        &mut settled,
        |pid| {
            Ok(Some(member(
                pid,
                100,
                if pid == 101 { libc::SRUN } else { libc::SSTOP },
            )))
        },
        |identity| {
            killed.push(identity.pid);
            Ok(())
        },
    );
    assert!(errors.is_empty());
    assert_eq!(killed, [102]);
    assert_eq!(settled, [frozen[1]]);
    Scope::close_stopped(
        &frozen,
        &mut settled,
        |pid| Ok(Some(member(pid, 100, libc::SSTOP))),
        |identity| {
            killed.push(identity.pid);
            Ok(())
        },
    );
    assert_eq!(killed, [102, 101]);
}
