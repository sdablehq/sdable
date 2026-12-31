// The application lease serializes desktop hosts. This registry serializes
// connection owners inside one host, including individual shared SDK leases.
use super::{AcpProcess, ErrorInput, ProcessScope};
use crate::agent_runtime::SessionController;
use crate::process_observation::Identity;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs, io,
    path::{Path, PathBuf},
    sync::Arc,
};

pub(super) struct Registry {
    directory: PathBuf,
    active: parking_lot::Mutex<BTreeMap<PathBuf, String>>,
}

impl SessionController {
    pub(crate) fn enable_writer_recovery(&self, root: &Path) {
        self.runtime.owners.writers.get_or_init(|| {
            Arc::new(Registry {
                directory: root.join("agent-writers"),
                active: Default::default(),
            })
        });
    }
}

#[derive(Deserialize, Serialize)]
struct Writer {
    instance: String,
    pid: i32,
    seconds: i64,
    micros: i64,
}

impl Registry {
    fn path(&self, session: &str) -> PathBuf {
        self.directory
            .join(format!("{:x}.json", Sha256::digest(session.as_bytes())))
    }

    pub(super) fn reserve(&self, session: &str) -> Result<Reservation<'_>, ErrorInput> {
        let path = self.path(session);
        let active = self.active.lock();
        if active.contains_key(&path) {
            return Err("Agent session already has an unreleased writer".into());
        }
        fs::create_dir_all(&self.directory)?;
        match fs::read(&path) {
            Ok(bytes) => {
                let previous: Writer =
                    serde_json::from_slice(&bytes).map_err(ErrorInput::source)?;
                let root = Identity {
                    pid: previous.pid,
                    seconds: previous.seconds,
                    micros: previous.micros,
                };
                if root.pid <= 1 || root.seconds <= 0 || !(0..1_000_000).contains(&root.micros) {
                    return Err("Previous Agent writer identity cannot be verified".into());
                }
                if !ProcessScope::previous_group_gone(root)? {
                    return Err(ErrorInput::message(format!(
                        "Previous Agent writer {} (process group {}) is still active. Retry when it exits.",
                        previous.instance, root.pid
                    )));
                }
                fs::remove_file(&path)?;
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }
        Ok(Reservation {
            active,
            directory: &self.directory,
            path,
        })
    }

    fn release(&self, instance: &str, session: Option<&str>) -> Result<(), ErrorInput> {
        let mut active = self.active.lock();
        let paths = match session {
            Some(id) => vec![self.path(id)],
            None => active
                .iter()
                .filter(|(_, owner)| owner.as_str() == instance)
                .map(|(path, _)| path.clone())
                .collect(),
        };
        for path in paths {
            if active.get(&path).is_some_and(|owner| owner == instance) {
                match fs::remove_file(&path) {
                    Ok(()) => {}
                    Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                    Err(error) => return Err(error.into()),
                }
                active.remove(&path);
            }
        }
        Ok(())
    }
}

// Keep the same admission through spawn and publication. A rejected
// recovery must not itself leave a new child holding the session.
pub(super) struct Reservation<'a> {
    active: parking_lot::MutexGuard<'a, BTreeMap<PathBuf, String>>,
    directory: &'a Path,
    path: PathBuf,
}

impl Reservation<'_> {
    pub(super) fn publish(mut self, process: &AcpProcess) -> Result<(), ErrorInput> {
        process.require_work()?;
        let root = process
            .scope
            .lock()
            .map_err(|_| "ACP scope lock poisoned")?
            .as_ref()
            .map_err(|error| error.clone())?
            .root_identity();
        let record = Writer {
            instance: process.instance_id.clone(),
            pid: root.pid,
            seconds: root.seconds,
            micros: root.micros,
        };
        let mut staged = tempfile::NamedTempFile::new_in(self.directory)?;
        serde_json::to_writer(&mut staged, &record).map_err(ErrorInput::source)?;
        staged
            .persist_noclobber(&self.path)
            .map_err(|error| ErrorInput::source(error.error))?;
        self.active.insert(self.path, record.instance);
        Ok(())
    }
}

impl AcpProcess {
    pub(in crate::agent_runtime) fn claim_writer(&self, session: &str) -> Result<(), ErrorInput> {
        if !session.is_empty()
            && let Some(registry) = &self.writers
        {
            registry
                .reserve(session)
                .and_then(|slot| slot.publish(self))
                .map_err(|error| {
                    error.context(format!("Cannot acquire Agent writer for {session}"))
                })?;
        }
        Ok(())
    }

    pub(in crate::agent_runtime) fn release_writer(&self, session: &str) -> Result<(), ErrorInput> {
        if let Some(registry) = &self.writers {
            registry.release(&self.instance_id, Some(session))?;
        }
        Ok(())
    }

    pub(super) fn release_process_writers(&self) -> Result<(), ErrorInput> {
        if let Some(registry) = &self.writers {
            registry.release(&self.instance_id, None)?;
        }
        Ok(())
    }
}
