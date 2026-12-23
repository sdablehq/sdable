use sdable_core::{
    command_execution::{Cancellation, WaitRegistration},
    error::ErrorInput,
};
use std::cell::RefCell;

#[derive(Clone, Debug)]
pub(crate) struct ToolRequestCancellation(Cancellation<ErrorInput>);

impl Default for ToolRequestCancellation {
    fn default() -> Self {
        Self(Cancellation::new(|| {
            super::tool_rejection(
                "The MCP request was cancelled; admitted business work may still have completed",
            )
        }))
    }
}
impl ToolRequestCancellation {
    pub(crate) fn into_control(self) -> Cancellation<ErrorInput> {
        self.0
    }
    pub(crate) fn cancel(&self) {
        self.0.cancel()
    }
    pub(crate) fn check(&self) -> Result<(), ErrorInput> {
        self.0.check()
    }
    pub(crate) fn is_cancelled(&self) -> bool {
        self.0.is_cancelled()
    }
    pub(crate) fn on_cancel(&self, cancel: impl FnOnce() + Send + 'static) -> WaitRegistration {
        self.0.on_cancel(cancel)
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
