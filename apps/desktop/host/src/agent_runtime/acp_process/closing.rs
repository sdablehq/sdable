use super::*;

#[cfg(unix)]
pub(super) fn child_has_exited(child: &Child) -> Result<bool, ErrorInput> {
    let mut info: libc::siginfo_t = unsafe { std::mem::zeroed() };
    let result = unsafe {
        libc::waitid(
            libc::P_PID,
            child.id() as libc::id_t,
            &mut info,
            libc::WEXITED | libc::WNOHANG | libc::WNOWAIT,
        )
    };
    if result != 0 {
        return Err(ErrorInput::source(std::io::Error::last_os_error())
            .context("Could not observe ACP child before normal-close notification"));
    }
    Ok(unsafe { info.si_pid() } != 0)
}

impl AcpProcess {
    pub(super) fn prepare_normal(&self) -> Result<(), ErrorInput> {
        self.prepare_normal_with_retry(true)
    }
    pub(super) fn prepare_normal_with_retry(&self, retry: bool) -> Result<(), ErrorInput> {
        let mut facts = self.facts.lock().map_err(|_| "ACP close facts poisoned")?;
        facts.close_requested = true;
        if facts.observation_id.is_empty() {
            facts.observation_id = fresh_identity();
        }
        if retry && facts.failure.is_some() && self.requesters.load(Ordering::Acquire) <= 1 {
            facts.observation_id = fresh_identity();
            facts.pending_diagnostic = None;
            if let Some(phase) = facts.failure_phase {
                let completed = match phase {
                    AcceptClosingPhase::ProtocolNotification => {
                        facts.protocol_complete && !self.is_open()
                    }
                    AcceptClosingPhase::ChildReap => facts.child_status.is_some(),
                    AcceptClosingPhase::ResourceVerification => facts.resources_complete,
                    AcceptClosingPhase::OutputDrain => self.is_settled(),
                    _ => false,
                };
                if !completed {
                    let attempt = facts.observation_id.clone();
                    facts
                        .phase_attempts
                        .insert(registry::phase_key(phase), attempt);
                }
            }
            facts.failure = None;
            facts.failure_phase = None;
            facts.retry_protocol = !facts.protocol_complete;
            facts.retry_bridge = true;
            self.workers.acknowledge_completed_failure();
        }
        let observation = facts.observation_id.clone();
        for phase in ["notification", "child", "resources", "output"] {
            facts
                .phase_attempts
                .entry(phase)
                .or_insert_with(|| observation.clone());
        }
        Ok(())
    }
    pub(super) fn request_normal(&self) -> Result<(), ErrorInput> {
        {
            let mut facts = self.facts.lock().map_err(|_| "ACP close facts poisoned")?;
            if let Some(error) = facts.failure.clone() {
                return Err(error.into());
            }
            if self.is_settled() {
                return Ok(());
            }
            facts.notification_started = true;
            facts.start_instance();
        }
        let _permit = match self.advance.try_lock() {
            Ok(permit) => permit,
            Err(std::sync::TryLockError::WouldBlock) => return Ok(()),
            Err(_) => return Err("ACP close permit poisoned".into()),
        };
        self.facts
            .lock()
            .map_err(|_| "ACP close facts poisoned")?
            .begin_phase(AcceptClosingPhase::ProtocolNotification);
        self.notify_protocol()
    }
    fn notify_protocol(&self) -> Result<(), ErrorInput> {
        let mut protocol = self
            .protocol
            .lock()
            .map_err(|_| "ACP close protocol poisoned")?;
        if let Some(protocol) = protocol.as_mut() {
            let mut facts = self.facts.lock().map_err(|_| "ACP close facts poisoned")?;
            if facts.protocol_complete {
                return Ok(());
            }
            #[cfg(unix)]
            if protocol.has_unsent_notifications_only() {
                match self.child.try_lock() {
                    Ok(child) => {
                        if let Some(child) = child.as_ref()
                            && child_has_exited(child)?
                        {
                            facts.protocol_complete = true;
                            return Ok(());
                        }
                    }
                    Err(std::sync::TryLockError::WouldBlock) => {}
                    Err(_) => return Err("ACP child lock poisoned".into()),
                }
            }
            if facts.retry_protocol {
                protocol.retry_failed();
                facts.retry_protocol = false;
            }
            drop(facts);
            protocol.notify()?;
        }
        Ok(())
    }
    pub(super) fn observe_once(&self) -> Result<(), ErrorInput> {
        if self.is_settled() {
            return Ok(());
        }
        if let Some(error) = self
            .facts
            .lock()
            .map_err(|_| "ACP close facts poisoned")?
            .failure
            .clone()
        {
            return Err(error.into());
        }
        let _permit = match self.advance.try_lock() {
            Ok(permit) => permit,
            Err(std::sync::TryLockError::WouldBlock) => return Ok(()),
            Err(_) => return Err("ACP close permit poisoned".into()),
        };
        if !self
            .facts
            .lock()
            .map_err(|_| "ACP close facts poisoned")?
            .notification_started
        {
            return Ok(());
        }
        if !self
            .facts
            .lock()
            .map_err(|_| "ACP close facts poisoned")?
            .protocol_complete
        {
            self.facts
                .lock()
                .map_err(|_| "ACP close facts poisoned")?
                .begin_phase(AcceptClosingPhase::ProtocolNotification);
            self.notify_protocol()?;
        }
        {
            let mut facts = self.facts.lock().map_err(|_| "ACP close facts poisoned")?;
            if !facts.protocol_complete {
                facts.begin_phase(AcceptClosingPhase::ProtocolNotification);
                facts.protocol_complete = self
                    .protocol
                    .lock()
                    .map_err(|_| "ACP close protocol poisoned")?
                    .as_mut()
                    .map_or(Ok(true), CloseProtocol::observe)?;
                if !facts.protocol_complete {
                    return Ok(());
                }
            }
        }
        match self.stdin.try_lock() {
            Ok(mut input) => {
                input.take();
            }
            Err(std::sync::TryLockError::WouldBlock) => return Ok(()),
            Err(_) => return Err("ACP stdin lock poisoned".into()),
        }
        self.facts
            .lock()
            .map_err(|_| "ACP close facts poisoned")?
            .begin_phase(AcceptClosingPhase::ResourceVerification);
        let scope_proof = if self
            .facts
            .lock()
            .map_err(|_| "ACP close facts poisoned")?
            .resources_complete
        {
            Ok(true)
        } else {
            self.refresh_scope()
        };
        self.facts
            .lock()
            .map_err(|_| "ACP close facts poisoned")?
            .begin_phase(AcceptClosingPhase::ProtocolNotification);
        let notification = self.notify_provider();
        if notification.is_ok() {
            self.facts
                .lock()
                .map_err(|_| "ACP close facts poisoned")?
                .finish_phase(AcceptClosingPhase::ProtocolNotification);
        }
        if let Err(primary) = scope_proof {
            self.facts
                .lock()
                .map_err(|_| "ACP close facts poisoned")?
                .begin_phase(AcceptClosingPhase::ResourceVerification);
            return Err(match notification {
                Ok(()) => primary,
                Err(handling) => ErrorInput::combined(
                    "ACP observation and notification failed",
                    vec![primary, handling],
                ),
            });
        }
        notification?;
        {
            let mut facts = self.facts.lock().map_err(|_| "ACP close facts poisoned")?;
            facts.begin_phase(AcceptClosingPhase::ResourceVerification);
            if !scope_proof? {
                return Ok(());
            }
            facts.resources_complete = true;
            facts.finish_phase(AcceptClosingPhase::ResourceVerification);
        }
        {
            let mut facts = self.facts.lock().map_err(|_| "ACP close facts poisoned")?;
            if facts.child_status.is_none() {
                facts.begin_phase(AcceptClosingPhase::ChildReap);
                let mut child = match self.child.try_lock() {
                    Ok(child) => child,
                    Err(std::sync::TryLockError::WouldBlock) => return Ok(()),
                    Err(_) => return Err("ACP child lock poisoned".into()),
                };
                if let Some(status) = child
                    .as_mut()
                    .ok_or("ACP child ownership unavailable")?
                    .try_wait()
                    .map_err(ErrorInput::from)?
                {
                    facts.child_status = Some(status);
                    facts.finish_phase(AcceptClosingPhase::ChildReap);
                    if let Ok(scope) = self
                        .scope
                        .lock()
                        .map_err(|_| "ACP scope lock poisoned")?
                        .as_mut()
                    {
                        scope.root_reaped();
                    }
                    let forced_exit = {
                        #[cfg(unix)]
                        {
                            use std::os::unix::process::ExitStatusExt;
                            facts.force_started && status.signal() == Some(libc::SIGKILL)
                        }
                        #[cfg(not(unix))]
                        {
                            false
                        }
                    };
                    let expected = forced_exit
                        || (!status.success()
                            && self.close_notified.load(Ordering::Acquire)
                            && self.provider.expected_connection_close(status));
                    crate::runtime_log::host_diagnostics::crashes::child(
                        "agent",
                        &self.instance_id,
                        self.pid,
                        status,
                        expected,
                    );
                    if !status.success() && !expected {
                        return Err(sdable_core::error::ErrorInput::message(format!(
                            "{} ACP connection exited abnormally ({status}); direct Child was reaped, remaining responsibilities retained",
                            self.label
                        )));
                    }
                }
                if facts.child_status.is_none() {
                    return Ok(());
                }
            }
        }
        let mut facts = self.facts.lock().map_err(|_| "ACP close facts poisoned")?;
        facts.begin_phase(AcceptClosingPhase::OutputDrain);
        if !self.workers.readers_complete() {
            return Ok(());
        }
        if let Some(error) = self.workers.failure() {
            return Err(error.into());
        }
        drop(facts);
        let mut bridge = self
            .bridge
            .lock()
            .map_err(|_| "ACP bridge owner lock poisoned")?;
        if let Some(current) = bridge.as_ref() {
            let retry = self
                .facts
                .lock()
                .map_err(|_| "ACP close facts poisoned")?
                .retry_bridge;
            if retry {
                current.retry_close()?;
            } else {
                current.close()?;
            }
            bridge.take();
        }
        drop(bridge);
        #[cfg(target_os = "macos")]
        self.release_process_writers()?;
        let mut facts = self.facts.lock().map_err(|_| "ACP close facts poisoned")?;
        facts.finish_phase(AcceptClosingPhase::OutputDrain);
        if let Some(time) = facts.instance_time.as_mut() {
            finish_time(time);
        }
        self.settled.store(true, Ordering::Release);
        self.close_changed.notify_all();
        Ok(())
    }
    fn refresh_scope(&self) -> Result<bool, ErrorInput> {
        self.scope
            .lock()
            .map_err(|_| "ACP scope lock poisoned")?
            .as_mut()
            .map_err(|reason| ErrorInput::from(reason.clone()))?
            .observe()
            .inspect_err(|_| {
                crate::runtime_log::host_diagnostics::crashes::agent_gap(
                    &self.instance_id,
                    self.pid,
                );
            })
    }
    pub(super) fn observe_until(&self, deadline: Instant) -> Result<(), ErrorInput> {
        loop {
            self.observe_once()?;
            if self.is_settled() || Instant::now() >= deadline {
                return Ok(());
            }
            thread::sleep(Duration::from_millis(10));
        }
    }
    pub(super) fn remember_failure(&self, input: ErrorInput) -> Result<(), ErrorInput> {
        let mut error = ErrorScope::named("agentTransportFailed").capture(input);
        if let Some(context) = error.context.as_object_mut() {
            context.insert("sessionId".into(), self.session_id.clone().into());
            context.insert("instanceId".into(), self.instance_id.clone().into());
            context.insert(
                "observationId".into(),
                self.facts
                    .lock()
                    .map_err(|_| "ACP close facts poisoned")?
                    .observation_id
                    .clone()
                    .into(),
            );
            context.insert(
                "phase".into(),
                json!(
                    self.facts
                        .lock()
                        .map_err(|_| "ACP close facts poisoned")?
                        .phase
                ),
            );
        }
        self.workers.record("acpConnectionClose", &mut error);
        let mut facts = self.facts.lock().map_err(|_| "ACP close facts poisoned")?;
        let phase = facts.phase;
        facts.finish_phase(phase);
        let attempt_key = registry::phase_key(phase);
        if let Some(attempt) = facts.phase_attempts.get(attempt_key).cloned() {
            facts
                .failed_attempts
                .insert(format!("{attempt_key}:{attempt}"));
        }
        if facts.failure.is_none() {
            facts.failure_phase = Some(phase);
        }
        if let Some(primary) = facts.failure.as_mut() {
            primary.handling_failed(error);
        } else {
            facts.failure = Some(error);
        }
        self.close_changed.notify_all();
        Ok(())
    }
    pub(super) fn remaining(&self) -> Result<Option<AcceptClosingRemaining>, ErrorInput> {
        Ok(self
            .remaining_snapshot()?
            .map(|(remaining, _, _)| remaining))
    }
    pub(in crate::agent_runtime) fn remaining_snapshot(
        &self,
    ) -> Result<Option<(AcceptClosingRemaining, ScopedError, bool)>, ErrorInput> {
        if self.is_settled() && !self.retained_for_commit() {
            return Ok(None);
        }
        let mut facts = self.facts.lock().map_err(|_| "ACP close facts poisoned")?;
        let failure = facts.failure.clone().or_else(|| self.workers.failure());
        let item = AcceptClosingRemaining {
            session_id: self.session_id.clone(), instance_id: self.instance_id.clone(),
            observation_id: facts.observation_id.clone(), phase: facts.phase,
            reason: failure.as_ref().map_or_else(|| format!("{}: {:?} remains unconfirmed", self.label, facts.phase), |error| error.technical_detail.clone()),
            diagnostic: failure.as_ref().map(|error| json!({"code":error.code,"data":error.diagnostic_data(),"message":error.technical_detail})),
        };
        let mut item = item;
        if self.is_settled() && self.retained_for_commit() {
            item.phase = AcceptClosingPhase::RecordCommit;
            if failure.is_none() {
                item.reason = "Connection resources ended; idle disconnect fact must commit before owner release".into();
            }
        }
        let failed = failure.is_some();
        let diagnostic = failure.unwrap_or_else(|| {
            facts
                .pending_diagnostic
                .get_or_insert_with(|| {
                    ErrorScope::named("agentTransportFailed")
                        .message("ACP Session close remains unconfirmed; owner retained")
                })
                .clone()
        });
        Ok(Some((item, diagnostic, failed)))
    }
    pub(super) fn force_until(
        &self,
        requested: &AcceptClosingRemaining,
        deadline: Instant,
    ) -> Result<bool, ErrorInput> {
        let _permit = match self.advance.try_lock() {
            Ok(permit) => permit,
            Err(std::sync::TryLockError::WouldBlock) => return Ok(false),
            Err(_) => return Err("ACP close permit poisoned".into()),
        };
        {
            let facts = self.facts.lock().map_err(|_| "ACP close facts poisoned")?;
            if requested.session_id != self.session_id
                || requested.instance_id != self.instance_id
                || requested.observation_id.is_empty()
                || requested.observation_id != facts.observation_id
                || !facts.notification_started
            {
                return Err("ACP force close lacks a matching normal-close observation for this exact instance".into());
            }
        }
        if self.is_settled() {
            return Ok(true);
        }
        if self
            .facts
            .lock()
            .map_err(|_| "ACP close facts poisoned")?
            .resources_complete
        {
            drop(_permit);
            return self.observe_until(deadline).map(|()| true);
        }
        self.facts
            .lock()
            .map_err(|_| "ACP close facts poisoned")?
            .begin_phase(AcceptClosingPhase::ResourceVerification);
        self.facts
            .lock()
            .map_err(|_| "ACP close facts poisoned")?
            .force_started = true;
        let complete = self
            .scope
            .lock()
            .map_err(|_| "ACP scope lock poisoned")?
            .as_mut()
            .map_err(|reason| ErrorInput::from(reason.clone()))?
            .force(deadline)?;
        if !complete {
            return Ok(true);
        }
        {
            let mut facts = self.facts.lock().map_err(|_| "ACP close facts poisoned")?;
            facts.protocol_complete = true;
            facts.protocol_forced = true;
            facts.finish_phase(AcceptClosingPhase::ProtocolNotification);
        }
        self.stdin
            .try_lock()
            .map_err(|_| "ACP stdin is busy or poisoned")?
            .take();
        drop(_permit);
        self.observe_until(deadline).map(|()| true)
    }
}
