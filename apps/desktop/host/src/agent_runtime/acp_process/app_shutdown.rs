use super::*;
use crate::control_plane::shutdown::{CloseFailure, CloseReport, StopMode};

pub(in crate::agent_runtime) struct ConnectionStopObservation {
    processes: Vec<Arc<AcpProcess>>,
    mode: StopMode,
    initial_failures: Vec<ErrorInput>,
    recovered_exits: BTreeMap<String, String>,
}
impl AcpProcessOwners {
    pub(in crate::agent_runtime) fn request_stop(
        &self,
        mode: StopMode,
    ) -> Result<ConnectionStopObservation, ErrorInput> {
        let processes = {
            let mut state = self
                .state
                .lock()
                .map_err(|_| "ACP ownership lock poisoned")?;
            state.fence_all();
            state.processes.clone()
        };
        let mut initial_failures = Vec::new();
        let mut recovered_exits = BTreeMap::new();
        for process in &processes {
            let retry = !process.retained_for_commit();
            if retry {
                let facts = process
                    .facts
                    .lock()
                    .map_err(|_| "ACP close facts poisoned")?;
                if facts.failure_phase == Some(AcceptClosingPhase::ChildReap)
                    && facts.child_status.is_some_and(|status| !status.success())
                    && let Some(failure) = &facts.failure
                {
                    recovered_exits.insert(
                        process.instance_id.clone(),
                        format!(
                            "{}：显式重试已收束先前异常退出（{}）",
                            process.pending_identity(),
                            failure.technical_detail
                        ),
                    );
                }
            }
            if let Err(error) = process.prepare_normal_with_retry(retry) {
                initial_failures.push(error);
            }
        }
        Ok(ConnectionStopObservation {
            processes,
            mode,
            initial_failures,
            recovered_exits,
        })
    }
}
impl ConnectionStopObservation {
    pub(in crate::agent_runtime) fn retry_idle_commits(&mut self) {
        for process in &self.processes {
            if process.is_settled() && process.retained_for_commit() {
                let retry = process.idle_close_state().and_then(|state| match state {
                    IdleCloseState::Failed(_) => process.retry_idle_close().map(|_| ()),
                    _ => Ok(()),
                });
                if let Err(error) = retry {
                    self.initial_failures.push(error);
                }
            }
        }
    }

    pub(in crate::agent_runtime) fn wait_settled_with(
        self,
        deadline: Instant,
        receive: impl FnOnce(&[Arc<AcpProcess>]) -> Result<(), ErrorInput>,
    ) -> CloseReport {
        let mut report = CloseReport::default();
        report
            .failures
            .extend(self.initial_failures.into_iter().map(|error| CloseFailure {
                resource: None,
                summary: error.as_error().to_string(),
                error,
            }));
        let _observers = self
            .processes
            .iter()
            .map(|process| process.join_close_call())
            .collect::<Vec<_>>();
        let mut failed = BTreeSet::new();
        for process in &self.processes {
            if process.retained_for_commit()
                && matches!(process.idle_close_state(), Ok(IdleCloseState::Failed(_)))
            {
                failed.insert(process.instance_id.clone());
                continue;
            }
            if let Err(error) = process.request_normal() {
                if let Err(error) = process.remember_failure(error) {
                    report.failures.extend(CloseReport::failed(error).failures);
                }
            }
        }
        if self.mode == StopMode::Force {
            let mut requested = Vec::new();
            for process in &self.processes {
                match process.remaining() {
                    Ok(Some(item)) => requested.push(item),
                    Ok(None) => {}
                    Err(error) => report.failures.extend(CloseReport::failed(error).failures),
                }
            }
            for (process, result) in
                AcpProcessOwners::force_group_until(&self.processes, &requested, deadline)
            {
                if let Err(error) = result {
                    if let Err(error) = process.remember_failure(error) {
                        report.failures.extend(CloseReport::failed(error).failures);
                    }
                }
            }
        }
        loop {
            for process in &self.processes {
                if failed.contains(&process.instance_id) {
                    continue;
                }
                if let Err(error) = process.observe_once() {
                    failed.insert(process.instance_id.clone());
                    if let Err(error) = process.remember_failure(error) {
                        report.failures.extend(CloseReport::failed(error).failures);
                    }
                }
            }
            if Instant::now() >= deadline
                || self
                    .processes
                    .iter()
                    .all(|process| process.is_settled() || failed.contains(&process.instance_id))
            {
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }
        if let Err(error) = receive(&self.processes) {
            report.failures.extend(CloseReport::failed(error).failures);
        }
        for process in &self.processes {
            if !process.is_settled() && !failed.contains(&process.instance_id) {
                if let Err(error) = process.observe_in_background() {
                    report.failures.extend(CloseReport::failed(error).failures);
                }
            }
            match process.remaining_snapshot() {
                Ok(Some((item, diagnostic, failed))) => {
                    report
                        .pending
                        .push(format!("{}: {}", process.pending_identity(), item.reason));
                    if failed {
                        report.failures.push(CloseFailure {
                            resource: None,
                            summary: diagnostic.technical_detail.clone(),
                            error: diagnostic.into(),
                        });
                    }
                }
                Ok(None) => {
                    if let Some(recovery) = self.recovered_exits.get(&process.instance_id) {
                        report.recovery.push(recovery.clone());
                    }
                }
                Err(error) => report.failures.extend(CloseReport::failed(error).failures),
            }
        }
        report
    }
}
