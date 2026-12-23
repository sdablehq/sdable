use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
    time::Duration,
};

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProcessFact {
    pub supervisor_pid: u32,
    pub supervisor_started_at: String,
}

type CancelWait = Box<dyn FnOnce() + Send>;

#[derive(Default)]
struct State {
    cancelled: bool,
    next_id: u64,
    waits: BTreeMap<u64, CancelWait>,
}

#[derive(Clone, Default)]
struct Signal(Arc<Mutex<State>>);

impl Signal {
    pub fn cancel(&self) {
        let waits = {
            let mut state = self
                .0
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            state.cancelled = true;
            std::mem::take(&mut state.waits)
        };
        for (_, cancel) in waits {
            cancel();
        }
    }

    pub fn is_cancelled(&self) -> bool {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .cancelled
    }

    pub fn on_cancel(&self, cancel: impl FnOnce() + Send + 'static) -> WaitRegistration {
        let mut state = self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if state.cancelled {
            drop(state);
            cancel();
            return WaitRegistration {
                request: self.clone(),
                id: None,
            };
        }
        let id = state.next_id;
        state.next_id += 1;
        state.waits.insert(id, Box::new(cancel));
        WaitRegistration {
            request: self.clone(),
            id: Some(id),
        }
    }
}

impl std::fmt::Debug for Signal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Signal")
            .field("cancelled", &self.is_cancelled())
            .finish()
    }
}

pub struct WaitRegistration {
    request: Signal,
    id: Option<u64>,
}

impl Drop for WaitRegistration {
    fn drop(&mut self) {
        if let Some(id) = self.id {
            self.request
                .0
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .waits
                .remove(&id);
        }
    }
}

#[derive(Debug, Clone)]
pub struct Cancellation<E> {
    signal: Signal,
    error: fn() -> E,
}

impl<E> Cancellation<E> {
    pub fn new(error: fn() -> E) -> Self {
        Self {
            signal: Signal::default(),
            error,
        }
    }
    pub fn cancel(&self) {
        self.signal.cancel()
    }
    pub fn is_cancelled(&self) -> bool {
        self.signal.is_cancelled()
    }
    pub fn check(&self) -> Result<(), E> {
        if self.is_cancelled() {
            Err((self.error)())
        } else {
            Ok(())
        }
    }
    pub fn on_cancel(&self, cancel: impl FnOnce() + Send + 'static) -> WaitRegistration {
        self.signal.on_cancel(cancel)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Timeout<'a> {
    pub stage: &'a str,
    pub timeout_ms: u64,
    pub elapsed_ms: u64,
}

impl<'a> Timeout<'a> {
    pub fn new(stage: &'a str, limit: Duration, elapsed: Duration) -> Self {
        Self {
            stage,
            timeout_ms: limit.as_millis().try_into().unwrap_or(u64::MAX),
            elapsed_ms: elapsed.as_millis().try_into().unwrap_or(u64::MAX),
        }
    }
}
impl std::fmt::Display for Timeout<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{} timed out after {} milliseconds",
            self.stage, self.timeout_ms
        )
    }
}
impl std::error::Error for Timeout<'_> {}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[expect(
        clippy::disallowed_methods,
        reason = "This scoped fixture joins the sole cancellation sender before inspecting its signal."
    )]
    fn signal_detaches_completed_observers_and_supports_late_registration() {
        let token = Cancellation::new(|| "stopped");
        let (sender, rx) = std::sync::mpsc::channel();
        let dropped = token.on_cancel(|| panic!("completed"));
        drop(dropped);
        let handle = token.on_cancel(move || sender.send(42).unwrap());
        let stop = token.clone();
        std::thread::scope(|scope| {
            scope.spawn(move || stop.cancel());
        });
        assert_eq!(rx.try_recv(), Ok(42));
        token.cancel();
        drop(handle);
        assert_eq!(token.check(), Err("stopped"));
        let late = token.clone();
        let _registered = token.on_cancel(move || assert!(late.is_cancelled()));
        assert_eq!(
            Timeout::new("probe", Duration::from_secs(1), Duration::from_millis(1050)).elapsed_ms,
            1050
        );
    }
}
