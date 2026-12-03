use super::*;
use std::{
    collections::BTreeMap,
    sync::{OnceLock, Weak},
};

type Key = (PathBuf, String, String);
fn live() -> &'static Mutex<BTreeMap<Key, Weak<Execution>>> {
    static LIVE: OnceLock<Mutex<BTreeMap<Key, Weak<Execution>>>> = OnceLock::new();
    LIVE.get_or_init(|| Mutex::new(BTreeMap::new()))
}

pub(super) struct Registration(Key);
impl Drop for Registration {
    fn drop(&mut self) {
        if let Ok(mut executions) = live().lock() {
            executions.remove(&self.0);
        }
    }
}

pub(super) fn register(
    execution: &Arc<Execution>,
    owner: &str,
    generation: &str,
) -> Result<Registration, ErrorInput> {
    let key = (
        execution.database_path.clone(),
        owner.to_owned(),
        generation.to_owned(),
    );
    live()
        .lock()
        .map_err(|_| failure("Definition execution registry is unavailable"))?
        .insert(key.clone(), Arc::downgrade(execution));
    Ok(Registration(key))
}

pub(crate) fn signal(database: &Path, owner: &str, generation: &str) -> Result<bool, ErrorInput> {
    let execution = live()
        .lock()
        .map_err(|_| failure("Definition execution registry is unavailable"))?
        .get(&(database.to_owned(), owner.to_owned(), generation.to_owned()))
        .and_then(Weak::upgrade);
    if let Some(execution) = execution {
        execution.cancelled.store(true, Ordering::SeqCst);
        return Ok(true);
    }
    Ok(false)
}
