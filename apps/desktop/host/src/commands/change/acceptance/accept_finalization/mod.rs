use super::*;
use sdable_core::error::{ErrorInput, ErrorScope};

pub(super) fn finish(
    state: &RegistryState,
    project: &ProjectId,
    id: &sdable_core::authority::ChangeId,
    lease: &sdable_core::authority::WriterLease,
) -> Result<sdable_core::acceptance::AcceptProgress, ErrorInput> {
    let admission = super::acceptance_execution::load_runtime(state, project, id)
        .and_then(|runtime| require_finalization_admission(&runtime));
    if let Err(error) = admission {
        return Err(reject_before_commit(state, project, id, lease, error));
    }
    let permit = super::acceptance_execution::continuation(project)?;
    let result = match super::acceptance_execution::finalize(|| match permit.as_ref() {
        Some(permit) => {
            state
                .change
                .finalize_accept_with_continuation(&state.guide, project, id, lease, permit)
        }
        None => state
            .change
            .finalize_accept(&state.guide, project, id, lease),
    }) {
        Ok(result) => result,
        Err(error) => return Err(reject_before_commit(state, project, id, lease, error)),
    };
    if let Ok(progress) = &result {
        super::acceptance_effects::remember_turn_admission(state, project, id, progress.blocks_new_session_turn())?;
        super::orchestration::observe_completed_accept(state, progress);
    }
    emit_change_projection_invalidation(state, project);
    state.publish_change_summaries(project, std::slice::from_ref(id));
    result
}

fn reject_before_commit(
    state: &RegistryState,
    project: &ProjectId,
    id: &sdable_core::authority::ChangeId,
    lease: &sdable_core::authority::WriterLease,
    error: ErrorInput,
) -> ErrorInput {
    let mut primary = ErrorScope::named("acceptFailed").capture(error);
    for handling in [
        acceptance_and_worktree::fail_accept_progress(
            state,
            project,
            id,
            primary.technical_detail.clone(),
        )
        .map(|_| ()),
        super::acceptance_execution::release_after_failure(state, lease),
    ] {
        if let Err(error) = handling {
            primary.handling_failed(ErrorScope::named("errorHandlingFailed").capture(error));
        }
    }
    emit_change_projection_invalidation(state, project);
    state.publish_change_summaries(project, std::slice::from_ref(id));
    primary.into()
}

fn require_finalization_admission(
    runtime: &sdable_core::change_runtime::ChangeRuntime,
) -> Result<(), ErrorInput> {
    if !runtime
        .accept_progress
        .as_ref()
        .is_some_and(|progress| !progress.done && progress.external_effects_complete())
    {
        return Err("Accept external postconditions are incomplete".into());
    }
    require_change_capability("Complete Accept", runtime.capabilities.complete_accept)
}

#[cfg(test)]
mod tests;
