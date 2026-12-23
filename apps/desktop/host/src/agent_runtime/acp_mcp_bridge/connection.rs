use crate::agents::ToolRequestCancellation;

pub(super) type Connection = agent_transport::bridge::Connection<ToolRequestCancellation>;

impl agent_transport::bridge::Cancellation for ToolRequestCancellation {
    fn cancel(&self) {
        ToolRequestCancellation::cancel(self);
    }
}
