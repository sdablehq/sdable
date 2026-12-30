pub mod acp;
pub mod bridge;
pub mod rpc;

use serde_json::Value;
use std::{
    collections::{BTreeMap, btree_map::Entry},
    io::{self, BufRead},
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, Sender},
    },
};

pub fn json_lines(reader: impl BufRead) -> impl Iterator<Item = io::Result<Value>> {
    reader.lines().filter_map(|line| match line {
        Ok(line) => serde_json::from_str(&line).ok().map(Ok),
        Err(error) => Some(Err(error)),
    })
}

type Destinations<K> = Mutex<BTreeMap<K, Sender<Value>>>;

pub struct Routes<'a, Id> {
    pub pending: &'a Destinations<Id>,
    pub sessions: &'a Destinations<String>,
    pub alive: &'a AtomicBool,
}

#[derive(Debug, PartialEq, Eq)]
pub enum RegistrationError {
    Closed,
    Duplicate,
    Poisoned,
}

impl<Id: Ord> Routes<'_, Id> {
    pub fn register(&self, id: Id) -> Result<Receiver<Value>, RegistrationError> {
        let mut pending = self
            .pending
            .lock()
            .map_err(|_| RegistrationError::Poisoned)?;
        if !self.alive.load(Ordering::Acquire) {
            return Err(RegistrationError::Closed);
        }
        let Entry::Vacant(slot) = pending.entry(id) else {
            return Err(RegistrationError::Duplicate);
        };
        let (sender, receiver) = mpsc::channel();
        slot.insert(sender);
        Ok(receiver)
    }

    pub fn take_response(&self, id: &Id) -> Option<Sender<Value>> {
        self.pending.lock().ok()?.remove(id)
    }

    pub fn session(&self, id: &str) -> Option<Sender<Value>> {
        self.sessions.lock().ok()?.get(id).cloned()
    }

    pub fn disconnect(&self, response: &Value, event: &Value) {
        let pending = {
            let mut requests = self
                .pending
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            self.alive.store(false, Ordering::SeqCst);
            std::mem::take(&mut *requests)
        };
        let sessions = std::mem::take(
            &mut *self
                .sessions
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner),
        );
        for sender in pending.into_values() {
            let _ = sender.send(response.clone());
        }
        for sender in sessions.into_values() {
            let _ = sender.send(event.clone());
        }
    }
}
