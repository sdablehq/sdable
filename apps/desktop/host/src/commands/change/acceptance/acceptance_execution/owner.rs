use super::{AcceptExecution, AcceptStep, Arc, BTreeMap, ErrorInput, Mutex};
use sdable_core::ProjectId;
use std::sync::MutexGuard;

pub(crate) type ExecutionKey = (String, String);

pub(crate) enum AcceptExecutionUpdate {
    Step(Option<AcceptStep>),
    Stopping,
    StopFailure(Option<serde_json::Value>),
}

struct Entry<E> {
    execution: Arc<E>,
    state: AcceptExecution,
}

pub(crate) struct AcceptanceExecutionOwner<E> {
    inner: Mutex<BTreeMap<ExecutionKey, Entry<E>>>,
}

impl<E> Default for AcceptanceExecutionOwner<E> {
    fn default() -> Self {
        Self {
            inner: Mutex::new(BTreeMap::new()),
        }
    }
}

impl<E> AcceptanceExecutionOwner<E> {
    fn entries(&self) -> Result<MutexGuard<'_, BTreeMap<ExecutionKey, Entry<E>>>, ErrorInput> {
        self.inner
            .lock()
            .map_err(|_| "acceptance execution owner lock poisoned".into())
    }

    pub(super) fn register(
        &self,
        key: ExecutionKey,
        execution: Arc<E>,
        state: AcceptExecution,
    ) -> Result<(), ErrorInput> {
        let mut entries = self.entries()?;
        if entries.contains_key(&key) {
            return Err("This acceptance command is already executing".into());
        }
        entries.insert(key, Entry { execution, state });
        Ok(())
    }

    pub(super) fn get(&self, key: &ExecutionKey) -> Result<Option<AcceptExecution>, ErrorInput> {
        Ok(self.entries()?.get(key).map(|entry| entry.state.clone()))
    }

    pub(super) fn snapshot(&self, project: &ProjectId) -> Result<Vec<AcceptExecution>, ErrorInput> {
        Ok(self
            .entries()?
            .iter()
            .filter(|(key, _)| key.0 == project.as_str())
            .map(|(_, entry)| entry.state.clone())
            .collect())
    }

    pub(super) fn update(
        &self,
        key: &ExecutionKey,
        update: AcceptExecutionUpdate,
    ) -> Result<Option<AcceptExecution>, ErrorInput> {
        let mut entries = self.entries()?;
        let Some(entry) = entries.get_mut(key) else {
            return Ok(None);
        };
        match update {
            AcceptExecutionUpdate::Step(step) => entry.state.step = step,
            AcceptExecutionUpdate::Stopping => entry.state.stopping = true,
            AcceptExecutionUpdate::StopFailure(failure) => entry.state.stop_failure = failure,
        }
        Ok(Some(entry.state.clone()))
    }

    pub(super) fn find(&self, key: &ExecutionKey) -> Result<Option<Arc<E>>, ErrorInput> {
        Ok(self
            .entries()?
            .get(key)
            .map(|entry| Arc::clone(&entry.execution)))
    }

    pub(super) fn executions_for_project(
        &self,
        project: &ProjectId,
    ) -> Result<Vec<Arc<E>>, ErrorInput> {
        Ok(self
            .entries()?
            .iter()
            .filter(|(key, _)| key.0 == project.as_str())
            .map(|(_, entry)| Arc::clone(&entry.execution))
            .collect())
    }

    pub(super) fn remove_if(
        &self,
        key: &ExecutionKey,
        expected: &Arc<E>,
    ) -> Result<Option<AcceptExecution>, ErrorInput> {
        let mut entries = self.entries()?;
        let matches = entries
            .get(key)
            .is_some_and(|entry| Arc::ptr_eq(&entry.execution, expected));
        if !matches {
            return Ok(None);
        }
        Ok(entries.remove(key).map(|entry| entry.state))
    }
}

#[cfg(test)]
#[path = "owner_tests.rs"]
mod tests;
