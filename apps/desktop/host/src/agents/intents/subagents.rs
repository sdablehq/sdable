pub use sdable_core::session::SubagentModelPreference;

pub(super) const COLLABORATION_GUIDANCE: &str = "When the task can be split and collaboration helps complete the goal, prefer delegating bounded work to subagents. Before creating one, use sdable_list_subagents to read this Turn's model preference and the current available catalog, then choose an explicit Agent and model. Define each task scope, coordinate the work, and aggregate the results. Tool availability and delegation limits remain unchanged.";
