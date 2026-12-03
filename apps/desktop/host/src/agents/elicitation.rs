use super::*;
use sdable_core::error::ErrorInput;
use std::sync::Arc;

#[derive(Clone)]
pub struct AgentElicitationRequest {
    pub payload: Value,
    pub tool_call_id: Option<String>,
}
pub type AgentElicitationResponder = Box<dyn FnOnce(Value) -> Result<(), ErrorInput> + Send>;
pub type AgentElicitationHandler = Arc<
    dyn Fn(
            AgentElicitationRequest,
            AgentElicitationResponder,
        ) -> Result<AgentPermissionCancellation, ErrorInput>
        + Send
        + Sync,
>;
