use super::super::*;
use sdable_core::{error::ErrorInput, session_context::WorkspaceContextObservation};

pub(super) fn observe(
    state: &RegistryState,
    change: &ChangeRecord,
    cwd: &std::path::Path,
) -> Result<WorkspaceContextObservation, ErrorInput> {
    state.git.execute_sync(|git| {
        observe_workspace(git, cwd, |material| {
            attempt_verification_basis(
                state,
                &change.project_id,
                change
                    .attempt_id
                    .as_ref()
                    .ok_or("Running Change has no Attempt")?,
                material,
            )
        })
    })
}

fn observe_workspace(
    service: &crate::git::GitSession,
    cwd: &std::path::Path,
    verification_basis: impl FnOnce(String) -> Result<String, ErrorInput>,
) -> Result<WorkspaceContextObservation, ErrorInput> {
    let (git, material) = service.observe_material(cwd).map_err(ErrorInput::source)?;
    let verification_basis = verification_basis(material)?;
    Ok(WorkspaceContextObservation {
        observed_at_ms: control_plane::now_ms()?,
        git,
        verification_basis,
    })
}

#[cfg(test)]
mod tests;
