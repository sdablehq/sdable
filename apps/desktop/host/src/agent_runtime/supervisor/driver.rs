use super::*;
use std::sync::Weak;

pub(in crate::agent_runtime) enum Driver {
    Acp(Arc<AcpHost>),
    Sdk(Arc<SdkHost>),
}

enum Owner {
    Acp(Weak<AcpHost>),
    Sdk(Weak<SdkHost>),
}

pub(super) struct Binding {
    adapter: String,
    owner: Owner,
    uses: usize,
    turn: bool,
    closing: bool,
    release_failed: bool,
}

impl Binding {
    fn upgrade(&self) -> Option<Driver> {
        match &self.owner {
            Owner::Acp(host) => host.upgrade().map(Driver::Acp),
            Owner::Sdk(host) => host.upgrade().map(Driver::Sdk),
        }
    }
}

impl Driver {
    fn binding(&self, adapter: &str) -> Binding {
        let owner = match self {
            Self::Acp(host) => Owner::Acp(Arc::downgrade(host)),
            Self::Sdk(host) => Owner::Sdk(Arc::downgrade(host)),
        };
        Binding {
            adapter: adapter.to_owned(),
            owner,
            uses: 0,
            turn: false,
            closing: false,
            release_failed: false,
        }
    }

    fn same_host(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Acp(a), Self::Acp(b)) => Arc::ptr_eq(a, b),
            (Self::Sdk(a), Self::Sdk(b)) => Arc::ptr_eq(a, b),
            _ => false,
        }
    }

    fn release(&self, session: &str, closed: bool) -> Result<(), ErrorInput> {
        match self {
            Self::Acp(host) if closed => host.release_closed_sessions(&[session.to_owned()]),
            Self::Acp(host) => host.close_session(session),
            Self::Sdk(host) => host.release_session(session),
        }
    }
}

struct Acquisition<'a> {
    supervisor: &'a AgentRuntimeSupervisor,
    session: &'a str,
    driver: Driver,
    turn: bool,
}

impl Drop for Acquisition<'_> {
    fn drop(&mut self) {
        if let Ok(mut bindings) = self.supervisor.bindings.lock()
            && let Some(binding) = bindings.get_mut(self.session)
        {
            binding.uses -= 1;
            if self.turn {
                binding.turn = false;
            }
            if binding.uses == 0 && matches!(self.driver.owns(self.session), Ok(false)) {
                bindings.remove(self.session);
            }
        }
    }
}

impl Driver {
    fn owns(&self, session: &str) -> Result<bool, ErrorInput> {
        match self {
            Driver::Acp(host) => Ok(host
                .servers
                .lock()
                .map_err(|_| "ACP server map lock poisoned")?
                .contains_key(session)),
            Driver::Sdk(host) => Ok(host.owned_session_ids()?.iter().any(|id| id == session)),
        }
    }
}

impl AgentRuntimeSupervisor {
    fn prepared_driver(&self, adapter: &str) -> Result<Option<Driver>, ErrorInput> {
        match self.sdk_host(adapter)? {
            Some(host) => Ok(Some(Driver::Sdk(host))),
            None => Ok(self
                .acp
                .lock()
                .map_err(|_| "ACP host map lock poisoned")?
                .get(adapter)
                .cloned()
                .map(Driver::Acp)),
        }
    }

    pub(in crate::agent_runtime) fn steering_driver(
        &self,
        adapter: &str,
        session: &str,
    ) -> Result<Option<Driver>, ErrorInput> {
        let bindings = self
            .bindings
            .lock()
            .map_err(|_| "Agent binding lock poisoned")?;
        let Some(binding) = bindings.get(session) else {
            return Ok(None);
        };
        if binding.closing || binding.release_failed || binding.adapter != adapter {
            return Ok(None);
        }
        let Some(bound) = binding.upgrade() else {
            return Ok(None);
        };
        Ok(self
            .prepared_driver(adapter)?
            .filter(|current| current.same_host(&bound)))
    }

    fn acquire_driver<'a>(
        &'a self,
        adapter: &str,
        session: &'a str,
        turn: bool,
    ) -> Result<Acquisition<'a>, ErrorInput> {
        let mut bindings = self
            .bindings
            .lock()
            .map_err(|_| "Agent binding lock poisoned")?;
        let driver = self
            .prepared_driver(adapter)?
            .ok_or_else(|| ErrorInput::message(format!("{adapter} Agent host was not prepared")))?;
        let binding = bindings
            .entry(session.to_owned())
            .or_insert_with(|| driver.binding(adapter));
        if binding.closing || binding.release_failed {
            return Err("Agent session is still releasing its driver".into());
        }
        if let Some(bound) = binding.upgrade() {
            if binding.adapter != adapter || !bound.same_host(&driver) {
                return Err("Original Agent driver still holds this session".into());
            }
        } else {
            *binding = driver.binding(adapter);
        }
        if turn && binding.turn {
            return Err("Session already has Turn in progress".into());
        }
        binding.uses += 1;
        binding.turn |= turn;
        Ok(Acquisition {
            supervisor: self,
            session,
            driver,
            turn,
        })
    }

    pub(super) fn release_driver(&self, session: &str, closed: bool) -> Result<(), ErrorInput> {
        let driver = {
            let mut bindings = self
                .bindings
                .lock()
                .map_err(|_| "Agent binding lock poisoned")?;
            if let Some(binding) = bindings.get_mut(session) {
                if binding.uses > 0 || binding.closing {
                    return Err("Agent session is in use or already closing".into());
                }
                let Some(owner) = binding.upgrade() else {
                    bindings.remove(session);
                    return Ok(());
                };
                binding.closing = true;
                owner
            } else {
                let hosts = self
                    .acp
                    .lock()
                    .map_err(|_| "ACP host map lock poisoned")?
                    .iter()
                    .map(|(id, host)| (id.clone(), Driver::Acp(host.clone())))
                    .collect::<Vec<_>>();
                let mut found = None;
                for (adapter, owner) in hosts {
                    if owner.owns(session)? {
                        if found.is_some() {
                            return Err("Ambiguous unbound Agent session".into());
                        }
                        found = Some((adapter, owner));
                    }
                }
                let Some((adapter, owner)) = found else {
                    return Ok(());
                };
                let mut binding = owner.binding(&adapter);
                binding.closing = true;
                bindings.insert(session.to_owned(), binding);
                owner
            }
        };
        let result = driver.release(session, closed);
        let mut bindings = self
            .bindings
            .lock()
            .map_err(|_| "Agent binding lock poisoned")?;
        if result.is_ok() {
            bindings.remove(session);
        } else if let Some(binding) = bindings.get_mut(session) {
            binding.closing = false;
            binding.release_failed = true;
        }
        result
    }
    pub(in crate::agent_runtime) fn read_native_history_page(
        &self,
        adapter: &str,
        session_id: &str,
        cwd: &Path,
        model: &str,
        permission_mode: agents::AgentPermissionMode,
        request: AgentNativeHistoryRequest,
    ) -> Result<AgentHistoryReadResult, ErrorInput> {
        let acquired = self.acquire_driver(adapter, session_id, false)?;
        match &acquired.driver {
            Driver::Sdk(host) => host.read_history(),
            Driver::Acp(host) => {
                host.read_native_history_page(session_id, cwd, model, permission_mode, request)
            }
        }
    }
    pub(in crate::agent_runtime) fn history_read_mode(
        &self,
        adapter: &str,
        session_id: &str,
        model: &str,
        permission_mode: agents::AgentPermissionMode,
    ) -> Result<AgentHistoryReadMode, ErrorInput> {
        let acquired = self.acquire_driver(adapter, session_id, false)?;
        match &acquired.driver {
            Driver::Sdk(host) => Ok(host.history_read_mode()),
            Driver::Acp(host) => host.history_read_mode(session_id, model, permission_mode),
        }
    }
    pub(in crate::agent_runtime) fn read_full_history(
        &self,
        adapter: &str,
        session_id: &str,
        provider_session_id: &str,
        cwd: &Path,
        model: &str,
        permission_mode: agents::AgentPermissionMode,
    ) -> Result<AgentHistoryReadResult, ErrorInput> {
        let acquired = self.acquire_driver(adapter, session_id, false)?;
        match &acquired.driver {
            Driver::Sdk(host) => host.read_history(),
            Driver::Acp(host) => {
                host.read_full_history(session_id, provider_session_id, cwd, model, permission_mode)
            }
        }
    }
    #[cfg(test)]
    pub(in crate::agent_runtime) fn run_turn<F, G>(
        &self,
        session_id: &str,
        adapter: &str,
        request: AgentTurnRequest<'_, impl AcpPrompt>,
        on_dispatched: G,
        mut on_delta: F,
    ) -> Result<AgentTurnOutput, agents::AgentTurnFailure>
    where
        F: FnMut(&AgentTurnSnapshot),
        G: FnMut() -> Result<(), ErrorInput>,
    {
        self.run_turn_bound(
            session_id,
            adapter,
            request,
            None,
            |_, _| Ok(()),
            on_dispatched,
            |snapshot, _| on_delta(snapshot),
        )
    }

    pub(in crate::agent_runtime) fn run_turn_bound<F, G, H>(
        &self,
        session_id: &str,
        adapter: &str,
        request: AgentTurnRequest<'_, impl AcpPrompt>,
        rework: Option<ReworkPrompt>,
        mut on_opened: H,
        mut on_dispatched: G,
        mut on_delta: F,
    ) -> Result<AgentTurnOutput, agents::AgentTurnFailure>
    where
        F: FnMut(&AgentTurnSnapshot, AcpStreamUpdate),
        G: FnMut() -> Result<(), ErrorInput>,
        H: FnMut(&str, &Path) -> Result<(), ErrorInput>,
    {
        self.warmup.cancel(adapter);

        let acquired = self.acquire_driver(adapter, session_id, true)?;
        match &acquired.driver {
            Driver::Sdk(host) => {
                if rework.is_some() {
                    return Err(ErrorInput::message(format!(
                        "{adapter} execution binding has no Rework handoff contract"
                    ))
                    .into());
                }
                host.run_turn_bound(
                    session_id,
                    request,
                    &mut on_opened,
                    &mut on_dispatched,
                    &mut on_delta,
                )
            }
            Driver::Acp(host) => host.run_turn_bound_with_material(
                session_id,
                request,
                rework,
                &mut on_opened,
                &mut on_dispatched,
                &mut on_delta,
            ),
        }
    }
}
