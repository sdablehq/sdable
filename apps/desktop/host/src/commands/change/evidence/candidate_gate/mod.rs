use super::*;
use sdable_core::error::ErrorInput;

#[tauri::command(async, root = "crate")]
pub fn get_projection_invalidation_revision(state: State<'_, RegistryState>) -> u64 {
    state
        .projection_invalidation_revision
        .load(std::sync::atomic::Ordering::SeqCst)
}

#[derive(serde::Serialize)]
#[serde(untagged)]
pub enum ChangeProjectionRead {
    Projection(DesktopChangeDetail),
    UnsupportedContentFormat {
        #[serde(rename = "unsupportedContentFormat")]
        unsupported_content_format: bool,
    },
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DesktopChangeDetail {
    attempt: Option<sdable_core::authority::AttemptRecord>,
    workspace_path: Option<String>,
    change: sdable_core::authority::ChangeRecord,
    integrity: sdable_core::change_runtime::ChangeRuntimeIntegrity,
    state: sdable_core::change_runtime::ChangeRuntimeState,
    capabilities: sdable_core::change_runtime::ChangeRuntimeCapabilities,
    accept_progress: Option<sdable_core::acceptance::AcceptProgress>,
    accept_execution: Option<sdable_core::acceptance::AcceptExecution>,
    cleanup_progress: Option<sdable_core::authority::cleanup::CleanupProgress>,
    accept_observation: Option<crate::control_plane::change::accept_observation::AcceptObservation>,
    action_executions: Vec<sdable_core::action::ActionExecution>,
    action_applicability: Vec<sdable_core::action::association::ActionApplicability>,
}

fn target_action_observations(
    runtime: &sdable_core::change_runtime::ChangeRuntime,
) -> Vec<sdable_core::action::ActionExecution> {
    use sdable_core::action::{ActionKey, ActionStatus};
    runtime
        .action_executions
        .iter()
        .filter(|action| {
            matches!(
                action.status,
                ActionStatus::Active | ActionStatus::NeedsInput
            ) || action.kind == ActionKey::AcceptChange
                && (runtime.accept_progress.as_ref().is_some_and(|progress| {
                    action.accept_command_id() == Some(progress.command_id.as_str())
                }) || runtime.accept_execution.as_ref().is_some_and(|execution| {
                    action.source_command_id.as_deref() == Some(execution.command_id.as_str())
                }))
        })
        .cloned()
        .map(|mut action| {
            if let Some(progress) = &runtime.accept_progress {
                action.project_accept_progress(progress);
            }
            action
        })
        .collect()
}

#[tauri::command(root = "crate")]
pub async fn get_change_projection(
    app: tauri::AppHandle,
    project_id: String,
    change_id: String,
) -> Result<ChangeProjectionRead, crate::response::CommandError> {
    crate::command_error_scope!("get_change_projection", async {
        crate::control_plane::blocking::run("Change projection read", move || {
            let state = app.state::<RegistryState>();
            let project = ProjectId::from(project_id);
            let id = sdable_core::authority::ChangeId::from(change_id);
            let source = registered_project_source(&state, &project)?;
            let (mut runtime, actions, observation_order) = match state
                .change
                .change_detail_ordered(
                    crate::commands::work_round::CoordinatorRead::new(&state),
                    &project,
                    &id,
                    &state.projection_revision,
                ) {
                Ok(read) => read,
                Err(error)
                    if matches!(
                        error.find_source::<sdable_core::authority::AuthorityError>(),
                        Some(sdable_core::authority::AuthorityError::UnsupportedContentFormat(_))
                    ) =>
                {
                    return Ok(ChangeProjectionRead::UnsupportedContentFormat {
                        unsupported_content_format: true,
                    });
                }
                Err(error) => return Err(ErrorInput::from(error)),
            };
            crate::commands::definition_revision::enrich_pending_revision(
                &state,
                &project,
                &mut runtime.change,
            )?;
            runtime.accept_execution = super::acceptance_execution::active(&state, &project, &id)?;
            let workspace_path = runtime
                .change
                .workspace
                .id
                .as_ref()
                .and_then(|id| crate::git::workspace_path(&source, id.as_str()).ok())
                .map(|p| p.to_string_lossy().into_owned());
            let accept_observation = runtime.accept_progress.clone().and_then(|progress| {
                let request = runtime
                    .accept_execution
                    .as_ref()
                    .map(|execution| execution.command_id.clone())
                    .unwrap_or_else(|| progress.command_id.clone());
                crate::control_plane::change::accept_observation::assemble(
                    progress,
                    &request,
                    Some(&actions),
                    observation_order,
                )
            });
            let action_executions = target_action_observations(&runtime);
            let action_applicability = action_executions
                .iter()
                .map(|action| {
                    sdable_core::action::association::for_change_with_session_presence(
                        action,
                        &runtime,
                        sdable_core::action::association::AcceptOwnerObservation::Observed,
                        None,
                    )
                })
                .collect();
            let mut accept_observation = accept_observation;
            if let Some(observation) = accept_observation.as_mut() {
                crate::control_plane::change::accept_observation::attach_live_closing(
                    &state,
                    observation,
                );
            }
            Ok(ChangeProjectionRead::Projection(DesktopChangeDetail {
                attempt: runtime.attempt,
                workspace_path,
                change: runtime.change,
                integrity: runtime.integrity,
                state: runtime.state,
                capabilities: runtime.capabilities,
                accept_progress: runtime.accept_progress,
                accept_execution: runtime.accept_execution,
                cleanup_progress: runtime.cleanup_progress,
                accept_observation,
                action_executions,
                action_applicability,
            }))
        })
        .await
    })
}

#[derive(serde::Serialize)]
pub struct ChangeVerificationRead {
    pub projection: sdable_core::change_read_projection::ChangeReadProjection,
    pub diagnostic: Option<crate::response::CommandError>,
}

#[tauri::command(root = "crate")]
pub async fn get_change_verification(
    app: tauri::AppHandle,
    project_id: String,
    change_id: String,
    revision: u64,
) -> Result<ChangeVerificationRead, crate::response::CommandError> {
    crate::command_error_scope!("get_change_verification", async {
        crate::control_plane::blocking::run("Read Change verification", move || {
            let state = app.state::<RegistryState>();
            let (projection, diagnostic) = state.change.change_verification(
                &ProjectId::from(project_id),
                &sdable_core::authority::ChangeId::from(change_id),
                revision,
            )?;
            Ok(ChangeVerificationRead {
                projection,
                diagnostic: diagnostic.map(crate::response::CommandError::Failure),
            })
        })
        .await
    })
}

pub(super) fn submit_evidence_inner(
    state: &RegistryState,
    project_id: String,
    change_id: String,
    evidence: sdable_core::evidence::EvidenceInput,
    bindings: Vec<sdable_core::evidence::EvidenceBindingInput>,
    command_id: String,
    observer_session: Option<sdable_core::session::SessionId>,
) -> Result<sdable_core::evidence::EvidenceSubmissionResult, ErrorInput> {
    submit_snapshot_inner(
        state,
        project_id,
        change_id,
        evidence.into(),
        bindings,
        command_id,
        observer_session,
    )
}

pub(super) fn submit_snapshot_inner(
    state: &RegistryState,
    project_id: String,
    change_id: String,
    evidence: sdable_core::evidence::EvidenceSnapshot,
    bindings: Vec<sdable_core::evidence::EvidenceBindingInput>,
    command_id: String,
    observer_session: Option<sdable_core::session::SessionId>,
) -> Result<sdable_core::evidence::EvidenceSubmissionResult, ErrorInput> {
    let project_id = ProjectId::from(project_id);
    ensure_registered_project(&state, &project_id)?;
    let source_path = registered_project_source(&state, &project_id)?;
    let change_id = sdable_core::authority::ChangeId::from(change_id);
    let mut evidence = evidence;
    evidence.summary = sdable_core::evidence::normalize_summary(&evidence.summary)
        .map_err(sdable_core::evidence::EvidenceError::into_admission_input)?;
    let image_lease = if evidence.kind == sdable_core::evidence::EvidenceKind::Image {
        Some(state.change.retain_image(&project_id, &evidence.content)?)
    } else {
        None
    };
    if let Some(image) = &image_lease {
        evidence.content = image.to_string();
    }
    if let Some(receipt) = state
        .change
        .authority
        .read_owned(&project_id, |repository| {
            repository.replay_snapshot_evidence(
                &project_id,
                &change_id,
                &evidence,
                &bindings,
                &command_id,
            )
        })?
    {
        return Ok(receipt);
    }
    let runtime = load_bound_running_runtime(state, &project_id, &change_id)?;
    let change = &runtime.change;
    let attempt_id = runtime
        .attempt
        .as_ref()
        .expect("runtime checked")
        .id
        .clone();
    let worktree_path = state
        .git
        .execute_sync(|git| verified_change_workspace(git, &source_path, change))?
        .path;
    let candidate_basis = attempt_verification_basis(
        &state,
        &project_id,
        &attempt_id,
        state.git.execute_sync(|git| {
            git.material_fingerprint(&worktree_path)
                .map_err(ErrorInput::source)
        })?,
    )?;
    let result = state
        .change
        .authority
        .write_owned(&project_id, |repository| {
            repository.submit_snapshot(
                &project_id,
                &change_id,
                &attempt_id,
                observer_session,
                evidence,
                bindings,
                candidate_basis,
                sdable_core::evidence::EvidenceProvenance {
                    source: sdable_core::evidence::EvidenceSource::AgentReport,
                    source_action_execution: None,
                },
                command_id,
                None,
            )
        })?;
    emit_change_resource_projection_invalidation(state, &project_id, &change_id);
    state.publish_change_summaries(&project_id, std::slice::from_ref(&change_id));
    Ok(result)
}

pub(super) fn bind_evidence_inner(
    state: &RegistryState,
    project_id: String,
    change_id: String,
    evidence_id: String,
    bindings: Vec<sdable_core::evidence::EvidenceBindingInput>,
    command_id: String,
) -> Result<Vec<sdable_core::evidence::EvidenceBinding>, ErrorInput> {
    let project_id = ProjectId::from(project_id);
    ensure_registered_project(&state, &project_id)?;
    let source_path = registered_project_source(&state, &project_id)?;
    let change_id = sdable_core::authority::ChangeId::from(change_id);
    let runtime = load_bound_running_runtime(state, &project_id, &change_id)?;
    let attempt_id = runtime
        .attempt
        .as_ref()
        .expect("runtime checked")
        .id
        .clone();
    let worktree_path = state
        .git
        .execute_sync(|git| verified_change_workspace(git, &source_path, &runtime.change))?
        .path;
    let candidate_basis = attempt_verification_basis(
        state,
        &project_id,
        &attempt_id,
        state.git.execute_sync(|git| {
            git.material_fingerprint(&worktree_path)
                .map_err(ErrorInput::source)
        })?,
    )?;
    let result = state
        .change
        .authority
        .write_owned(&project_id, |repository| {
            repository.bind_evidence(
                &project_id,
                &change_id,
                &attempt_id,
                &sdable_core::evidence::EvidenceId::from(evidence_id),
                bindings,
                candidate_basis,
                sdable_core::evidence::EvidenceProvenance {
                    source: sdable_core::evidence::EvidenceSource::AgentReport,
                    source_action_execution: None,
                },
                command_id,
            )
        })?;
    emit_change_resource_projection_invalidation(state, &project_id, &change_id);
    state.publish_change_summaries(&project_id, std::slice::from_ref(&change_id));
    Ok(result)
}

pub(super) fn admit_preview_capture_evidence_result(
    state: State<'_, RegistryState>,
    project_id: String,
    change_id: String,
    requirement_keys: Vec<String>,
    capture_id: String,
    summary: String,
    command_id: String,
    output_locale: sdable_core::session_context::OutputLocale,
) -> Result<sdable_core::evidence::EvidenceRecord, ErrorInput> {
    use base64::Engine;
    let summary = sdable_core::evidence::normalize_summary(&summary).map_err(ErrorInput::source)?;
    let project_id = ProjectId::from(project_id);
    ensure_registered_project(&state, &project_id)?;
    let change_id = sdable_core::authority::ChangeId::from(change_id);
    let selected_requirement_keys = requirement_keys;
    if selected_requirement_keys.is_empty() {
        return Err("at least one Requirement must be selected".into());
    }
    if let Some(record) = state.change.replay_capture_admission(
        &project_id,
        &change_id,
        &capture_id,
        &selected_requirement_keys,
        &summary,
        &command_id,
    )? {
        return Ok(record);
    }
    let change_runtime = load_bound_running_runtime(&state, &project_id, &change_id)?;
    let attempt_id = change_runtime
        .attempt
        .as_ref()
        .expect("runtime checked")
        .id
        .clone();
    let material_basis = super::capture_evidence::basis_for_change(&state, &change_runtime.change)?;
    let (capture, bytes) = super::capture_evidence::read_for_admission(
        &state,
        &project_id,
        &attempt_id,
        &capture_id,
        &material_basis,
    )?;
    let content = state.change.retain_image(
        &project_id,
        &format!(
            "data:image/png;base64,{}",
            base64::engine::general_purpose::STANDARD.encode(bytes)
        ),
    )?;
    let session = state
        .sessions
        .read(&project_id)?
        .established_sessions_for_project(&project_id)
        .into_iter()
        .find(|s| s.change_id() == Some(&change_id));
    let action_session = session
        .as_ref()
        .map(|session| session.id.clone())
        .ok_or("Evidence admission requires a bound Change session")?;
    let applicability_rationale = capture
        .evidence_rationale
        .unwrap_or_else(|| crate::i18n::preview_capture_rationale(output_locale).into());
    let record =
        state
            .change
            .admit_capture_evidence(control_plane::change::CaptureEvidenceAdmission {
                project: project_id,
                change: change_id,
                attempt: attempt_id,
                session: action_session,
                material_basis,
                capture_id,
                summary,
                content: content.to_string(),
                command: command_id,
                bindings: selected_requirement_keys
                    .into_iter()
                    .map(
                        |requirement_key| sdable_core::evidence::EvidenceBindingInput {
                            requirement_key,
                            applicability_rationale: applicability_rationale.clone(),
                            limitations: Vec::new(),
                        },
                    )
                    .collect(),
            })?;
    Ok(record)
}

#[tauri::command(async, root = "crate")]
pub async fn admit_preview_capture_evidence(
    worker_app: tauri::AppHandle,
    project_id: String,
    change_id: String,
    requirement_keys: Vec<String>,
    capture_id: String,
    summary: String,
    command_id: String,
    output_locale: sdable_core::session_context::OutputLocale,
) -> crate::response::AppResponse {
    let result = crate::control_plane::blocking::run("admit_preview_capture_evidence", move || {
        let state = worker_app.state::<RegistryState>();
        admit_preview_capture_evidence_result(
            state,
            project_id,
            change_id,
            requirement_keys,
            capture_id,
            summary,
            command_id,
            output_locale,
        )
    })
    .await;
    crate::response::AppResponse::from_scoped_result(
        sdable_core::error::ErrorScope::named("admit_preview_capture_evidence"),
        output_locale,
        result,
    )
}

#[tauri::command(root = "crate")]
pub async fn verify_candidate(
    app: tauri::AppHandle,
    project_id: String,
    change_id: String,
    command_id: String,
    output_locale: sdable_core::session_context::OutputLocale,
) -> crate::response::AppResponse {
    let result = verify_candidate_result(app, project_id, change_id, command_id).await;
    crate::response::AppResponse::from_scoped_result(
        sdable_core::error::ErrorScope::named("verify_candidate"),
        output_locale,
        result,
    )
}

#[tauri::command(async, root = "crate")]
pub async fn get_evidence_original(
    app: tauri::AppHandle,
    project_id: String,
    change_id: String,
    evidence_id: String,
) -> Result<String, crate::response::CommandError> {
    crate::command_error_scope!("get_evidence_original", async {
        crate::control_plane::blocking::run("get_evidence_original", move || {
            let state = app.state::<RegistryState>();
            let project = ProjectId::from(project_id);
            ensure_registered_project(&state, &project)?;
            let change = sdable_core::authority::ChangeId::from(change_id);
            let record = state
                .change
                .evidence_for_change(&project, &change)?
                .evidence_for_change(&project, &change)
                .into_iter()
                .find(|record| record.id.as_str() == evidence_id)
                .ok_or("Evidence is unavailable in this Change")?;
            if record.kind == sdable_core::evidence::EvidenceKind::Image {
                sdable_core::evidence::resources::read_from(
                    &state.change.image_resources(&project)?,
                    &record.content,
                )
                .map_err(ErrorInput::from)
            } else {
                Ok(record.content)
            }
        })
        .await
    })
}

#[cfg(test)]
mod tests;

#[cfg(test)]
#[path = "../candidate_gate_read_tests.rs"]
pub(super) mod read_tests;
