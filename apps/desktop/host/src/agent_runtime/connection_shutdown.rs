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

    pub(crate) fn stop_project_runtimes(
        &self,
        sessions: &[sdable_core::session::AgentSession],
        mut commit: impl FnMut(&sdable_core::session::AgentSession) -> Result<(), ErrorInput>,
    ) -> Result<Vec<String>, ErrorInput> {
        let owners = &self.runtime.owners;
        let mut claims = Vec::new();
        let mut failures = Vec::new();
        for session in sessions {
            let id = session.id.as_str().to_owned();
            match owners.claim_session_close(std::slice::from_ref(&id), None, None) {
                Ok((claim, _)) => claims.push((session, id, claim)),
                Err(error) => failures.push(error),
            }
        }

        // Start all independent normal closes before observing any slow child.
        // Keep each fence through its own resource and disconnect commits.
        let ids = claims
            .iter()
            .map(|(_, id, _)| id.clone())
            .collect::<Vec<_>>();
        owners.retain_project_commits(&ids)?;
        let (outcome, diagnostics) = owners.close_group_snapshot(
            Some(&ids),
            None,
            None,
            Instant::now() + Duration::from_secs(10),
            None,
            false,
            |processes| self.receive_idle_instances(processes),
        )?;
        let mut released = Vec::new();
        for (session, id, _claim) in claims {
            if outcome.remaining.iter().any(|item| item.session_id == id) {
                continue;
            }
            let target = std::slice::from_ref(&id);
            let result = self
                .runtime
                .release_closed_sessions(target)
                .and_then(|()| commit(session))
                .and_then(|()| owners.finish_session_close(target));
            match result {
                Ok(()) => released.push(id),
                Err(error) => failures.push(error),
            }
        }
        if let Err(error) = AcpProcessOwners::project_session_stop(outcome, diagnostics) {
            failures.insert(0, error);
        }
        let mut failures = failures.into_iter();
        if let Some(primary) = failures.next() {
            let scope = sdable_core::error::ErrorScope::named("agentTransportFailed");
            let mut error = scope.capture(primary);
            for failure in failures {
                error.handling_failed(scope.capture(failure));
            }
            return Err(error.into());
        }
        Ok(released)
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
                    // Snapshot the owners before idle commits can retire their last binding.
                    let hosts = sessions.runtime.runtime_hosts();
                    let sdk_hosts = sessions.runtime.sdk_hosts();
                    let mut failures = Vec::new();
                    if let Ok(hosts) = &sdk_hosts {
                        for host in hosts {
                            if let Err(error) = host.release_sessions(deadline) {
                                failures.push(error);
                            }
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
                    match hosts {
                        Ok(hosts) => {
                            for host in hosts {
                                if let Err(error) = host.close_mcp_listener(deadline, retry) {
                                    failures.push(error);
                                }
                            }
                        }
                        Err(error) => failures.push(error),
                    }
                    match sdk_hosts {
                        Ok(hosts) => {
                            for host in hosts {
                                if let Some(cursor) = host.cursor()
                                    && let Err(error) = cursor.close_listener(deadline, retry)
                                {
                                    failures.push(error);
                                }
                            }
                        }
                        Err(error) => failures.push(error),
                    }
                    for error in failures {
                        report.failures.extend(
                            crate::control_plane::shutdown::CloseReport::failed(error).failures,
                        );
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
