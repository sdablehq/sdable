use sdable_core::error::ErrorInput;
use serde_json::Value;
use std::cell::RefCell;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ToolInvocation {
    pub invocation_id: String,
    pub session_id: String,
}

impl ToolInvocation {
    pub(crate) fn from_bridge(
        session_id: &str,
        request: &Value,
    ) -> Result<Option<Self>, ErrorInput> {
        let Some(value) = request.get("invocationId") else {
            return Ok(None);
        };
        let id = value
            .as_str()
            .filter(|id| {
                !id.is_empty()
                    && id.len() <= 200
                    && id
                        .bytes()
                        .all(|c| c.is_ascii_alphanumeric() || b"-_:".contains(&c))
            })
            .ok_or("Invalid MCP invocation identity")?;
        Ok(Some(Self {
            invocation_id: id.to_owned(),
            session_id: session_id.to_owned(),
        }))
    }
}

thread_local! {
    static INVOCATION: RefCell<Option<ToolInvocation>> = const { RefCell::new(None) };
}

pub(crate) fn current_tool_invocation() -> Option<ToolInvocation> {
    INVOCATION.with(|slot| slot.borrow().clone())
}

pub(crate) fn with_tool_invocation<R>(
    invocation: Option<ToolInvocation>,
    run: impl FnOnce() -> R,
) -> R {
    struct Restore(Option<ToolInvocation>);
    impl Drop for Restore {
        fn drop(&mut self) {
            INVOCATION.with(|slot| {
                *slot.borrow_mut() = self.0.take();
            });
        }
    }
    let previous = INVOCATION.with(|slot| slot.replace(invocation));
    let _restore = Restore(previous);
    run()
}

#[cfg(test)]
mod tests;
