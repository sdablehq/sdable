use super::*;

pub(crate) fn materialize_retained_definition(
    app: &tauri::AppHandle,
    project_id: &ProjectId,
    change_id: &sdable_core::authority::ChangeId,
    action_execution_id: &str,
    output_locale: sdable_core::session_context::OutputLocale,
    base_head: &str,
    review: sdable_core::session::DefinitionReviewBundle,
    owner: control_plane::change::DefinitionProgressOwner<'_>,
    database: &std::path::Path,
) -> Result<serde_json::Value, ErrorInput> {
    let prepared: Result<_, ErrorInput> = (|| {
        sdable_core::session::validate_definition_review(&review)
            .map_err(sdable_core::error::ErrorInput::message)?;
        for spec in &review.documents.specs {
            safe_capability(&spec.capability)?;
        }
        let state = app.state::<RegistryState>();
        let actionable = state.change.authority.read_owned_continuation(
            project_id,
            owner.permit,
            |authority| {
                authority
                    .definition_execution_receipt(action_execution_id, project_id, change_id)
                    .map_err(ErrorInput::from)
            },
        )?
        .is_some_and(|(_, actionable)| actionable);
        let committed_receipt = if actionable {
            definition_materialization_receipt_owned(
                &state,
                project_id,
                change_id,
                action_execution_id,
                output_locale,
                owner.permit,
            )?
        } else {
            None
        };
        let runtime = load_owned_definition_runtime(&state, project_id, change_id, owner.permit)?;
        Ok((
            committed_receipt,
            DefinitionSaveBasis {
                base_head: base_head.to_owned(),
                expected_revision: runtime.change.revision,
                predecessors: None,
            },
        ))
    })();
    match prepared {
        Ok((committed_receipt, basis)) => save_definition(
            app,
            project_id,
            change_id,
            action_execution_id,
            output_locale,
            &review,
            committed_receipt,
            basis,
            owner,
            database,
        ),
        Err(mut error) => {
            fail_definition(app, action_execution_id, &mut error, owner);
            Err(error)
        }
    }
}
