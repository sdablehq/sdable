use crate::RegistryState;
use sdable_core::action::{ActionDomain, ProjectionInvalidation};
use serde::Serialize;
use std::sync::atomic::{AtomicU64, Ordering};
use tauri::Emitter;

pub(crate) fn emit_domain_projection_invalidation(
    state: &RegistryState,
    domain: ActionDomain,
    project_id: sdable_core::ProjectId,
    resource_id: Option<String>,
) -> u64 {
    if domain == ActionDomain::Change {
        crate::commands::work_round::observation::wake(
            state,
            &project_id,
            resource_id
                .clone()
                .map(sdable_core::authority::ChangeId::from),
        );
    }
    if matches!(domain, ActionDomain::Change | ActionDomain::Acceptance) {
        if let Some(id) = resource_id.as_ref() {
            crate::commands::orchestration::wake_change(
                state, &project_id, &sdable_core::authority::ChangeId::from(id.clone()),
            );
        } else {
            crate::commands::orchestration::wake(state, &project_id);
        }
    }
    emit_projection(
        &state.app_handle,
        &state.projection_invalidation_revision,
        domain,
        project_id,
        resource_id,
        false,
        None,
        None,
        None,
    )
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct ScopedProjectionInvalidation {
    #[serde(flatten)]
    projection: ProjectionInvalidation,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    coordinator_only: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    workflow_control: Option<sdable_core::work_round::WorkflowControl>,
    #[serde(skip_serializing_if = "Option::is_none")]
    work_round_summary: Option<WorkRoundSummaryUpdate>,
    #[serde(skip_serializing_if = "Option::is_none")]
    work_round_history: Option<WorkRoundHistoryUpdate>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct WorkRoundHistoryUpdate {
    round_ids: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    bound_session_id: Option<sdable_core::session::SessionId>,
}

#[derive(Clone, Serialize)]
#[serde(untagged)]
enum WorkRoundSummaryUpdate {
    Snapshot {
        summary: Option<sdable_core::work_round::WorkRoundListSummary>,
    },
    Activity {
        scope: sdable_core::work_round::WorkRoundActivityScope,
        status: sdable_core::work_round::WorkRoundCardStatus,
    },
}

fn emit_projection<R: tauri::Runtime>(
    app: &tauri::AppHandle<R>,
    counter: &AtomicU64,
    domain: ActionDomain,
    project_id: sdable_core::ProjectId,
    resource_id: Option<String>,
    coordinator_only: bool,
    workflow_control: Option<sdable_core::work_round::WorkflowControl>,
    work_round_summary: Option<WorkRoundSummaryUpdate>,
    work_round_history: Option<WorkRoundHistoryUpdate>,
) -> u64 {
    let revision = counter.fetch_add(1, Ordering::SeqCst) + 1;
    let _ = app.emit(
        "sdable-projection-invalidated",
        ScopedProjectionInvalidation {
            projection: ProjectionInvalidation {
                domain,
                project_id,
                resource_id,
                revision,
            },
            coordinator_only,
            workflow_control,
            work_round_summary,
            work_round_history,
        },
    );
    revision
}

pub(crate) fn emit_work_round_summary(
    state: &RegistryState,
    project: &sdable_core::ProjectId,
    change: &sdable_core::authority::ChangeId,
    summary: Option<Option<sdable_core::work_round::WorkRoundListSummary>>,
) {
    crate::commands::orchestration::wake_change(state, project, change);
    emit_projection(
        &state.app_handle,
        &state.projection_invalidation_revision,
        ActionDomain::Change,
        project.clone(),
        Some(change.as_str().to_owned()),
        true,
        None,
        summary.map(|summary| WorkRoundSummaryUpdate::Snapshot { summary }),
        None,
    );
}

pub(crate) fn emit_work_round_activity(
    state: &RegistryState,
    project: &sdable_core::ProjectId,
    change: &sdable_core::authority::ChangeId,
    scope: sdable_core::work_round::WorkRoundActivityScope,
    status: sdable_core::work_round::WorkRoundCardStatus,
) {
    crate::commands::orchestration::wake_change(state, project, change);
    emit_projection(
        &state.app_handle,
        &state.projection_invalidation_revision,
        ActionDomain::Change,
        project.clone(),
        Some(change.as_str().to_owned()),
        true,
        None,
        Some(WorkRoundSummaryUpdate::Activity { scope, status }),
        None,
    );
}

pub(crate) fn emit_work_round_history(
    state: &RegistryState,
    project: &sdable_core::ProjectId,
    change: &sdable_core::authority::ChangeId,
    round_ids: &[String],
    bound_session_id: Option<&sdable_core::session::SessionId>,
) {
    emit_projection(
        &state.app_handle,
        &state.projection_invalidation_revision,
        ActionDomain::Change,
        project.clone(),
        Some(change.as_str().to_owned()),
        true,
        None,
        None,
        Some(WorkRoundHistoryUpdate { round_ids: round_ids.to_vec(), bound_session_id: bound_session_id.cloned() }),
    );
}

pub(crate) fn emit_work_round_control(
    state: &RegistryState,
    project: &sdable_core::ProjectId,
    control: &sdable_core::work_round::WorkflowControl,
) {
    crate::commands::orchestration::wake_change(state, project, &control.change_id);
    emit_projection(
        &state.app_handle,
        &state.projection_invalidation_revision,
        ActionDomain::Change,
        project.clone(),
        Some(control.change_id.as_str().to_owned()),
        true,
        Some(control.clone()),
        None,
        None,
    );
}

pub(crate) fn emit_session_subject_projection_invalidation<R: tauri::Runtime>(
    app: &tauri::AppHandle<R>,
    counter: &AtomicU64,
    session: &sdable_core::session::AgentSession,
) {
    emit_projection(
        app,
        counter,
        ActionDomain::Session,
        session.project_id.clone(),
        Some(session.id.as_str().to_owned()),
        false,
        None,
        None,
        None,
    );
}

#[cfg(test)]
mod tests;
