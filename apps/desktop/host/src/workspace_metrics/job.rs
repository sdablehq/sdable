use super::*;

// A leader can exit before its workers. Keep the full receipts, including their
// order, because nested service Jobs take precedence over the enclosing Tilt Job.
#[derive(Clone, Default)]
pub(super) struct Observations {
    pub(super) owners: Vec<ProcessIdentity>,
    pub(super) times: std::collections::BTreeMap<(u32, u64), (Instant, Duration)>,
}

impl Observations {
    pub(super) fn matches(&self, owners: &[ProcessIdentity]) -> bool {
        self.owners == owners
    }

    fn observe(
        &mut self,
        previous: Option<&Self>,
        member: (u32, u64),
        now: Instant,
        cpu: Duration,
    ) -> f64 {
        self.times.insert(member, (now, cpu));
        let Some(&(last, total)) = previous.and_then(|p| p.times.get(&member)) else {
            return 0.0;
        };
        let elapsed = now.saturating_duration_since(last);
        if elapsed.is_zero() {
            return 0.0;
        }
        cpu.saturating_sub(total).as_secs_f64() / elapsed.as_secs_f64()
    }
}

#[cfg(windows)]
pub(super) fn windows_sample(
    identities: &[ProcessIdentity],
    previous: Option<&Snapshot>,
) -> Result<Snapshot, ErrorInput> {
    // The nested service Jobs come first, followed by their enclosing Tilt Job.
    // Keep the most specific attribution and count each PID once.
    let mut jobs = Observations {
        owners: identities.to_vec(),
        ..Default::default()
    };
    let mut rows = std::collections::BTreeMap::new();
    for identity in identities {
        let leader = identity.supervisor_pid;
        let Some(group) =
            process_supervisor::Group::reopen(leader, &identity.supervisor_started_at, false)?
        else {
            continue;
        };
        for item in group.usage()? {
            let pid = item.pid;
            rows.entry(pid).or_insert_with(|| Row {
                parent: if pid == leader { 0 } else { leader },
                identity: ProcessMember {
                    pid,
                    group: leader,
                    status: "running".into(),
                    started: if pid == leader {
                        identity.supervisor_started_at.clone()
                    } else {
                        item.created.to_string()
                    },
                },
                metric: ProcessMetric {
                    pid,
                    name: item.name,
                    cpu_cores: jobs.observe(
                        previous.map(|s| &s.jobs),
                        (pid, item.created),
                        Instant::now(),
                        item.cpu_time,
                    ),
                    rss_bytes: item.rss_bytes,
                },
            });
        }
    }
    Ok(Snapshot {
        sampled_at_ms: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(ErrorInput::source)?
            .as_millis() as u64,
        acquired: Instant::now(),
        jobs,
        rows: rows.into_values().collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn orphan_cache_needs_a_matching_job_and_cpu_uses_the_latest_interval() {
        let owner = ProcessIdentity {
            supervisor_pid: 10,
            supervisor_started_at: "original-job".into(),
        };
        let mut first = Observations {
            owners: vec![owner.clone()],
            ..Default::default()
        };
        let start = Instant::now();
        assert_eq!(
            first.observe(None, (11, 123), start, Duration::from_secs(1)),
            0.0
        );
        assert!(first.matches(std::slice::from_ref(&owner)));
        assert!(!first.matches(&[ProcessIdentity {
            supervisor_started_at: "new-job".into(),
            ..owner
        }]));
        let mut next = Observations::default();
        let now = start + Duration::from_secs(2);
        assert_eq!(
            next.observe(Some(&first), (11, 123), now, Duration::from_secs(3)),
            1.0
        );
        assert_eq!(
            next.observe(Some(&first), (11, 124), now, Duration::from_secs(3)),
            0.0
        );
    }
}
