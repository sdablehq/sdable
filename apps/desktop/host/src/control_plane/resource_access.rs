use sdable_core::error::ErrorInput;
use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
};
use tokio::sync::{OwnedRwLockReadGuard, OwnedRwLockWriteGuard, RwLock};

pub(crate) type ResourceUse = OwnedRwLockReadGuard<()>;

pub(crate) struct ResourceAccess<K> {
    scopes: Mutex<BTreeMap<K, Arc<RwLock<()>>>>,
}
impl<K> Default for ResourceAccess<K> {
    fn default() -> Self {
        Self {
            scopes: Mutex::new(BTreeMap::new()),
        }
    }
}
impl<K: Ord + Clone> ResourceAccess<K> {
    fn scope(&self, key: &K) -> Result<Arc<RwLock<()>>, ErrorInput> {
        Ok(self
            .scopes
            .lock()
            .map_err(|_| "Resource access map lock poisoned")?
            .entry(key.clone())
            .or_default()
            .clone())
    }

    pub(crate) fn try_use(&self, key: &K) -> Result<Option<ResourceUse>, ErrorInput> {
        Ok(self.scope(key)?.try_read_owned().ok())
    }

    pub(crate) fn exclusive<T>(
        &self,
        key: &K,
        retire: impl FnOnce() -> Result<T, ErrorInput>,
    ) -> Result<T, ErrorInput> {
        let scope = self.scope(key)?;
        let _exclusive = scope.blocking_write();
        retire()
    }

    pub(crate) async fn exclusive_until(
        &self,
        key: &K,
        deadline: std::time::Instant,
        check: impl Fn() -> Result<(), ErrorInput>,
    ) -> Result<OwnedRwLockWriteGuard<()>, ErrorInput> {
        let scope = self.scope(key)?;
        let writer = scope.write_owned();
        tokio::pin!(writer);
        let guard = loop {
            check()?;
            let remaining = match deadline.checked_duration_since(std::time::Instant::now()) {
                Some(remaining) => remaining,
                None => {
                    check()?;
                    return Err(ErrorInput::message("工作区清理等待使用者收束时总期限已到"));
                }
            };
            tokio::select! {
                guard = &mut writer => break guard,
                _ = tokio::time::sleep(remaining.min(std::time::Duration::from_millis(25))) => (),
            }
        };
        check()?;
        Ok(guard)
    }
}

#[cfg(test)]
mod tests;
