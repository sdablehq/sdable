use super::*;
use sdable_core::authority::{
    ChangeId,
    cleanup::{CleanupKind, CleanupStep},
};
use sdable_core::{error::ErrorInput, git_material::ChangeWorkspaceCleanup};

pub(super) fn execute(
    state: &RegistryState,
    project: &ProjectId,
    id: &ChangeId,
    source: &std::path::Path,
    revision: u64,
    remove: bool,
) -> Result<crate::control_plane::change::cleanup::CleanupOutcome, ErrorInput> {
    state
        .change
        .settle_registered_finalization(&state.guide, project, id)?;
    let result = state.change.cleanup_using(
        project,
        id,
        revision,
        if remove {
            CleanupKind::Remove
        } else {
            CleanupKind::Delete
        },
        || emit_change_projection_invalidation(state, project),
        |step, current, progress| execute_step(state, project, id, source, current, progress, step),
    );
    let already_done = result
        .as_ref()
        .err()
        .and_then(|error| error.find_source::<sdable_core::authority::AuthorityError>())
        .is_some_and(|error| {
            matches!(
                error.root_failure(),
                sdable_core::authority::AuthorityError::InvalidTransition {
                    from: sdable_core::authority::Stage::Done,
                    ..
                }
            )
        });
    if result.is_ok() || already_done {
        let mut registry = state
            .execution_registry
            .lock()
            .map_err(|_| "execution registry lock poisoned")?;
        let key = (project.clone(), id.clone());
        registry.cleaning_changes.remove(&key);
        registry.approved_definitions.remove(&key);
        registry.closing_accepts.remove(&key);
    }
    emit_change_projection_invalidation(state, project);
    state.publish_change_summaries(project, std::slice::from_ref(id));
    result
}

fn execute_step(
    state: &RegistryState,
    project: &ProjectId,
    id: &ChangeId,
    source: &std::path::Path,
    current: Option<&ChangeRecord>,
    progress: &crate::control_plane::change::cleanup::AdmittedCleanup<'_>,
    step: CleanupStep,
) -> Result<(), ErrorInput> {
    match step {
        CleanupStep::SessionsStopped => {
            state.sessions.stop_for_change_cleanup(progress)?;
        }
        CleanupStep::RuntimeBindings => {
            let attempts = state.change.authority.read_owned(project, |authority| {
                authority.attempts_for_change(id).map_err(ErrorInput::from)
            })?;
            let mut ids = attempts.into_iter().map(|a| a.id).collect::<Vec<_>>();
            if let Some(id) = current.and_then(|record| record.attempt_id.as_ref()) {
                if !ids.contains(id) {
                    ids.push(id.clone());
                }
            }
            let failures = ids
                .into_iter()
                .filter_map(|attempt| remove_attempt_runtime_inner(state, project, &attempt).err())
                .collect::<Vec<_>>();
            if !failures.is_empty() {
                return Err(ErrorInput::combined(
                    "One or more Attempt resources remain in cleanup",
                    failures,
                ));
            }
        }
        CleanupStep::Workspace => {
            if let Some(change) = current {
                state.git.execute_sync(|git| {
                    super::acceptance_execution::settle_for_deletion(
                        &state.change,
                        git,
                        project,
                        change,
                        source,
                        &state.accept_preparations,
                    )
                })?;
            }
            let active = current.filter(|record| {
                record.workspace.state == sdable_core::authority::WorkspaceState::Active
            });
            if active.is_some() || progress.remaining_workspace_failure().is_some() {
                state.change.retire_workspace(project, id, || {
                    let basis = if let Some(basis) = &progress.workspace_cleanup {
                        basis.clone()
                    } else {
                        let workspace = active
                            .and_then(|record| record.workspace.id.as_ref())
                            .ok_or("Change has no Workspace identity")?;
                        let basis = state.git.execute_sync(|git| {
                            git.owned_cleanup_basis(source, workspace.as_str())
                                .map(ChangeWorkspaceCleanup::Owned)
                                .map_err(ErrorInput::source)
                        })?;
                        state
                            .change
                            .update_authority(project, id, &[], &[], |next| {
                                next.record_cleanup_workspace(&progress.key(), basis.clone())
                                    .map_err(ErrorInput::from)
                            })?;
                        basis
                    };
                    if active.is_some_and(|record| {
                        record.workspace.id.as_ref().map(|id| id.as_str())
                            != Some(basis.workspace_id())
                    }) {
                        return Err(
                            "Change cleanup differs from its original Workspace binding".into()
                        );
                    }
                    state.git.execute_sync(|git| {
                        let owner = git
                            .with_business_scope(project.clone(), Some(id.clone()))
                            .with_receipt_owner(crate::git::ReceiptOwner {
                                project_id: project.clone(),
                                command_id: progress.key().as_str().to_owned(),
                            });
                        match &basis {
                            ChangeWorkspaceCleanup::Owned(basis) => {
                                owner.remove_owned_workspace(source, basis)
                            }
                            ChangeWorkspaceCleanup::Exact(basis) => {
                                owner.remove_workspace_with_basis(source, basis)
                            }
                        }
                        .map_err(ErrorInput::source)
                    })
                })?;
            }
        }
        CleanupStep::Materials => {
            let sessions = project_sessions(state, project)?
                .into_iter()
                .filter(|session| session.change_id() == Some(id))
                .map(|session| session.id)
                .collect();
            state.action_journal.prune_change(project, id, &sessions)?;
            state.change.collect_materials(project, id)?;
        }
        CleanupStep::Sessions => {
            state
                .change
                .clear_cleanup_sessions(&state.sessions, project, id, progress)?;
        }
    }
    Ok(())
}
