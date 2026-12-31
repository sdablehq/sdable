use crate::{ProjectId, control_plane};
use sdable_core::error::ErrorInput;

pub(super) fn adopt_original_empty_runtime_basis(
    runtime: &control_plane::preview::PreviewController,
    project_id: &ProjectId,
    change_id: &sdable_core::authority::ChangeId,
    attempt_id: &sdable_core::authority::AttemptId,
) -> Result<sdable_core::runtime::AttemptRuntimeBasis, ErrorInput> {
    let selection = sdable_core::runtime::ChangeRuntimeSelection {
        project_id: project_id.clone(),
        change_id: change_id.clone(),
        inherit_project_defaults: false,
        selected_service_ids: vec![],
        revision: 0,
        updated_at_ms: 0,
    };
    let created = runtime.update_store(project_id, |store| {
        store
            .adopt_runtime_basis(
                &selection,
                attempt_id.clone(),
                vec![],
                None,
                crate::commands::preview_runtime::now_ms(),
            )
            .map_err(ErrorInput::from)
    })?;
    let saved = runtime
        .snapshot(project_id)?
        .runtime_basis(attempt_id)
        .ok_or("Original empty runtime basis could not be read back")?;
    if saved != created {
        return Err("Original empty runtime basis changed during recovery".into());
    }
    Ok(saved)
}
