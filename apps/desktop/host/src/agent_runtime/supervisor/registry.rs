use super::driver::{Driver, SessionDriver};
use super::*;
use std::{any::Any, marker::PhantomData, sync::MutexGuard};

// Keep a single owning reference. Connector maintenance relies on the Arc
// count to distinguish an idle publication from an outstanding borrow.
trait Published: Any + Send + Sync {
    fn driver(&self) -> Driver;
}

impl<T: SessionDriver + 'static> Published for Arc<T> {
    fn driver(&self) -> Driver {
        self.clone()
    }
}

#[derive(Default)]
pub(super) struct Registry {
    entries: BTreeMap<String, Arc<dyn Published>>,
}

#[derive(Clone)]
pub(super) struct Publication(std::sync::Weak<dyn Published>);
impl Publication {
    pub(super) fn is_current(&self) -> bool {
        self.0.strong_count() != 0
    }
}

impl Registry {
    pub(super) fn retire(&mut self, adapter: &str) -> Option<Driver> {
        self.entries.remove(adapter).map(|entry| entry.driver())
    }

    pub(super) fn select(&self, adapter: &str) -> Option<(Driver, Publication)> {
        self.entries
            .get(adapter)
            .map(|entry| (entry.driver(), Publication(Arc::downgrade(entry))))
    }

    pub(super) fn driver(&self, adapter: &str) -> Option<Driver> {
        self.entries.get(adapter).map(|entry| entry.driver())
    }

    pub(super) fn drivers(&self) -> Vec<(String, Driver)> {
        self.entries
            .iter()
            .map(|(key, entry)| (key.clone(), entry.driver()))
            .collect()
    }

    pub(super) fn publish<T: SessionDriver + 'static>(
        &mut self,
        adapter: String,
        host: Arc<T>,
    ) -> Result<(), ErrorInput> {
        if adapter.trim().is_empty() {
            return Err("Agent driver registration requires an adapter".into());
        }
        if let Some(entry) = self.entries.get(&adapter) {
            if (entry.as_ref() as &dyn Any)
                .downcast_ref::<Arc<T>>()
                .is_some_and(|current| Arc::ptr_eq(current, &host))
            {
                return Ok(());
            }
            return Err("Agent driver already registered for this adapter".into());
        }
        self.entries.insert(adapter, Arc::new(host));
        Ok(())
    }
}

// Typed views are for provider-specific preparation and process management.
// Routing always uses the same registry, including for non-ACP/SDK drivers.
pub(in crate::agent_runtime) struct Hosts<T> {
    registry: Arc<Mutex<Registry>>,
    kind: PhantomData<T>,
}

pub(in crate::agent_runtime) struct HostsGuard<'a, T> {
    registry: MutexGuard<'a, Registry>,
    kind: PhantomData<T>,
}

impl<T> Hosts<T> {
    pub(super) fn new(registry: &Arc<Mutex<Registry>>) -> Self {
        Self {
            registry: Arc::clone(registry),
            kind: PhantomData,
        }
    }
    pub(in crate::agent_runtime) fn lock(&self) -> Result<HostsGuard<'_, T>, ErrorInput> {
        Ok(HostsGuard {
            registry: self
                .registry
                .lock()
                .map_err(|_| "Agent driver registry poisoned")?,
            kind: PhantomData,
        })
    }
}

impl<T: SessionDriver + 'static> HostsGuard<'_, T> {
    pub(in crate::agent_runtime) fn get(&self, adapter: &str) -> Option<&Arc<T>> {
        (self.registry.entries.get(adapter)?.as_ref() as &dyn Any).downcast_ref()
    }
    pub(in crate::agent_runtime) fn values(&self) -> impl Iterator<Item = &Arc<T>> {
        self.registry
            .entries
            .values()
            .filter_map(|entry| (entry.as_ref() as &dyn Any).downcast_ref())
    }
    pub(in crate::agent_runtime) fn remove(&mut self, adapter: &str) -> Option<Arc<T>> {
        let host = self.get(adapter)?.clone();
        self.registry.entries.remove(adapter);
        Some(host)
    }
    pub(in crate::agent_runtime) fn check(&self, adapter: &str) -> Result<(), ErrorInput> {
        if adapter.trim().is_empty()
            || (self.registry.entries.contains_key(adapter) && self.get(adapter).is_none())
        {
            return Err("Invalid or conflicting Agent driver registration".into());
        }
        Ok(())
    }
    pub(in crate::agent_runtime) fn publish(
        &mut self,
        adapter: String,
        host: Arc<T>,
    ) -> Result<(), ErrorInput> {
        self.registry.publish(adapter, host)
    }

    #[cfg(test)]
    pub(in crate::agent_runtime) fn insert(&mut self, adapter: String, host: Arc<T>) {
        self.remove(&adapter);
        self.publish(adapter, host).unwrap();
    }
    #[cfg(test)]
    pub(in crate::agent_runtime) fn contains_key(&self, adapter: &str) -> bool {
        self.get(adapter).is_some()
    }
    #[cfg(test)]
    pub(in crate::agent_runtime) fn is_empty(&self) -> bool {
        self.values().next().is_none()
    }
}

#[cfg(test)]
impl<T: SessionDriver + 'static> std::ops::Index<&str> for HostsGuard<'_, T> {
    type Output = Arc<T>;
    fn index(&self, adapter: &str) -> &Self::Output {
        self.get(adapter).unwrap()
    }
}
