use super::*;

#[derive(Debug, Clone)]
pub(in crate::agent_runtime) enum IdleCloseState {
    Open,
    Pending,
    Failed(ScopedError),
    ResourcesReleased,
}

impl AcpProcess {
    pub(in crate::agent_runtime) fn begin_idle_close_at(
        self: &Arc<Self>,
        selected_at: Instant,
    ) -> Result<IdleCloseState, ErrorInput> {
        if let Some(bridge) = self
            .bridge
            .lock()
            .map_err(|_| "ACP bridge owner lock poisoned")?
            .as_ref()
            && !bridge.try_begin_idle_close(selected_at)?
        {
            return Err("ACP bridge work changed after idle selection; resources retained".into());
        }
        self.begin_idle_close()
    }

    pub(in crate::agent_runtime) fn idle_close_state(&self) -> Result<IdleCloseState, ErrorInput> {
        let facts = self.facts.lock().map_err(|_| "ACP close facts poisoned")?;
        Ok(self.idle_state_from_facts(&facts))
    }

    fn idle_state_from_facts(&self, facts: &CloseFacts) -> IdleCloseState {
        if let Some(error) = facts.failure.clone().or_else(|| self.workers.failure()) {
            return IdleCloseState::Failed(error);
        }
        if self.is_settled() {
            IdleCloseState::ResourcesReleased
        } else if facts.close_requested {
            IdleCloseState::Pending
        } else {
            IdleCloseState::Open
        }
    }

    pub(in crate::agent_runtime) fn wait_idle_close(
        &self,
        deadline: Instant,
    ) -> Result<IdleCloseState, ErrorInput> {
        let mut facts = self.facts.lock().map_err(|_| "ACP close facts poisoned")?;
        loop {
            let state = self.idle_state_from_facts(&facts);
            if !matches!(state, IdleCloseState::Pending) || Instant::now() >= deadline {
                return Ok(state);
            }
            facts = self
                .close_changed
                .wait_timeout(facts, deadline.saturating_duration_since(Instant::now()))
                .map_err(|_| "ACP close wait lock poisoned")?
                .0;
        }
    }

    pub(in crate::agent_runtime) fn remember_idle_commit_failure(
        &self,
        input: ErrorInput,
    ) -> Result<ScopedError, ErrorInput> {
        {
            let mut facts = self.facts.lock().map_err(|_| "ACP close facts poisoned")?;
            let attempt = facts.observation_id.clone();
            facts.phase_attempts.entry("commit").or_insert(attempt);
            facts.begin_phase(AcceptClosingPhase::RecordCommit);
        }
        self.remember_failure(input)?;
        self.facts
            .lock()
            .map_err(|_| "ACP close facts poisoned")?
            .failure
            .clone()
            .ok_or_else(|| "ACP idle commit failure was not retained".into())
    }

    pub(in crate::agent_runtime) fn retire_idle_disconnect_write(&self) {
        self.retained_for_commit.store(false, Ordering::Release);
    }

    pub(in crate::agent_runtime) fn begin_idle_close(
        self: &Arc<Self>,
    ) -> Result<IdleCloseState, ErrorInput> {
        let _observer = self.join_close_call();
        self.retained_for_commit.store(true, Ordering::Release);
        self.prepare_normal_with_retry(false)?;
        if self
            .facts
            .lock()
            .map_err(|_| "ACP close facts poisoned")?
            .failure
            .is_some()
        {
            return self.idle_close_state();
        }
        if let Err(error) = self.request_normal() {
            self.remember_failure(error)?;
        } else if let Err(error) = self.observe_in_background() {
            self.remember_failure(error)?;
        }
        self.idle_close_state()
    }

    pub(in crate::agent_runtime) fn retry_idle_close(
        self: &Arc<Self>,
    ) -> Result<IdleCloseState, ErrorInput> {
        if !self.retained_for_commit() {
            return Err("ACP instance has no admitted idle close to retry".into());
        }
        let state = self.idle_close_state()?;
        if !matches!(state, IdleCloseState::Failed(_)) {
            return Ok(state);
        }
        let _observer = self.join_close_call();
        self.prepare_normal()?;
        if self.is_settled() {
            return self.idle_close_state();
        }
        if let Err(error) = self.request_normal() {
            self.remember_failure(error)?;
        } else if let Err(error) = self.observe_in_background() {
            self.remember_failure(error)?;
        }
        self.idle_close_state()
    }
}

impl AcpProcessOwners {
    pub(in crate::agent_runtime) fn commit_idle_close(
        &self,
        session: &str,
        process: &AcpProcess,
        commit: impl FnOnce() -> Result<(), ErrorInput>,
    ) -> Result<(), ErrorInput> {
        match process.idle_close_state()? {
            IdleCloseState::ResourcesReleased => {}
            IdleCloseState::Failed(error) => return Err(error.into()),
            _ => return Err("ACP instance release is incomplete; indexes retained".into()),
        }
        if let Err(input) = commit() {
            return Err(process.remember_idle_commit_failure(input)?.into());
        }
        self.complete_idle_close(session, &process.instance_id)
    }

    pub(in crate::agent_runtime) fn complete_idle_close(
        &self,
        session: &str,
        instance: &str,
    ) -> Result<(), ErrorInput> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| "ACP ownership lock poisoned")?;
        let process = state
            .processes
            .iter()
            .find(|process| process.session_id == session && process.instance_id == instance)
            .ok_or("Original idle ACP owner is unavailable")?;
        if !matches!(
            process.idle_close_state()?,
            IdleCloseState::ResourcesReleased
        ) {
            return Err("ACP idle resources have not completed; owner retained".into());
        }
        process.retained_for_commit.store(false, Ordering::Release);
        Self::receive_completed(&mut state);
        Ok(())
    }
}
