use super::*;
use sdable_core::error::ErrorInput;

#[cfg(any(
    test,
    feature = "definition-command-test-support",
    feature = "native-acceptance-test-support"
))]
use crate::control_plane::shutdown::CloseReport;

impl SessionController {
    pub(crate) fn stop_session_runtime(&self, session: &str) -> Result<(), ErrorInput> {
        let sessions = [session.to_owned()];
        let (_claim, _) = self
            .runtime
            .owners
            .claim_session_close(&sessions, None, None)?;
        self.runtime
            .owners
            .stop_session(session, |processes| self.receive_idle_instances(processes))?;
        self.runtime.release_closed_sessions(&sessions)?;
        self.runtime.owners.finish_session_close(&sessions)
    }

    pub(crate) fn connection_work_count(&self) -> Result<usize, ErrorInput> {
        self.runtime.owners.unsettled_count()
    }

    pub(crate) fn fence_connections(&self) -> Result<(), ErrorInput> {
        self.runtime.owners.fence()
    }

    pub(crate) fn begin_exit(&self) -> Result<(), ErrorInput> {
        self.runtime.warmup.stop();
        self.runtime.owners.begin_exit()
    }

    pub(crate) fn resume_connection_admission(&self) {
        self.runtime.owners.resume_admission();
        self.runtime.warmup.resume();
    }

    #[expect(
        clippy::disallowed_methods,
        reason = "The shutdown supervisor awaits this blocking close worker and projects its join failure into the original CloseReport."
    )]
    pub(crate) fn request_stop_connections(
        self: &Arc<Self>,
        supervisor: &crate::control_plane::task_supervisor::TaskSupervisor,
        mode: crate::control_plane::shutdown::StopMode,
        deadline: Instant,
        retry: bool,
    ) -> Result<crate::control_plane::shutdown::CloseObservation, ErrorInput> {
        let mut observation = self.runtime.owners.request_stop(mode)?;
        if retry && mode == crate::control_plane::shutdown::StopMode::Normal {
            observation.retry_idle_commits();
        }
        let sessions = Arc::clone(self);
        crate::control_plane::shutdown::CloseObservation::request_stop(
            supervisor,
            "ACP connections",
            async move {
                let task = tauri::async_runtime::spawn_blocking(move || {
                    if mode == crate::control_plane::shutdown::StopMode::Normal {
                        let grace = (Instant::now() + Duration::from_secs(2)).min(deadline);
                        while sessions.active_turn_count() > 0 && Instant::now() < grace {
                            std::thread::sleep(Duration::from_millis(25));
                        }
                    }
                    let mut report = observation.wait_settled_with(deadline, |processes| {
                        sessions.receive_idle_instances(processes)
                    });
                    loop {
                        let warmup = sessions.runtime.warmup.close_report();
                        if warmup.pending.is_empty() || Instant::now() >= deadline {
                            report.pending.extend(warmup.pending);
                            report.failures.extend(warmup.failures);
                            break;
                        }
                        std::thread::sleep(Duration::from_millis(10));
                    }
                    let hosts = sessions
                        .runtime
                        .acp
                        .lock()
                        .map(|hosts| hosts.values().cloned().collect::<Vec<_>>());
                    match hosts {
                        Ok(hosts) => {
                            for host in hosts {
                                if let Err(error) = host.close_mcp_listener(deadline, retry) {
                                    report.failures.extend(
                                        crate::control_plane::shutdown::CloseReport::failed(error)
                                            .failures,
                                    );
                                }
                            }
                        }
                        Err(_) => report.failures.extend(
                            crate::control_plane::shutdown::CloseReport::failed(
                                "ACP Host map lock poisoned".into(),
                            )
                            .failures,
                        ),
                    }
                    let sdk_hosts = sessions
                        .runtime
                        .sdk
                        .lock()
                        .map(|hosts| hosts.values().cloned().collect::<Vec<_>>());
                    match sdk_hosts {
                        Ok(hosts) => {
                            for host in hosts {
                                host.release_all();
                            }
                        }
                        Err(_) => report.failures.extend(
                            crate::control_plane::shutdown::CloseReport::failed(
                                "SDK Host map lock poisoned".into(),
                            )
                            .failures,
                        ),
                    }
                    report
                });
                match task.await {
                    Ok(report) => report,
                    Err(error) => crate::control_plane::shutdown::CloseReport::failed(
                        crate::response::unwind::tauri_join_failure(
                            "close_agent_connections",
                            error,
                        )
                        .into(),
                    ),
                }
            },
            |_| {},
        )
    }

    #[cfg(any(
        test,
        feature = "definition-command-test-support",
        feature = "native-acceptance-test-support"
    ))]
    pub(crate) fn close_agent_connections(
        &self,
        timeout: Duration,
    ) -> Result<Vec<String>, ErrorInput> {
        let outcome = self.close_connections_for_mode(
            crate::control_plane::shutdown::StopMode::Normal,
            timeout,
        )?;
        if outcome.pending.is_empty() {
            return Ok(outcome.recovery);
        }
        Err(ErrorInput::message(format!(
            "ACP connections remain unconfirmed: {}",
            outcome.pending.join("; ")
        )))
    }

    #[cfg(test)]
    pub(crate) fn request_close_agent_connections(
        &self,
        timeout: Duration,
    ) -> Result<CloseReport, ErrorInput> {
        self.close_connections_for_mode(crate::control_plane::shutdown::StopMode::Normal, timeout)
    }

    #[cfg(test)]
    pub(crate) fn force_close_agent_connections(
        &self,
        timeout: Duration,
    ) -> Result<CloseReport, ErrorInput> {
        self.close_connections_for_mode(crate::control_plane::shutdown::StopMode::Force, timeout)
    }

    #[cfg(any(
        test,
        feature = "definition-command-test-support",
        feature = "native-acceptance-test-support"
    ))]
    fn close_connections_for_mode(
        &self,
        mode: crate::control_plane::shutdown::StopMode,
        timeout: Duration,
    ) -> Result<CloseReport, ErrorInput> {
        let report = self
            .runtime
            .owners
            .request_stop(mode)?
            .wait_settled_with(Instant::now() + timeout, |processes| {
                self.receive_idle_instances(processes)
            });
        if !report.failures.is_empty() {
            return Err(ErrorInput::combined(
                "ACP connection close failed",
                report
                    .failures
                    .into_iter()
                    .map(|failure| failure.error)
                    .collect(),
            ));
        }
        Ok(report)
    }
}

impl SessionController {
    pub(crate) fn observe_session_closing(
        &self,
        previous: &sdable_core::acceptance::AcceptClosing,
    ) -> Result<sdable_core::acceptance::AcceptClosing, ErrorInput> {
        self.runtime.owners.observe_group(previous)
    }

    pub(crate) fn prepare_session_closing(
        &self,
        session_ids: &[String],
        unproven_session_ids: &[String],
        previous: Option<&sdable_core::acceptance::AcceptClosing>,
    ) -> Result<Arc<sdable_core::acceptance::AcceptClosing>, ErrorInput> {
        // A live driver can prove ownership without an ACP child process.
        // It must still confirm release in close_runtime_group below.
        let bound = self.runtime.bound_session_ids()?;
        let unknown = unproven_session_ids
            .iter()
            .filter(|id| !bound.contains(*id))
            .cloned()
            .collect::<Vec<_>>();
        self.runtime
            .owners
            .prepare_group(session_ids, &unknown, previous)
    }

    pub(crate) fn close_session_runtimes(
        &self,
        session_ids: &[String],
        previous: Option<&Arc<sdable_core::acceptance::AcceptClosing>>,
        deadline: Instant,
        progress: Option<(
            &crate::control_plane::domain_progress::DomainProgressProducer,
            &str,
        )>,
    ) -> Result<sdable_core::acceptance::AcceptClosing, ErrorInput> {
        self.close_runtime_group(session_ids, previous, None, deadline, progress)
    }

    pub(crate) fn force_session_runtimes(
        &self,
        requested: &[sdable_core::acceptance::AcceptClosingRemaining],
        previous: Option<&Arc<sdable_core::acceptance::AcceptClosing>>,
        deadline: Instant,
        progress: Option<(
            &crate::control_plane::domain_progress::DomainProgressProducer,
            &str,
        )>,
    ) -> Result<sdable_core::acceptance::AcceptClosing, ErrorInput> {
        let sessions = requested
            .iter()
            .map(|item| item.session_id.clone())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect::<Vec<_>>();
        self.close_runtime_group(&sessions, previous, Some(requested), deadline, progress)
    }

    fn close_runtime_group(
        &self,
        ids: &[String],
        previous: Option<&Arc<sdable_core::acceptance::AcceptClosing>>,
        force: Option<&[sdable_core::acceptance::AcceptClosingRemaining]>,
        deadline: Instant,
        progress: Option<(
            &crate::control_plane::domain_progress::DomainProgressProducer,
            &str,
        )>,
    ) -> Result<sdable_core::acceptance::AcceptClosing, ErrorInput> {
        let owners = &self.runtime.owners;
        let (_claim, sessions) = owners.claim_session_close(ids, previous, force)?;
        let closing = owners.close_group(
            Some(&sessions),
            previous.map(Arc::as_ref),
            force,
            deadline,
            progress,
        )?;
        self.receive_idle_releases(Some(&sessions))?;
        let mut closing = owners.observe_group(&closing)?;
        let mut failures = Vec::new();
        for session in sessions {
            if closing
                .remaining
                .iter()
                .any(|item| item.session_id == session)
            {
                continue;
            }
            let target = std::slice::from_ref(&session);
            if let Err(input) = self.runtime.release_closed_sessions(target) {
                let error =
                    sdable_core::error::ErrorScope::named("agentTransportFailed").capture(input);
                let completed = owners.completed_for_sessions(target)?;
                if completed.is_empty() {
                    failures.push(error.into());
                    continue;
                }
                for mut item in completed {
                    item.reason = error.technical_detail.clone();
                    item.diagnostic = Some(
                        json!({"code":error.code,"data":error.diagnostic_data(),"message":error.technical_detail}),
                    );
                    closing.remaining.push(item);
                }
            } else {
                owners.finish_session_close(target)?;
            }
        }
        if !failures.is_empty() {
            return Err(ErrorInput::combined(
                "Session index release failed",
                failures,
            ));
        }
        Ok(closing)
    }
}
