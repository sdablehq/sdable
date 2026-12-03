use std::{
    cell::RefCell,
    collections::BTreeMap,
    sync::{Arc, Mutex},
};

type CancelWait = Box<dyn FnOnce() + Send>;

#[derive(Default)]
struct State {
    cancelled: bool,
    next_id: u64,
    waits: BTreeMap<u64, CancelWait>,
}

#[derive(Clone, Default)]
pub(crate) struct ToolRequestCancellation(Arc<Mutex<State>>);

impl ToolRequestCancellation {
    pub(crate) fn cancel(&self) {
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

    pub(crate) fn is_cancelled(&self) -> bool {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .cancelled
    }

    pub(crate) fn check(&self) -> Result<(), sdable_core::error::ErrorInput> {
        if self.is_cancelled() {
            Err(super::tool_rejection(
                "The MCP request was cancelled; admitted business work may still have completed",
            ))
        } else {
            Ok(())
        }
    }

    pub(crate) fn on_cancel(&self, cancel: impl FnOnce() + Send + 'static) -> WaitRegistration {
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

impl std::fmt::Debug for ToolRequestCancellation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ToolRequestCancellation")
            .field("cancelled", &self.is_cancelled())
            .finish()
    }
}

pub(crate) struct WaitRegistration {
    request: ToolRequestCancellation,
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

thread_local! {
    static REQUEST: RefCell<Option<ToolRequestCancellation>> = const { RefCell::new(None) };
}

pub(crate) fn current_tool_request() -> Option<ToolRequestCancellation> {
    REQUEST.with(|slot| slot.borrow().clone())
}

pub(crate) fn with_tool_request<R>(request: ToolRequestCancellation, run: impl FnOnce() -> R) -> R {
    struct Restore(Option<ToolRequestCancellation>);
    impl Drop for Restore {
        fn drop(&mut self) {
            REQUEST.with(|slot| *slot.borrow_mut() = self.0.take());
        }
    }
    let _restore = Restore(REQUEST.with(|slot| slot.replace(Some(request))));
    run()
}

#[cfg(test)]
mod tests;
