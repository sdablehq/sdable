use super::*;
use crate::{preview_capture_files as files, preview_provider::PreviewComputerObservation};
use sdable_core::{
    authority::AttemptId,
    error::{ErrorInput, ErrorScope},
    runtime::{AttemptServiceBinding, PreviewCapture, RegisteredPreviewCapture},
    runtime_instance::ServiceRuntimeRef,
};

#[derive(Default)]
pub(super) struct CaptureMetadata {
    pub source_turn_id: Option<sdable_core::session::TurnId>,
    pub requirement_keys: Vec<String>,
    pub evidence_rationale: Option<String>,
}

pub(super) fn create_registered(
    state: &RegistryState,
    target: &control_plane::preview_target::PreviewControlTarget,
    binding: &AttemptServiceBinding,
    metadata: CaptureMetadata,
    produce: impl FnOnce(&std::path::Path) -> Result<PreviewComputerObservation, ErrorInput>,
) -> Result<PreviewCapture, ErrorInput> {
    let actor = match metadata.source_turn_id.as_ref() {
        Some(turn) => {
            let sessions = state.sessions.read_turn(turn)?;
            let turn = sessions
                .turn(turn)
                .ok_or("Capture source Turn is unavailable")?;
            sdable_core::action::ActionActor::Agent {
                session_id: turn.session_id.as_str().into(),
            }
        }
        None => sdable_core::action::ActionActor::Human,
    };
    let root = state
        .project_preview_runtime(&binding.project_id)
        .map_err(sdable_core::error::ErrorInput::message)?;
    recover(state, &root, binding)?;
    let basis =
        super::capture_evidence::current_basis(state, &binding.project_id, &binding.change_id)?;
    let created = match files::begin_create(&root, binding) {
        Ok(created) => created,
        Err(error) => return finish(Err(error), recover(state, &root, binding)),
    };
    let execution = match control_plane::managed_execution::ManagedExecution::capture(
        state,
        binding,
        actor,
        &created.id,
    ) {
        Ok(execution) => execution,
        Err(error) => return finish(Err(error), recover(state, &root, binding)),
    };
    execution
        .execute_capture(
            "capturing",
            || {
                let result = (|| {
                    let observation = produce(&created.staging_path)?;
                    if observation.output_path != created.staging_path {
                        return Err("Capture producer returned a different output path".into());
                    }
                    let bytes = std::fs::read(&created.staging_path).map_err(ErrorInput::from)?;
                    if bytes.is_empty() {
                        return Err("Preview provider completed without an image".into());
                    }
                    let current_basis = super::capture_evidence::current_basis(
                        state, &binding.project_id, &binding.change_id,
                    )?;
                    crate::git::GitMaterialError::check_material_basis(
                        &basis, &current_basis, "Verification basis changed during Capture",
                    ).map_err(ErrorInput::source)?;
                    let (_, current) = super::preview_agent_operations::bound_preview_for_agent(
                        state,
                        &binding.project_id,
                        &binding.change_id,
                        target,
                    )?;
                    let capture = PreviewCapture {
                        verification_basis: Some(basis),
                        image_sha256: Some(super::capture_evidence::image_digest(&bytes)),
                        webview_window_state: observation.webview_window_state,
                        target_observation: observation.target_observation,
                        window_state_error: observation.window_state_error,
                        id: created.id.clone(),
                        source_turn_id: metadata.source_turn_id,
                        route: observation.url,
                        file_path: created.file_path.clone(),
                        created_at_ms: created.created_at_ms,
                        requirement_keys: metadata.requirement_keys,
                        evidence_rationale: metadata.evidence_rationale,
                        observation_revision: Some(observation.revision),
                    };
                    created.publish()?;
                    state.runtime.append_control_capture(
                        target,
                        &current.attempt_id,
                        capture.clone(),
                    )?;
                    Ok(capture)
                })();
                finish(result, recover(state, &root, binding))
            },
            |capture| {
                serde_json::json!({"captureId":capture.id,"attemptId":binding.attempt_id,
                    "serviceId":binding.service_id,"path":capture.file_path})
            },
        )
}

pub(super) fn delete_registered(
    state: &RegistryState,
    project: &ProjectId,
    attempt: &AttemptId,
    id: &str,
) -> Result<(), ErrorInput> {
    if state
        .runtime
        .snapshot(project)?
        .capture(project, attempt, id)
        .is_none()
    {
        return Ok(());
    }
    with_registered_files(state, project, attempt, id, |root, record| {
        if let Err(error) =
            files::stage_delete(root, attempt, &record.source_service_id, &record.capture)
        {
            return finish(Err(error), recover_record(state, root, record));
        }
        let result = state.runtime.update_store(project, |runtime| {
            runtime.remove_capture(project, attempt, id);
            Ok(())
        });
        finish(result, recover_record(state, root, record))
    })
}

pub(super) fn read_registered(
    state: &RegistryState,
    project: &ProjectId,
    attempt: &AttemptId,
    id: &str,
) -> Result<(PreviewCapture, Vec<u8>), ErrorInput> {
    with_registered_files(state, project, attempt, id, |_, record| {
        let bytes = std::fs::read(&record.capture.file_path)
            .map_err(|error| ErrorInput::from(error).context("could not read preview capture"))?;
        Ok((record.capture.clone(), bytes))
    })
}

fn with_registered_files<T>(
    state: &RegistryState,
    project: &ProjectId,
    attempt: &AttemptId,
    id: &str,
    operation: impl FnOnce(&std::path::Path, &RegisteredPreviewCapture) -> Result<T, ErrorInput>,
) -> Result<T, ErrorInput> {
    let record = state
        .runtime
        .snapshot(project)?
        .capture(project, attempt, id)
        .ok_or("Preview Capture is not registered in this Attempt")?;
    let instance = ServiceRuntimeRef::new(attempt.clone(), record.source_service_id.clone());
    state
        .runtime
        .with_runtime_observation(attempt, || {
            state.runtime.with_instance_operation(&instance, || {
                let root = state
                    .project_preview_runtime(project)
                    .map_err(sdable_core::error::ErrorInput::message)?;
                crate::attempt_runtime_removal::ensure_not_removing(&root, project, attempt)?;
                let runtime = state.runtime.snapshot(project)?;
                let record = runtime
                    .capture(project, attempt, id)
                    .ok_or("Preview Capture is not registered in this Attempt")?;
                files::recover_scope(&root, &runtime, project, attempt, &record.source_service_id)?;
                operation(&root, &record)
            })
        })?
        .ok_or_else(|| "Preview lifecycle operation is in progress".into())
}

fn recover(
    state: &RegistryState,
    root: &std::path::Path,
    binding: &AttemptServiceBinding,
) -> Result<(), ErrorInput> {
    files::recover_scope(
        root,
        &state.runtime.snapshot(&binding.project_id)?,
        &binding.project_id,
        &binding.attempt_id,
        &binding.service_id,
    )
}
fn recover_record(
    state: &RegistryState,
    root: &std::path::Path,
    record: &RegisteredPreviewCapture,
) -> Result<(), ErrorInput> {
    files::recover_scope(
        root,
        &state.runtime.snapshot(&record.project_id)?,
        &record.project_id,
        &record.attempt_id,
        &record.source_service_id,
    )
}

fn finish<T>(
    result: Result<T, ErrorInput>,
    recovery: Result<(), ErrorInput>,
) -> Result<T, ErrorInput> {
    match (result, recovery) {
        (Err(primary), Err(handling)) => {
            let mut primary = ErrorScope::named("previewCaptureFailed").capture(primary);
            primary.handling_failed(ErrorScope::named("errorHandlingFailed").capture(handling));
            Err(primary.into())
        }
        (Err(error), _) | (Ok(_), Err(error)) => Err(error),
        (Ok(value), Ok(())) => Ok(value),
    }
}

#[cfg(test)]
mod tests;
