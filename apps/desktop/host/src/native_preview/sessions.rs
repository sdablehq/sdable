use super::channel::NativeChannel;
use super::indicator::NativeIndicator;
#[cfg(not(windows))]
use super::indicator::observed_target;
#[cfg(not(windows))]
use super::runtime::Runtime;
#[cfg(windows)]
use super::windows_runtime::{Revoke, Runtime};
use crate::preview_bundle::ServiceUseGuard;
use crate::resource_owner::ResourceScope;
use sdable_core::error::ErrorInput;
use sdable_core::runtime::AttemptServiceBinding;
use serde_json::Value;
use std::{
    collections::BTreeMap,
    path::Path,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

#[cfg(not(windows))]
type Slot = Mutex<Option<Session>>;

#[cfg(windows)]
#[derive(Default)]
struct Slot {
    session: Mutex<Option<Session>>,
    current: Mutex<Option<(String, Revoke)>>,
}
#[cfg(windows)]
impl std::ops::Deref for Slot {
    type Target = Mutex<Option<Session>>;
    fn deref(&self) -> &Self::Target {
        &self.session
    }
}
#[cfg(windows)]
impl Slot {
    fn cancel(&self, lease: Option<&str>) {
        if let Some((owner, handle)) = self
            .current
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
        {
            if lease.is_none_or(|value| value == owner) {
                handle.cancel();
            }
        }
    }
}
#[derive(Clone, Default)]
pub(crate) struct NativeSessions(Arc<Mutex<BTreeMap<String, Arc<Slot>>>>, Arc<AtomicBool>);

struct Session {
    indicator: Option<NativeIndicator>,
    change_name: String,
    lease: String,
    channel: NativeChannel,
    basis: String,
    scope: Value,
    resource_scope: ResourceScope,
    runtime: Runtime,
    _driver: crate::base_component::cua::Driver,
    _bundle_guard: ServiceUseGuard,
}

impl NativeSessions {
    pub(crate) fn clear(&self) {
        if self.1.load(Ordering::Acquire) {
            return;
        }
        if let Ok(mut map) = self.0.lock() {
            #[cfg(windows)]
            for slot in map.values() {
                slot.cancel(None);
            }
            map.clear();
        }
    }

    pub(crate) fn begin_exit(&self) {
        self.1.store(true, Ordering::Release);
        #[cfg(windows)]
        if let Ok(map) = self.0.lock() {
            for slot in map.values() {
                slot.cancel(None);
            }
        }
    }

    pub(crate) fn resume_after_exit(&self) {
        self.1.store(false, Ordering::Release);
    }

    pub(crate) fn stop(&self, key: &str) {
        if self.1.load(Ordering::Acquire) {
            return;
        }
        let slot = self.0.lock().ok().and_then(|mut map| map.remove(key));
        if let Some(slot) = slot {
            #[cfg(windows)]
            slot.cancel(None);
            if let Ok(mut session) = slot.lock() {
                session.take();
            }
        }
    }

    pub(crate) fn close_instance(
        &self,
        instance: &sdable_core::runtime::ServiceRuntimeRef,
        force: bool,
    ) -> Result<bool, ErrorInput> {
        let key = format!("{}::{}", instance.attempt_id.as_str(), instance.service_id);
        let slot = self
            .0
            .lock()
            .map_err(|_| "Native Preview map poisoned")?
            .get(&key)
            .cloned();
        let Some(slot) = slot else { return Ok(true) };
        #[cfg(windows)]
        slot.cancel(None);
        let mut held = match slot.try_lock() {
            Ok(held) => held,
            Err(std::sync::TryLockError::WouldBlock) => return Ok(false),
            Err(std::sync::TryLockError::Poisoned(_)) => {
                return Err("Native Preview session lock poisoned".into());
            }
        };
        let Some(session) = held.as_mut() else {
            return Ok(true);
        };
        if !session.close_for_exit(force)? {
            return Ok(false);
        }
        held.take();
        drop(held);
        let mut map = self.0.lock().map_err(|_| "Native Preview map poisoned")?;
        if map
            .get(&key)
            .is_some_and(|current| Arc::ptr_eq(current, &slot))
        {
            map.remove(&key);
        }
        Ok(true)
    }

    #[cfg(windows)]
    pub(crate) fn interrupt(&self, key: &str, lease: &str) {
        let slot = self
            .0
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(key)
            .cloned();
        if let Some(slot) = slot {
            slot.cancel(Some(lease));
        }
    }

    #[cfg(windows)]
    pub(crate) fn stop_owned(&self, key: &str, lease: &str) -> Result<(), ErrorInput> {
        let slot = self
            .0
            .lock()
            .map_err(|_| "Native Preview map poisoned")?
            .get(key)
            .cloned();
        let Some(slot) = slot else { return Ok(()) };
        slot.cancel(Some(lease));
        let mut held = slot
            .lock()
            .map_err(|_| "Native Preview session lock poisoned")?;
        if let Some(session) = held.as_mut().filter(|s| s.lease == lease) {
            if !session.close_for_exit(true)? {
                return Err("Private Preview processes have not exited".into());
            }
            held.take();
        }
        let mut current = slot
            .current
            .lock()
            .map_err(|_| "Native cancellation lock poisoned")?;
        if current.as_ref().is_some_and(|(id, _)| id == lease) {
            current.take();
        }
        Ok(())
    }

    #[cfg(not(windows))]
    pub(crate) fn stop_owned(&self, key: &str, lease: &str) {
        if self.1.load(Ordering::Acquire) {
            return;
        }
        let slot = self.0.lock().ok().and_then(|map| map.get(key).cloned());
        if let Some(slot) = slot {
            if let Ok(mut session) = slot.lock() {
                if session
                    .as_ref()
                    .is_some_and(|session| session.lease == lease)
                {
                    session.take();
                }
            }
        }
    }

    /// A user capture owns the slot for exactly one read. It cannot replace
    /// an agent session, publish a control lease or leave an input grant.
    #[cfg(windows)]
    pub(crate) fn capture_once(
        &self,
        driver: crate::base_component::cua::Driver,
        bundle: &Path,
        node: &Path,
        binding: &AttemptServiceBinding,
        owner: &ResourceScope,
        scope: &Value,
        bundle_guard: ServiceUseGuard,
        destination: &Path,
        write_pending: impl FnOnce(&[u8]) -> Result<(), ErrorInput>,
    ) -> Result<crate::preview_provider::PreviewComputerObservation, ErrorInput> {
        use super::capabilities;
        use serde_json::json;
        let key = format!("{}::{}", binding.attempt_id.as_str(), binding.service_id);
        let slot = self
            .0
            .lock()
            .map_err(|_| "Native Preview map poisoned")?
            .entry(key.clone())
            .or_default()
            .clone();
        let held = slot.try_lock().map_err(|_| "Native Preview is busy")?;
        if held.is_some() {
            return Err("Native capture requires a free session and a new destination".into());
        }
        let temp = tempfile::tempdir()?;
        let path = temp.path().join("observation-1.png");
        let manifest = capabilities::capture_manifest(scope, temp.path())?;
        let lease = uuid::Uuid::new_v4().to_string();
        let revoke = Revoke::default();
        {
            let map = self.0.lock().map_err(|_| "Native Preview map poisoned")?;
            if self.1.load(Ordering::Acquire)
                || !map.get(&key).is_some_and(|s| Arc::ptr_eq(s, &slot))
            {
                return Err("Native Preview closed before capture".into());
            }
            *slot
                .current
                .lock()
                .map_err(|_| "Native cancellation lock poisoned")? =
                Some((lease.clone(), revoke.clone()));
        }
        let result = (|| {
            let mut session = Session::start(
                revoke.clone(),
                driver,
                bundle,
                node,
                lease.clone(),
                owner,
                scope,
                &manifest,
                bundle_guard,
                "Preview capture",
                &lease,
            )?;
            let raw = session.call(
                bundle,
                &key,
                json!({"action":"computer","arguments":{
                    "controlLease":lease,"action":"capture","inputMode":"background",
                    "nativeScope":scope,"outputPath":path
                }}),
            )?;
            let mut observed: crate::preview_provider::PreviewComputerObservation =
                serde_json::from_value(raw)?;
            observed.require_target(&key)?;
            if observed.output_path != path
                || capabilities::bind_active_window(scope.clone(), owner)? != *scope
            {
                return Err("Native target changed during capture".into());
            }
            let bytes = std::fs::read(&path)?;
            revoke.check()?;
            write_pending(&bytes)?;
            observed.output_path = destination.to_owned();
            observed.native_state = None;
            Ok(observed)
        })();
        slot.cancel(Some(&lease));
        slot.current
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take();
        result
    }

    pub(crate) fn authorize(
        &self,
        driver: crate::base_component::cua::Driver,
        bundle: &Path,
        node: &Path,
        binding: &AttemptServiceBinding,
        resource_scope: &ResourceScope,
        approval: super::approval::VerifiedApproval<'_>,
        bundle_guard: ServiceUseGuard,
        #[cfg(windows)] on_loss: Box<dyn FnOnce() + Send>,
    ) -> Result<(), ErrorInput> {
        if self.1.load(Ordering::Acquire) {
            return Err("Native Preview is closing for app exit".into());
        }
        let key = format!("{}::{}", binding.attempt_id.as_str(), binding.service_id);
        let slot = self
            .0
            .lock()
            .map_err(|_| "Native Preview map poisoned")?
            .entry(key.clone())
            .or_default()
            .clone();
        let mut held = slot.try_lock().map_err(|_| "Native Preview is busy")?;
        #[cfg(windows)]
        let revoke = {
            let map = self.0.lock().map_err(|_| "Native Preview map poisoned")?;
            if self.1.load(Ordering::Acquire)
                || !map
                    .get(&key)
                    .is_some_and(|current| Arc::ptr_eq(current, &slot))
            {
                return Err("Native Preview closed during authorization".into());
            }
            slot.cancel(None);
            let revoke = Revoke::default();
            revoke.on_loss(on_loss);
            *slot
                .current
                .lock()
                .map_err(|_| "Native cancellation lock poisoned")? =
                Some((approval.lease().into(), revoke.clone()));
            revoke
        };
        // Register interruption before the last live lease check. A takeover
        // during the policy read may have found no worker to interrupt.
        held.take();
        let result = (|| {
            let (lease, scope, manifest, change_name) = approval.consume()?;
            let basis = format!(
                "{}:{}:{:?}:{}:{}",
                binding.runtime_revision,
                binding.runtime_basis_digest,
                binding.endpoint,
                lease,
                bundle.display()
            );
            #[cfg(windows)]
            revoke.check()?;
            Session::start(
                #[cfg(windows)]
                revoke,
                driver,
                bundle,
                node,
                basis,
                resource_scope,
                scope,
                manifest,
                bundle_guard,
                change_name,
                lease,
            )
        })();
        #[cfg(windows)]
        if result.is_err() {
            // This slot is still exclusively held. No successor can be registered.
            slot.current
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .take();
        }
        *held = Some(result?);
        Ok(())
    }

    pub(crate) fn call(
        &self,
        bundle: &Path,
        _node: &Path,
        binding: &AttemptServiceBinding,
        resource_scope: &ResourceScope,
        mut request: Value,
        _bundle_guard: ServiceUseGuard,
    ) -> Result<Value, ErrorInput> {
        if self.1.load(Ordering::Acquire) {
            return Err("Native Preview is closing for app exit".into());
        }
        let lease = request["arguments"]["controlLease"]
            .as_str()
            .filter(|lease| !lease.is_empty())
            .ok_or("Native control requires a Preview lease")?
            .to_owned();
        let key = format!("{}::{}", binding.attempt_id.as_str(), binding.service_id);
        let basis = format!(
            "{}:{}:{:?}:{}:{}",
            binding.runtime_revision,
            binding.runtime_basis_digest,
            binding.endpoint,
            lease,
            bundle.display()
        );
        let slot = self
            .0
            .lock()
            .map_err(|_| "Native Preview map poisoned")?
            .entry(key.clone())
            .or_default()
            .clone();
        let owner_slot = slot;
        let mut slot = owner_slot
            .try_lock()
            .map_err(|_| "Native Preview is busy")?;
        if slot.as_ref().is_none_or(|session| {
            session.basis != basis || session.resource_scope != *resource_scope
        }) {
            return Err("Native Preview has no approved live session; reconnect to regenerate its capability manifest".into());
        }
        request["arguments"]["nativeScope"] = slot.as_ref().expect("started").scope.clone();
        match slot.as_mut().expect("started").call(bundle, &key, request) {
            Ok(value) => Ok(value),
            Err(error) => {
                if !error.is_rejection() && !self.1.load(Ordering::Acquire) {
                    #[cfg(windows)]
                    owner_slot.cancel(Some(&lease));
                    #[cfg(not(windows))]
                    slot.take();
                }
                Err(error)
            }
        }
    }
}

impl Session {
    fn close_for_exit(&mut self, force: bool) -> Result<bool, ErrorInput> {
        if !force {
            if let Some(indicator) = &self.indicator {
                indicator.begin_close()?;
            }
            self.channel.begin_close()?;
            #[cfg(not(windows))]
            self.runtime.begin_close()?;
        }
        if let Some(indicator) = &mut self.indicator {
            indicator.notify_close();
        }
        self.channel.notify_close();
        #[cfg(not(windows))]
        self.runtime.notify_close();
        let deadline = Instant::now() + Duration::from_secs(2);
        let remaining = || deadline.saturating_duration_since(Instant::now());
        let mut pending = false;
        let mut failures = Vec::new();
        if let Some(indicator) = &mut self.indicator {
            let result = if force {
                indicator.force_for_exit(remaining())
            } else {
                indicator.wait_for_exit(remaining())
            };
            match result {
                Ok(done) => pending |= !done,
                Err(error) => failures.push(error),
            }
        }
        let result = if force {
            self.channel.force_for_exit(remaining())
        } else {
            self.channel.wait_for_exit(remaining())
        };
        match result {
            Ok(done) => pending |= !done,
            Err(error) => failures.push(error),
        }
        #[cfg(not(windows))]
        {
            let result = if force {
                self.runtime.force_for_exit(remaining())
            } else {
                self.runtime.wait_for_exit(remaining())
            };
            match result {
                Ok(done) => pending |= !done,
                Err(error) => failures.push(error),
            }
        }
        if failures.is_empty() {
            Ok(!pending)
        } else {
            Err(ErrorInput::combined(
                "Native Preview close failed",
                failures,
            ))
        }
    }

    #[cfg(windows)]
    fn call(&mut self, bundle: &Path, instance: &str, request: Value) -> Result<Value, ErrorInput> {
        let ticket = self.resource_scope.ticket();
        let job = crate::resource_owner::active_job(&ticket)?;
        let identity = crate::resource_owner::observe(&ticket)?
            .process
            .ok_or("Missing Windows supervisor")?;
        if self.scope["supervisorStartedAt"] != identity.supervisor_started_at
            || self.scope["supervisorPid"] != identity.supervisor_pid
        {
            return Err("Windows Preview supervisor generation changed".into());
        }
        self.runtime.call(
            &mut self.channel,
            &mut self.indicator,
            bundle,
            &self.change_name,
            &job,
            instance,
            request,
        )
    }
    #[cfg(not(windows))]
    fn call(&mut self, bundle: &Path, instance: &str, request: Value) -> Result<Value, ErrorInput> {
        if let Some(indicator) = &mut self.indicator {
            indicator.ensure_alive()?;
        }
        let value = self.channel.call(request.clone())?;
        if let Some(target) = observed_target(&request, &value, &self.scope, instance)? {
            match &mut self.indicator {
                Some(indicator) => indicator.observe(target)?,
                None => {
                    self.indicator = Some(NativeIndicator::start(
                        &bundle.join("preview-tauri/preview-agent-indicator"),
                        target,
                        &self.change_name,
                        [self.runtime.pid(), self.channel.pid()],
                        Some(&self.resource_scope),
                    )?)
                }
            }
        }
        if let Some(indicator) = &mut self.indicator {
            indicator.ensure_alive()?;
        }
        Ok(value)
    }

    fn start(
        #[cfg(windows)] revoke: Revoke,
        driver: crate::base_component::cua::Driver,
        bundle: &Path,
        node: &Path,
        basis: String,
        resource_scope: &ResourceScope,
        scope: &Value,
        manifest: &Value,
        bundle_guard: ServiceUseGuard,
        change_name: &str,
        lease: &str,
    ) -> Result<Self, ErrorInput> {
        #[cfg(windows)]
        let (runtime, channel) = Runtime::start(
            &driver.path,
            bundle,
            node,
            manifest,
            scope,
            resource_scope,
            revoke,
        )?;
        #[cfg(not(windows))]
        let runtime = Runtime::start_bounded(&driver.path, manifest, Some(resource_scope))?;
        #[cfg(not(windows))]
        let channel = NativeChannel::start(
            bundle,
            node,
            &runtime.socket(),
            runtime.pid(),
            Some(resource_scope),
        )?;
        Ok(Self {
            indicator: None,
            change_name: change_name.into(),
            lease: lease.into(),
            channel,
            basis,
            scope: scope.clone(),
            resource_scope: resource_scope.clone(),
            runtime,
            _driver: driver,
            _bundle_guard: bundle_guard,
        })
    }
}

#[cfg(all(test, unix))]
mod tests;

#[cfg(all(test, unix))]
mod indicator_tests;
#[cfg(all(test, windows))]
#[path = "../../../../../quality/cases/rust/desktop/windows_native_session_tests.rs"]
mod windows_tests;
