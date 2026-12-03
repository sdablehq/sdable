use super::*;
use sdable_core::{
    authority::decisions::HumanDecisionRecord, error::ErrorInput, session::AgentSession,
};

pub(super) fn effective_decisions(
    state: &RegistryState,
    session: &AgentSession,
) -> Result<Vec<HumanDecisionRecord>, ErrorInput> {
    let Some(change_id) = session.change_id() else {
        return Ok(vec![]);
    };
    Ok(load_change_runtime(state, &session.project_id, change_id)?
        .human_decisions
        .into_iter()
        .filter(|decision| decision.effective)
        .collect())
}
