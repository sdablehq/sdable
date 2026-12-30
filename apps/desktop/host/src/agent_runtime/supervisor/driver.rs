use super::*;
use crate::agent_runtime::steering::SteeringRoute;
use std::sync::Weak;

pub(super) type Driver = Arc<dyn SessionDriver>;

pub(in crate::agent_runtime) trait SessionDriver:
    std::any::Any + Send + Sync
{
    fn owns(&self, session: &str) -> Result<bool, ErrorInput>;
    fn require_ready(&self, _session: &str) -> Result<(), ErrorInput> {
        Ok(())
    }
    fn release(&self, session: &str, closed: bool) -> Result<(), ErrorInput>;
    fn release_for_handoff(&self, session: &str) -> Result<(), ErrorInput> {
        self.release(session, false)
    }
    fn history_mode(
        &self,
        session: &str,
        model: &str,
        permission: agents::AgentPermissionMode,
    ) -> Result<AgentHistoryReadMode, ErrorInput>;
    fn read(
        &self,
        session: &str,
        cwd: &Path,
        model: &str,
        permission: agents::AgentPermissionMode,
        source: History<'_>,
    ) -> Result<AgentHistoryReadResult, ErrorInput>;
    fn run(&self, turn: Turn<'_>) -> Result<AgentTurnOutput, agents::AgentTurnFailure>;
    fn steering(
        self: Arc<Self>,
        id: &SessionId,
        wait: bool,
    ) -> Result<Option<Arc<dyn SteeringRoute>>, ErrorInput>;
    fn steering_capability(&self) -> Option<bool>;
}

pub(in crate::agent_runtime) enum History<'a> {
    Page(AgentNativeHistoryRequest),
    Full(&'a str, Option<&'a [PathBuf]>),
}

pub(in crate::agent_runtime) struct Turn<'a> {
    session: &'a str,
    adapter: &'a str,
    request: AgentTurnRequest<'a, &'a dyn AcpPrompt>,
    rework: Option<ReworkPrompt>,
    opened: &'a mut dyn FnMut(&str, &Path) -> Result<(), ErrorInput>,
    dispatched: &'a mut dyn FnMut() -> Result<(), ErrorInput>,
    delta: &'a mut dyn FnMut(&AgentTurnSnapshot, AcpStreamUpdate),
}

impl SessionDriver for AcpHost {
    fn require_ready(&self, session: &str) -> Result<(), ErrorInput> {
        if let Some(server) = self
            .servers
            .lock()
            .map_err(|_| "ACP server map lock poisoned")?
            .get(session)
        {
            server.require_acquisition_settled()?;
        }
        Ok(())
    }

    fn owns(&self, session: &str) -> Result<bool, ErrorInput> {
        Ok(self
            .servers
            .lock()
            .map_err(|_| "ACP server map lock poisoned")?
            .contains_key(session))
    }

    fn release_for_handoff(&self, session: &str) -> Result<(), ErrorInput> {
        self.retire_session_connection(session)
    }

    fn release(&self, session: &str, closed: bool) -> Result<(), ErrorInput> {
        if closed {
            self.release_closed_sessions(&[session.to_owned()])
        } else {
            self.close_session(session)
        }
    }

    fn history_mode(
        &self,
        session: &str,
        model: &str,
        permission: agents::AgentPermissionMode,
    ) -> Result<AgentHistoryReadMode, ErrorInput> {
        self.history_read_mode(session, model, permission)
    }

    fn read(
        &self,
        session: &str,
        cwd: &Path,
        model: &str,
        permission: agents::AgentPermissionMode,
        source: History<'_>,
    ) -> Result<AgentHistoryReadResult, ErrorInput> {
        match source {
            History::Page(request) => {
                self.read_native_history_page(session, cwd, model, permission, request)
            }
            History::Full(native, roots) => {
                self.read_full_history_with_roots(session, native, cwd, model, permission, roots)
            }
        }
    }

    fn run(&self, mut turn: Turn<'_>) -> Result<AgentTurnOutput, agents::AgentTurnFailure> {
        self.run_turn_bound_with_material(
            turn.session,
            turn.request,
            turn.rework,
            &mut turn.opened,
            &mut turn.dispatched,
            &mut turn.delta,
        )
    }

    fn steering(
        self: Arc<Self>,
        id: &SessionId,
        wait: bool,
    ) -> Result<Option<Arc<dyn SteeringRoute>>, ErrorInput> {
        self.steering_route(id, wait)
    }

    fn steering_capability(&self) -> Option<bool> {
        None
    }
}

impl SessionDriver for SdkHost {
    fn require_ready(&self, session: &str) -> Result<(), ErrorInput> {
        if let Some(cursor) = self.cursor() {
            cursor.require_session_ready(session)?;
        }
        Ok(())
    }

    fn owns(&self, session: &str) -> Result<bool, ErrorInput> {
        Ok(self.owned_session_ids()?.iter().any(|id| id == session))
    }

    fn release(&self, session: &str, _closed: bool) -> Result<(), ErrorInput> {
        self.release_session(session)
    }

    fn history_mode(
        &self,
        _: &str,
        _: &str,
        _: agents::AgentPermissionMode,
    ) -> Result<AgentHistoryReadMode, ErrorInput> {
        Ok(self.history_read_mode())
    }

    fn read(
        &self,
        _: &str,
        _: &Path,
        _: &str,
        _: agents::AgentPermissionMode,
        _: History<'_>,
    ) -> Result<AgentHistoryReadResult, ErrorInput> {
        self.read_history()
    }

    fn run(&self, mut turn: Turn<'_>) -> Result<AgentTurnOutput, agents::AgentTurnFailure> {
        if turn.rework.is_some() {
            return Err(ErrorInput::message(format!(
                "{} execution binding has no Rework handoff contract",
                turn.adapter
            ))
            .into());
        }
        self.run_turn_bound(
            turn.session,
            turn.request,
            &mut turn.opened,
            &mut turn.dispatched,
            &mut turn.delta,
        )
    }

    fn steering(
        self: Arc<Self>,
        id: &SessionId,
        wait: bool,
    ) -> Result<Option<Arc<dyn SteeringRoute>>, ErrorInput> {
        self.steering_route(id, wait)
    }

    fn steering_capability(&self) -> Option<bool> {
        Some(self.supports_steering())
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Release {
    Absent,
    Released,
}

// Invalidation keeps the old owner available for one orderly handoff.
// A failed compensation or close can only be retried by explicit cleanup.
enum Owner {
    Published(Weak<dyn SessionDriver>),
    Retired(Driver),
    Cleanup(Driver),
}

impl Owner {
    fn upgrade(&self) -> Option<Driver> {
        match self {
            Self::Published(owner) => owner.upgrade(),
            Self::Retired(owner) | Self::Cleanup(owner) => Some(owner.clone()),
        }
    }
}

pub(super) struct Binding {
    adapter: String,
    owner: Owner,
    identity: Option<(String, PathBuf)>,
    uses: usize,
    turn: Option<Admission>,
    closing: bool,
}

impl Binding {
    fn new(adapter: &str, driver: &Driver) -> Self {
        Self {
            adapter: adapter.to_owned(),
            owner: Owner::Published(Arc::downgrade(driver)),
            identity: None,
            uses: 0,
            turn: None,
            closing: false,
        }
    }
}

struct Acquisition<'a> {
    supervisor: &'a AgentRuntimeSupervisor,
    session: &'a str,
    driver: Driver,
    admission: Option<Admission>,
    opened: Option<(String, PathBuf)>,
}

impl Drop for Acquisition<'_> {
    fn drop(&mut self) {
        if let Ok(mut bindings) = self.supervisor.bindings.lock()
            && let Some(binding) = bindings.get_mut(self.session)
        {
            binding.uses -= 1;
            if let Some(admission) = &self.admission {
                admission.retire();
                binding.turn = None;
                if let Some(identity) = self.opened.take() {
                    binding.identity = Some(identity);
                }
            }
            if binding.uses == 0 && matches!(self.driver.owns(self.session), Ok(false)) {
                bindings.remove(self.session);
            } else if binding.uses == 0 && self.driver.require_ready(self.session).is_err() {
                binding.owner = Owner::Cleanup(self.driver.clone());
            }
        }
    }
}

impl AgentRuntimeSupervisor {
    // Maintenance sees retained owners without making them selectable again.
    pub(super) fn maintenance_hosts<T: SessionDriver>(
        &self,
        published: &registry::Hosts<T>,
    ) -> Result<Vec<Arc<T>>, ErrorInput> {
        let bindings = self
            .bindings
            .lock()
            .map_err(|_| "Agent binding lock poisoned")?;
        let mut hosts = published.lock()?.values().cloned().collect::<Vec<_>>();
        for binding in bindings.values() {
            if let Owner::Retired(owner) | Owner::Cleanup(owner) = &binding.owner {
                let erased: Arc<dyn std::any::Any + Send + Sync> = owner.clone();
                if let Ok(host) = erased.downcast::<T>()
                    && !hosts.iter().any(|current| Arc::ptr_eq(current, &host))
                {
                    hosts.push(host);
                }
            }
        }
        Ok(hosts)
    }

    pub(super) fn idle_owner_matches(
        &self,
        session: &str,
        host: &Arc<AcpHost>,
    ) -> Result<bool, ErrorInput> {
        let bindings = self
            .bindings
            .lock()
            .map_err(|_| "Agent binding lock poisoned")?;
        if let Some(binding) = bindings.get(session) {
            let target: Driver = host.clone();
            return Ok(!binding.closing
                && binding.uses == 0
                && !matches!(binding.owner, Owner::Cleanup(_))
                && binding
                    .owner
                    .upgrade()
                    .is_some_and(|owner| Arc::ptr_eq(&owner, &target)));
        }
        Ok(self
            .acp
            .lock()?
            .values()
            .any(|current| Arc::ptr_eq(current, host)))
    }

    pub(in crate::agent_runtime) fn bound_session_ids(
        &self,
    ) -> Result<BTreeSet<String>, ErrorInput> {
        let sessions = self
            .bindings
            .lock()
            .map_err(|_| "Agent binding lock poisoned")?
            .iter()
            .filter_map(|(session, binding)| {
                binding
                    .owner
                    .upgrade()
                    .map(|driver| (session.clone(), driver))
            })
            .collect::<Vec<_>>();
        let mut ids = BTreeSet::new();
        for (session, driver) in sessions {
            if driver.owns(&session)? {
                ids.insert(session);
            }
        }
        Ok(ids)
    }

    pub(super) fn prepared_driver(&self, adapter: &str) -> Result<Option<Driver>, ErrorInput> {
        Ok(self
            .drivers
            .lock()
            .map_err(|_| "Agent driver registry poisoned")?
            .driver(adapter))
    }

    #[cfg(test)]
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
        if binding.closing
            || !matches!(binding.owner, Owner::Published(_))
            || binding.adapter != adapter
        {
            return Ok(None);
        }
        let Some(bound) = binding.owner.upgrade() else {
            return Ok(None);
        };
        Ok(self
            .prepared_driver(adapter)?
            .filter(|current| Arc::ptr_eq(current, &bound)))
    }

    pub(in crate::agent_runtime) fn steering_binding(
        &self,
        adapter: &str,
        session: &str,
    ) -> Result<Option<(Driver, Admission)>, ErrorInput> {
        let bindings = self
            .bindings
            .lock()
            .map_err(|_| "Agent binding lock poisoned")?;
        let Some(binding) = bindings.get(session) else {
            return Ok(None);
        };
        if binding.closing
            || !matches!(binding.owner, Owner::Published(_))
            || binding.adapter != adapter
        {
            return Ok(None);
        }
        let Some(admission) = binding
            .turn
            .as_ref()
            .filter(|a| a.is_current() && a.dispatched.load(Ordering::Acquire))
        else {
            return Ok(None);
        };
        Ok(binding
            .owner
            .upgrade()
            .map(|driver| (driver, admission.clone())))
    }

    #[cfg(test)]
    pub(in crate::agent_runtime) fn hold_test_turn<'a>(
        &'a self,
        adapter: &str,
        session: &'a str,
    ) -> Result<impl Drop + 'a, ErrorInput> {
        let turn = self.acquire_driver(adapter, session, true)?;
        turn.admission
            .as_ref()
            .unwrap()
            .dispatched
            .store(true, Ordering::Release);
        Ok(turn)
    }

    #[cfg(test)]
    fn acquire_driver<'a>(
        &'a self,
        adapter: &str,
        session: &'a str,
        turn: bool,
    ) -> Result<Acquisition<'a>, ErrorInput> {
        self.acquire_for(adapter, session, turn, None)
    }

    fn acquire_for<'a>(
        &'a self,
        adapter: &str,
        session: &'a str,
        turn: bool,
        identity: Option<(&str, &Path)>,
    ) -> Result<Acquisition<'a>, ErrorInput> {
        // Keep both drivers alive past the index guard, including error paths.
        let (driver, publication);
        let retiring;
        let mut bindings = self
            .bindings
            .lock()
            .map_err(|_| "Agent binding lock poisoned")?;
        (driver, publication) = self
            .drivers
            .lock()
            .map_err(|_| "Agent driver registry poisoned")?
            .select(adapter)
            .ok_or_else(|| ErrorInput::message(format!("{adapter} Agent host was not prepared")))?;
        let admission = turn.then(|| Admission::new(publication));
        let mut binding = bindings
            .entry(session.to_owned())
            .or_insert_with(|| Binding::new(adapter, &driver));
        if binding.closing || matches!(binding.owner, Owner::Cleanup(_)) {
            return Err("Agent session is still releasing its driver".into());
        }
        if binding.adapter != adapter {
            return Err("Original Agent driver still holds this session".into());
        }
        if turn && binding.turn.is_some() {
            return Err("Session already has Turn in progress".into());
        }
        if let Owner::Retired(owner) = &binding.owner {
            let admission = admission
                .as_ref()
                .ok_or("Original Agent driver is retired")?;
            if binding.uses != 0 {
                return Err("Original Agent driver is in use".into());
            }
            let Some((id, cwd)) = identity else {
                return Err("Retired Agent session requires explicit resume".into());
            };
            if !binding
                .identity
                .as_ref()
                .is_some_and(|(native, path)| native == id && path == cwd)
            {
                return Err("Original Agent session identity or workspace changed".into());
            }
            self.owners.admit_driver(session, Some(&admission.valid))?;
            retiring = owner.clone();
            binding.closing = true;
            drop(bindings);
            let release = retiring
                .require_ready(session)
                .and_then(|()| retiring.release_for_handoff(session))
                .and_then(|()| {
                    if retiring.owns(session)? {
                        return Err("Original Agent driver still owns the session".into());
                    }
                    Ok(())
                });
            bindings = self
                .bindings
                .lock()
                .map_err(|_| "Agent binding lock poisoned")?;
            binding = bindings
                .get_mut(session)
                .ok_or("Agent handoff claim disappeared")?;
            if !binding.closing
                || !matches!(&binding.owner, Owner::Retired(old) if Arc::ptr_eq(old, &retiring))
            {
                return Err("Agent handoff owner changed".into());
            }
            if let Err(error) = release {
                binding.owner = Owner::Cleanup(retiring.clone());
                binding.closing = false;
                return Err(error);
            }
            // Admission was registered before waiting so even a transient
            // exit fence or a replacement publication cancels this attempt.
            if let Err(error) = admission.check() {
                bindings.remove(session);
                return Err(error);
            }
            *binding = Binding::new(adapter, &driver);
        } else {
            let bound = binding
                .owner
                .upgrade()
                .ok_or("Original Agent driver disappeared before release")?;
            if !Arc::ptr_eq(&bound, &driver) {
                return Err("Original Agent driver still holds this session".into());
            }
            if let Err(error) = self
                .owners
                .admit_driver(session, admission.as_ref().map(|a| &a.valid))
            {
                if binding.uses == 0 && matches!(driver.owns(session), Ok(false)) {
                    bindings.remove(session);
                }
                return Err(error);
            }
        }
        // A cold history read can establish the first live connection. The
        // controller already verified this identity against the stored Session.
        // Preserve it even for mode-only reads and SDK resumes that skip open.
        if let Some((native, cwd)) = identity {
            binding
                .identity
                .get_or_insert_with(|| (native.to_owned(), cwd.to_owned()));
        }
        binding.uses += 1;
        if turn {
            binding.turn = admission.clone();
        }
        drop(bindings);
        let acquired = Acquisition {
            supervisor: self,
            session,
            driver,
            admission,
            opened: None,
        };
        acquired.driver.require_ready(session)?;
        Ok(acquired)
    }

    pub(super) fn forget_idle_binding(
        &self,
        session: &str,
        owner: Driver,
    ) -> Result<(), ErrorInput> {
        let mut bindings = self
            .bindings
            .lock()
            .map_err(|_| "Agent binding lock poisoned")?;
        if let Some(binding) = bindings.get(session)
            && binding
                .owner
                .upgrade()
                .is_some_and(|bound| Arc::ptr_eq(&bound, &owner))
            && !binding.closing
            && binding.uses == 0
            && !owner.owns(session)?
        {
            bindings.remove(session);
        }
        Ok(())
    }

    pub(in crate::agent_runtime) fn retire_driver(&self, adapter: &str) -> Result<(), ErrorInput> {
        self.retire_and_publish(adapter, None, |_| Ok(()))
    }

    pub(in crate::agent_runtime) fn replace_prepared_driver<T: SessionDriver + 'static>(
        &self,
        adapter: &str,
        previous: &Arc<T>,
        replacement: Option<&Arc<T>>,
    ) -> Result<(), ErrorInput> {
        let expected: Driver = previous.clone();
        self.retire_and_publish(adapter, Some(&expected), |registry| {
            if let Some(next) = replacement {
                registry.publish(adapter.to_owned(), next.clone())?;
            }
            Ok(())
        })
    }

    fn retire_and_publish(
        &self,
        adapter: &str,
        expected: Option<&Driver>,
        publish: impl FnOnce(&mut registry::Registry) -> Result<(), ErrorInput>,
    ) -> Result<(), ErrorInput> {
        // Use the same lock order as acquisition and keep a retired driver
        // reachable only through its original sessions, never by adapter.
        let mut bindings = self
            .bindings
            .lock()
            .map_err(|_| "Agent binding lock poisoned")?;
        let mut registry = self
            .drivers
            .lock()
            .map_err(|_| "Agent driver registry poisoned")?;
        if let Some(expected) = expected
            && !registry
                .driver(adapter)
                .is_some_and(|current| Arc::ptr_eq(&current, expected))
        {
            return Err(stale_preparation());
        }
        let retired = registry.retire(adapter);
        if let Some(driver) = &retired {
            let owner = Arc::downgrade(driver);
            for binding in bindings.values_mut() {
                if matches!(&binding.owner, Owner::Published(current) if current.ptr_eq(&owner)) {
                    binding.owner = Owner::Retired(driver.clone());
                }
            }
        }
        let result = publish(&mut registry);
        drop(registry);
        drop(bindings);
        drop(retired);
        result
    }

    pub(super) fn release_driver(
        &self,
        session: &str,
        closed: bool,
    ) -> Result<Release, ErrorInput> {
        let driver = {
            let mut bindings = self
                .bindings
                .lock()
                .map_err(|_| "Agent binding lock poisoned")?;
            if let Some(binding) = bindings.get_mut(session) {
                if binding.uses > 0 || binding.closing {
                    return Err("Agent session is in use or already closing".into());
                }
                let Some(owner) = binding.owner.upgrade() else {
                    bindings.remove(session);
                    return Ok(Release::Absent);
                };
                binding.closing = true;
                owner
            } else {
                let hosts = self
                    .drivers
                    .lock()
                    .map_err(|_| "Agent driver registry poisoned")?
                    .drivers();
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
                    return Ok(Release::Absent);
                };
                let mut binding = Binding::new(&adapter, &owner);
                binding.closing = true;
                bindings.insert(session.to_owned(), binding);
                owner
            }
        };
        let result = driver.owns(session).and_then(|owns| {
            if !owns {
                return Ok(Release::Absent);
            }
            driver.release(session, closed).map(|_| Release::Released)
        });
        let mut bindings = self
            .bindings
            .lock()
            .map_err(|_| "Agent binding lock poisoned")?;
        if result.is_ok() {
            bindings.remove(session);
        } else if let Some(binding) = bindings.get_mut(session) {
            binding.closing = false;
            binding.owner = Owner::Cleanup(driver);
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
        let acquired =
            self.acquire_for(adapter, session_id, false, Some((&request.session_id, cwd)))?;
        acquired.driver.read(
            session_id,
            cwd,
            model,
            permission_mode,
            History::Page(request),
        )
    }
    #[cfg(test)]
    pub(in crate::agent_runtime) fn history_read_mode(
        &self,
        adapter: &str,
        session_id: &str,
        model: &str,
        permission_mode: agents::AgentPermissionMode,
    ) -> Result<AgentHistoryReadMode, ErrorInput> {
        self.history_read_mode_bound(adapter, session_id, model, permission_mode, None)
    }
    pub(in crate::agent_runtime) fn history_read_mode_bound(
        &self,
        adapter: &str,
        session_id: &str,
        model: &str,
        permission_mode: agents::AgentPermissionMode,
        identity: Option<(&str, &Path)>,
    ) -> Result<AgentHistoryReadMode, ErrorInput> {
        let acquired = self.acquire_for(adapter, session_id, false, identity)?;
        acquired
            .driver
            .history_mode(session_id, model, permission_mode)
    }
    #[cfg(test)]
    pub(in crate::agent_runtime) fn read_full_history(
        &self,
        adapter: &str,
        session_id: &str,
        provider_session_id: &str,
        cwd: &Path,
        model: &str,
        permission_mode: agents::AgentPermissionMode,
    ) -> Result<AgentHistoryReadResult, ErrorInput> {
        self.read_full_history_with_roots(
            adapter,
            session_id,
            provider_session_id,
            cwd,
            model,
            permission_mode,
            None,
        )
    }

    pub(in crate::agent_runtime) fn read_full_history_with_roots(
        &self,
        adapter: &str,
        session_id: &str,
        provider_session_id: &str,
        cwd: &Path,
        model: &str,
        permission_mode: agents::AgentPermissionMode,
        roots: Option<&[PathBuf]>,
    ) -> Result<AgentHistoryReadResult, ErrorInput> {
        let acquired =
            self.acquire_for(adapter, session_id, false, Some((provider_session_id, cwd)))?;
        acquired.driver.read(
            session_id,
            cwd,
            model,
            permission_mode,
            History::Full(provider_session_id, roots),
        )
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

        let resume = request.provider_session_id.map(|id| (id, request.cwd));
        let mut acquired = self.acquire_for(adapter, session_id, true, resume)?;
        let admission = acquired.admission.as_ref().expect("Turn acquisition");
        admission.check()?;
        let prompt = admission::BoundPrompt {
            prompt: &request.prompt,
            admission,
        };
        let mut opened = None;
        let result = acquired.driver.run(Turn {
            session: session_id,
            adapter,
            request: AgentTurnRequest {
                prompt: &prompt,
                cwd: request.cwd,
                provider_title: request.provider_title,
                provider_session_id: request.provider_session_id,
                fork_before_turn_id: request.fork_before_turn_id,
                permission_mode: request.permission_mode,
                permission_handler: request.permission_handler,
                elicitation_handler: request.elicitation_handler,
                writable_roots: request.writable_roots,
                model: request.model,
                reasoning_effort: request.reasoning_effort,
                service_tier: request.service_tier,
                images: request.images,
                image_offsets: request.image_offsets,
                cancel: request.cancel,
                dynamic_tools: request.dynamic_tools,
            },
            rework,
            opened: &mut |id, cwd| {
                admission.check()?;
                on_opened(id, cwd)?;
                opened = Some((id.to_owned(), cwd.to_path_buf()));
                admission.check()
            },
            dispatched: &mut || {
                admission.dispatched.store(true, Ordering::Release);
                on_dispatched()
            },
            delta: &mut on_delta,
        });
        acquired.opened = opened;
        result
    }
}

#[cfg(test)]
mod independent_driver;
