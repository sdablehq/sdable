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

#[cfg(test)]
mod tests {
    use super::*;
    use sdable_core::{
        authority::{AttemptId, ChangeId},
        runtime::ChangeRuntimeSelection,
    };

    #[test]
    fn original_empty_graph_does_not_adopt_current_selection() {
        let project = ProjectId::from("empty-recovery".to_owned());
        let change = ChangeId::from("change:empty".to_owned());
        let attempt = AttemptId::from("attempt:empty".to_owned());
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("project.sqlite3");
        sdable_core::project_storage::ProjectDatabase::create(&path, &project).unwrap();
        let runtime = control_plane::preview::PreviewController::new();
        runtime.register(&project, path.clone()).unwrap();
        runtime
            .update_store(&project, |store| {
                let service = store.create_service(
                    project.clone(),
                    crate::preview_provider::tests::service().configuration,
                )?;
                store.set_selection(ChangeRuntimeSelection {
                    project_id: project.clone(),
                    change_id: change.clone(),
                    inherit_project_defaults: false,
                    selected_service_ids: vec![service.id],
                    revision: 1,
                    updated_at_ms: 1,
                })?;
                Ok(())
            })
            .unwrap();
        let basis =
            adopt_original_empty_runtime_basis(&runtime, &project, &change, &attempt).unwrap();
        assert!(basis.effective_services.is_empty());
        assert!(basis.selected_service_ids.is_empty());
        runtime.remove(&project).unwrap();
        let reopened = control_plane::preview::PreviewController::new();
        reopened.register(&project, path).unwrap();
        assert_eq!(
            reopened.snapshot(&project).unwrap().runtime_basis(&attempt),
            Some(basis)
        );
    }
}
