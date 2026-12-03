use super::*;

pub(crate) use agent_runtime::prompt_answer_observation;

pub(crate) fn prepare_interaction_input(
    input: &mut sdable_core::session_context::AgentInput,
    continuation: Option<&sdable_core::session::SessionInteraction>,
) -> Result<serde_json::Value, ErrorInput> {
    agent_runtime::SessionController::prepare_interaction_continuation(input, continuation)?;
    Ok(prompt_answer_observation(input))
}
