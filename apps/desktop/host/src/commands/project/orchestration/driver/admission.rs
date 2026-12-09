use super::boundary::{command_owner, observe, settle};
use super::*;
use tauri::Manager;

pub(super) fn reconcile_preparation(
    state: &RegistryState,
    project: &ProjectId,
    activation: u64,
    task: &OrchestrationSubscription,
    link: &OrchestrationOperation,
    executing: bool,
    transport_failure: Option<serde_json::Value>,
) -> Result<Option<sdable_core::acceptance::AcceptPreparation>, ErrorInput> {
    let request = sdable_core::acceptance::preparation_requests::PreparationRequest {
        command_id: link.id.clone(),
        project_id: project.clone(),
        change_id: task.change_id.clone(),
        revision: link.basis["revision"]
            .as_u64()
            .ok_or("Preparation revision missing")?,
        acceptance_basis: link.basis["acceptanceBasis"]
            .as_str()
            .ok_or("Preparation basis missing")?
            .into(),
    };
    let receipt = super::super::acceptance_preparation::reconcile_request(state, &request)?;
    let prepared = super::preparation::consume(
        receipt,
        executing,
        transport_failure.or_else(|| link.result.as_ref()?.get("failure").cloned()),
        |outcome, result| settle(state, project, &link.id, outcome, result),
    )?;
    if prepared.as_ref().is_some_and(|p| p.conflicts.is_empty()) {
        let mut slots = state
            .orchestration_drivers
            .lock()
            .map_err(|_| "Orchestration driver lock poisoned")?;
        if let Some(slot) = activation_slot(&mut slots, project, activation) {
            slot.observed.remove(&task.id);
        }
    }
    Ok(prepared)
}

pub(super) async fn observe_prepared_draft(
    app: &tauri::AppHandle,
    project: ProjectId,
) -> Result<Option<PreparedDraftCandidate>, ErrorInput> {
    let sync_project = project.clone();
    command_owner(app, "Prepared Draft queue observation", move |state| {
        state
            .change
            .authority
            .write_owned(&sync_project, |repository| {
                repository
                    .orchestration()
                    .observe_prepared_queue(&sync_project)
                    .map_err(ErrorInput::from)
            })
    })
    .await?;
    let read_project = project.clone();
    observe(app, "Prepared Draft observation", move |state| {
        Ok(state
            .change
            .authority
            .read_owned(&read_project, |repository| {
                Ok(repository
                    .orchestration_read()
                    .next_prepared_candidate(&read_project)?)
            })?)
    })
    .await
}

/// Resolves the exact commit of one prepared candidate before any admission write.
pub(crate) async fn resolve_candidate_basis(
    app: &tauri::AppHandle,
    project: ProjectId,
    prepared: &PreparedDraftCandidate,
) -> Result<serde_json::Value, ErrorInput> {
    let git_app = app.clone();
    let git_project = project;
    let revision = prepared.revision;
    let reference = prepared.reference.clone();
    crate::control_plane::blocking::run("Prepared Draft Git observation", move || {
        let state = git_app.state::<RegistryState>();
        let source = registered_project_source(&state, &git_project)?;
        let git = &state.git;
        let (_, commit) = git.execute_sync(|session| {
            super::change_draft::resolve_change_ref(session, &source, reference)
        })?;
        Ok(serde_json::json!({"revision":revision,"commit":commit}))
    })
    .await
}

pub(super) async fn admit_prepared_draft(
    app: &tauri::AppHandle,
    project: ProjectId,
    activation: u64,
    id: String,
    prepared: PreparedDraftCandidate,
) -> Result<Option<AdmittedOperation>, ErrorInput> {
    let basis = resolve_candidate_basis(app, project.clone(), &prepared).await?;
    let write_project = project.clone();
    command_owner(app, "Prepared Draft admission", move |state| {
        state
            .change
            .authority
            .write_owned(&write_project, |repository| {
                super::worker::admit_automatic(
                    &state.orchestration_drivers,
                    &write_project,
                    activation,
                    || {
                        repository
                            .orchestration()
                            .admit_next_prepared_with_basis(&write_project, &id, &prepared, basis)
                            .map_err(ErrorInput::from)
                    },
                )
            })
    })
    .await
}
