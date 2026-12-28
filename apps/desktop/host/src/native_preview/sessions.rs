use super::channel::NativeChannel;
use super::indicator::{NativeIndicator, observed_target};
use super::runtime::Runtime;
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

#[derive(Clone, Default)]
pub(crate) struct NativeSessions(
    Arc<Mutex<BTreeMap<String, Arc<Mutex<Option<Session>>>>>>,
    Arc<AtomicBool>,
);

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
            map.clear();
        }
    }

    pub(crate) fn begin_exit(&self) {
        self.1.store(true, Ordering::Release);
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

    pub(crate) fn authorize(
        &self,
        driver: crate::base_component::cua::Driver,
        bundle: &Path,
        node: &Path,
        binding: &AttemptServiceBinding,
        resource_scope: &ResourceScope,
        lease: &str,
        scope: &Value,
        manifest: &Value,
        bundle_guard: ServiceUseGuard,
        change_name: &str,
    ) -> Result<(), ErrorInput> {
        if self.1.load(Ordering::Acquire) {
            return Err("Native Preview is closing for app exit".into());
        }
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
        let mut slot = slot.try_lock().map_err(|_| "Native Preview is busy")?;
        slot.take();
        *slot = Some(Session::start(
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
        )?);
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
            .ok_or("Native control requires a Preview lease")?;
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
        let mut slot = slot.try_lock().map_err(|_| "Native Preview is busy")?;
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
            self.runtime.begin_close()?;
        }
        if let Some(indicator) = &mut self.indicator {
            indicator.notify_close();
        }
        self.channel.notify_close();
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
        let result = if force {
            self.runtime.force_for_exit(remaining())
        } else {
            self.runtime.wait_for_exit(remaining())
        };
        match result {
            Ok(done) => pending |= !done,
            Err(error) => failures.push(error),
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

    fn call(&mut self, bundle: &Path, instance: &str, request: Value) -> Result<Value, ErrorInput> {
        if let Some(indicator) = &mut self.indicator {
            indicator.ensure_alive()?;
        }
        #[cfg(windows)]
        let check =
            |target: super::indicator::WindowTarget, input: bool| -> Result<(), ErrorInput> {
                let started = self.scope["startedAt"]
                    .as_str()
                    .and_then(|s| s.parse::<u64>().ok())
                    .ok_or("Missing native process creation time")?;
                let job = crate::resource_owner::active_job(&self.resource_scope.ticket())?;
                if input {
                    job.verify_input_window(target.pid, started, target.window_id)?;
                } else {
                    job.verify_visible_window(target.pid, started, target.window_id)?;
                }
                Ok(())
            };
        #[cfg(windows)]
        let requested = super::windows_contract::requested_window(
            &request,
            &self.scope,
            self.indicator.as_ref().map(NativeIndicator::target),
        )?;
        #[cfg(windows)]
        if let Some(target) = requested {
            check(target, !super::windows_contract::observes_window(&request))?;
        }
        let value = self.channel.call(request.clone())?;
        #[cfg(windows)]
        if let Some(target) = requested {
            check(target, false)?;
        }
        if let Some(target) = observed_target(&request, &value, &self.scope, instance)? {
            #[cfg(windows)]
            check(target, false)?;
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
        let runtime = Runtime::start_bounded(&driver.path, manifest, Some(resource_scope))?;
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
