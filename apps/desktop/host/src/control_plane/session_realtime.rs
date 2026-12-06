use crate::RegistryState;
use serde::Serialize;
use std::collections::BTreeMap;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::Emitter;

pub(crate) const SESSION_REALTIME_EVENT: &str = "sdable-session-realtime";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum SessionRealtimeKind {
    Queue,
    Interaction,
    Permission,
    Steering,
    Connection,
    Definition,
    Activity,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum DefinitionMaterialCause {
    PlanPreparation,
    PlanGeneration,
    ProjectPlanChanged,
    ProjectPlanBound,
    RevisionRegistration,
    RevisionProjection,
    SaveAdmission,
    SaveResult,
    Materialization,
}

#[derive(Debug, Clone, Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DefinitionMaterialPublication {
    pub session_revision: u64,
    pub change_revision: u64,
    pub cause: DefinitionMaterialCause,
    pub material_ref: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub plan_version_sequence: Option<i64>,
}

#[derive(Debug, Clone, Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SessionRealtimeEvent {
    pub epoch: String,
    pub sequence: u64,
    pub kind: SessionRealtimeKind,
    pub project_id: String,
    pub session_id: Option<String>,
    pub change_id: Option<String>,
    pub entity_id: Option<String>,
    pub payload: serde_json::Value,
}

pub(crate) struct SessionRealtime {
    epoch: String,
    sequences: Mutex<BTreeMap<sdable_core::ProjectId, u64>>,
    definition_revisions: Mutex<BTreeMap<String, u64>>,
}

impl Default for SessionRealtime {
    fn default() -> Self {
        let epoch = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|elapsed| elapsed.as_nanos())
            .unwrap_or_default();
        Self {
            epoch: format!("{epoch:x}"),
            sequences: Mutex::new(BTreeMap::new()),
            definition_revisions: Mutex::new(BTreeMap::new()),
        }
    }
}

fn definition_scope_key(scope: &str, id: &str) -> String {
    format!("{scope}:{id}")
}

impl SessionRealtime {
    pub(crate) fn marker(&self, project: &sdable_core::ProjectId) -> (String, u64) {
        let sequence = self
            .sequences
            .lock()
            .ok()
            .and_then(|sequences| sequences.get(project).copied())
            .unwrap_or(0);
        (self.epoch.clone(), sequence)
    }

    fn epoch(&self) -> &str {
        &self.epoch
    }

    fn next(&self, project: &sdable_core::ProjectId) -> u64 {
        let mut sequences = match self.sequences.lock() {
            Ok(sequences) => sequences,
            Err(poisoned) => poisoned.into_inner(),
        };
        let sequence = sequences.entry(project.clone()).or_insert(0);
        *sequence += 1;
        *sequence
    }

    fn definition_revision(&self, key: &str) -> u64 {
        self.definition_revisions
            .lock()
            .ok()
            .and_then(|revisions| revisions.get(key).copied())
            .unwrap_or(0)
    }

    pub(crate) fn definition_marker(
        &self,
        project: &sdable_core::ProjectId,
        session_id: Option<&sdable_core::session::SessionId>,
        change_id: Option<&sdable_core::authority::ChangeId>,
    ) -> (u64, u64) {
        let session = session_id
            .map(|id| {
                self.definition_revision(&format!(
                    "{}\u{0}{}",
                    project.as_str(),
                    definition_scope_key("session", id.as_str())
                ))
            })
            .unwrap_or(0);
        let change = change_id
            .map(|id| {
                self.definition_revision(&format!(
                    "{}\u{0}{}",
                    project.as_str(),
                    definition_scope_key("change", id.as_str())
                ))
            })
            .unwrap_or(0);
        (session, change)
    }

    fn next_definition(
        &self,
        project: &sdable_core::ProjectId,
        session_id: Option<&sdable_core::session::SessionId>,
        change_id: Option<&sdable_core::authority::ChangeId>,
    ) -> (u64, u64) {
        let mut revisions = match self.definition_revisions.lock() {
            Ok(revisions) => revisions,
            Err(poisoned) => poisoned.into_inner(),
        };
        let mut advance = |scope: &str, id: &str| {
            let key = format!(
                "{}\u{0}{}",
                project.as_str(),
                definition_scope_key(scope, id)
            );
            let revision = revisions.entry(key).or_insert(0);
            *revision += 1;
            *revision
        };
        let session = session_id
            .map(|id| advance("session", id.as_str()))
            .unwrap_or(0);
        let change = change_id
            .map(|id| advance("change", id.as_str()))
            .unwrap_or(0);
        (session, change)
    }
}

pub(crate) fn publish_definition_material(
    state: &RegistryState,
    session: &sdable_core::session::AgentSession,
    cause: DefinitionMaterialCause,
    material_ref: Option<String>,
) {
    let (session_revision, change_revision) = state.session_realtime.next_definition(
        &session.project_id,
        Some(&session.id),
        session.change_id(),
    );
    let payload = serde_json::to_value(DefinitionMaterialPublication {
        session_revision,
        change_revision,
        cause,
        material_ref: material_ref.clone(),
        plan_version_sequence: None,
    })
    .unwrap_or(serde_json::Value::Null);
    emit(
        &state.app_handle,
        &state.session_realtime,
        SessionRealtimeKind::Definition,
        &session.project_id,
        Some(&session.id),
        session.change_id(),
        material_ref,
        payload,
    );
}

pub(crate) fn publish_plan_generation(
    state: &RegistryState,
    session: &sdable_core::session::AgentSession,
    cause: DefinitionMaterialCause,
) {
    publish_session_plan_generation(
        &state.app_handle,
        &state.session_realtime,
        &session.project_id,
        &session.id,
        cause,
    );
}

pub(crate) fn publish_session_plan_generation<R: tauri::Runtime>(
    app: &tauri::AppHandle<R>,
    realtime: &SessionRealtime,
    project: &sdable_core::ProjectId,
    session: &sdable_core::session::SessionId,
    cause: DefinitionMaterialCause,
) {
    let (session_revision, _) = realtime.next_definition(project, Some(session), None);
    let payload = serde_json::to_value(DefinitionMaterialPublication {
        session_revision,
        change_revision: 0,
        cause,
        material_ref: None,
        plan_version_sequence: None,
    })
    .unwrap_or(serde_json::Value::Null);
    emit(
        app,
        realtime,
        SessionRealtimeKind::Definition,
        project,
        Some(session),
        None,
        None,
        payload,
    );
}

pub(crate) fn publish_project_plan_view(
    state: &RegistryState,
    project: &sdable_core::ProjectId,
    session: &sdable_core::session::SessionId,
    plan: &str,
    plan_version_sequence: Option<i64>,
) {
    let (session_revision, change_revision) =
        state
            .session_realtime
            .next_definition(project, Some(session), None);
    let material_ref = Some(plan.to_owned());
    let cause = if plan_version_sequence.is_some() {
        DefinitionMaterialCause::ProjectPlanBound
    } else {
        DefinitionMaterialCause::ProjectPlanChanged
    };
    let payload = serde_json::to_value(DefinitionMaterialPublication {
        session_revision,
        change_revision,
        cause,
        material_ref: material_ref.clone(),
        plan_version_sequence,
    })
    .unwrap_or(serde_json::Value::Null);
    emit(
        &state.app_handle,
        &state.session_realtime,
        SessionRealtimeKind::Definition,
        project,
        Some(session),
        None,
        material_ref,
        payload,
    );
}

pub(crate) fn publish_project_plan_workflow_changed(
    state: &RegistryState,
    project: &sdable_core::ProjectId,
    session: &sdable_core::session::SessionId,
) {
    let (session_revision, change_revision) =
        state
            .session_realtime
            .next_definition(project, Some(session), None);
    let payload = serde_json::to_value(DefinitionMaterialPublication {
        session_revision,
        change_revision,
        cause: DefinitionMaterialCause::ProjectPlanChanged,
        material_ref: None,
        plan_version_sequence: None,
    })
    .unwrap_or(serde_json::Value::Null);
    emit(
        &state.app_handle,
        &state.session_realtime,
        SessionRealtimeKind::Definition,
        project,
        Some(session),
        None,
        None,
        payload,
    );
}

pub(crate) fn publish_change_definition_material(
    state: &RegistryState,
    project: &sdable_core::ProjectId,
    change: &sdable_core::authority::ChangeId,
    cause: DefinitionMaterialCause,
    material_ref: Option<String>,
) {
    let (_, change_revision) = state
        .session_realtime
        .next_definition(project, None, Some(change));
    let payload = serde_json::to_value(DefinitionMaterialPublication {
        session_revision: 0,
        change_revision,
        cause,
        material_ref: material_ref.clone(),
        plan_version_sequence: None,
    })
    .unwrap_or(serde_json::Value::Null);
    emit(
        &state.app_handle,
        &state.session_realtime,
        SessionRealtimeKind::Definition,
        project,
        None,
        Some(change),
        material_ref,
        payload,
    );
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn emit<R: tauri::Runtime>(
    app: &tauri::AppHandle<R>,
    realtime: &SessionRealtime,
    kind: SessionRealtimeKind,
    project_id: &sdable_core::ProjectId,
    session_id: Option<&sdable_core::session::SessionId>,
    change_id: Option<&sdable_core::authority::ChangeId>,
    entity_id: Option<String>,
    payload: serde_json::Value,
) {
    let sequence = realtime.next(project_id);
    let event = SessionRealtimeEvent {
        epoch: realtime.epoch().to_owned(),
        sequence,
        kind,
        project_id: project_id.as_str().to_owned(),
        session_id: session_id.map(|id| id.as_str().to_owned()),
        change_id: change_id.map(|id| id.as_str().to_owned()),
        entity_id,
        payload,
    };
    let _ = app.emit(SESSION_REALTIME_EVENT, event);
}

pub(crate) fn entry_session(
    session: &sdable_core::session::AgentSession,
) -> &sdable_core::session::SessionId {
    session.parent_session_id.as_ref().unwrap_or(&session.id)
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SessionActivityRow {
    pub session_id: sdable_core::session::SessionId,
    pub active: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum SessionStateChangeKind {
    Interaction,
    Permission,
    Queue,
    Steering,
    ProjectPlan { plan_id: String },
    Activity { sessions: Vec<SessionActivityRow> },
}

#[derive(Debug, Clone)]
pub(crate) struct SessionStateChange {
    pub project_id: sdable_core::ProjectId,
    pub entry_session_id: sdable_core::session::SessionId,
    pub change_id: Option<sdable_core::authority::ChangeId>,
    pub kind: SessionStateChangeKind,
    pub interaction: Option<crate::agent_runtime::InteractionRequest>,
}

impl SessionStateChange {
    pub(crate) fn project_plan(owner: &sdable_core::session::AgentSession, plan_id: &str) -> Self {
        Self {
            project_id: owner.project_id.clone(),
            entry_session_id: owner.id.clone(),
            change_id: None,
            kind: SessionStateChangeKind::ProjectPlan {
                plan_id: plan_id.to_owned(),
            },
            interaction: None,
        }
    }
    pub(crate) fn interaction(
        project_id: sdable_core::ProjectId,
        entry_session_id: sdable_core::session::SessionId,
        change_id: Option<sdable_core::authority::ChangeId>,
        interaction: crate::agent_runtime::InteractionRequest,
    ) -> Self {
        Self {
            project_id,
            entry_session_id,
            change_id,
            kind: SessionStateChangeKind::Interaction,
            interaction: Some(interaction),
        }
    }

    pub(crate) fn queue(
        project_id: sdable_core::ProjectId,
        session_id: sdable_core::session::SessionId,
        change_id: Option<sdable_core::authority::ChangeId>,
    ) -> Self {
        Self {
            project_id,
            entry_session_id: session_id,
            change_id,
            kind: SessionStateChangeKind::Queue,
            interaction: None,
        }
    }

    pub(crate) fn steering(
        project_id: sdable_core::ProjectId,
        session_id: sdable_core::session::SessionId,
        change_id: Option<sdable_core::authority::ChangeId>,
    ) -> Self {
        Self {
            kind: SessionStateChangeKind::Steering,
            ..Self::queue(project_id, session_id, change_id)
        }
    }

    pub(crate) fn permission(
        project_id: sdable_core::ProjectId,
        entry_session_id: sdable_core::session::SessionId,
        change_id: Option<sdable_core::authority::ChangeId>,
    ) -> Self {
        Self {
            project_id,
            entry_session_id,
            change_id,
            kind: SessionStateChangeKind::Permission,
            interaction: None,
        }
    }

    pub(crate) fn activity(
        project_id: sdable_core::ProjectId,
        sessions: Vec<SessionActivityRow>,
    ) -> Option<Self> {
        let entry_session_id = sessions.first()?.session_id.clone();
        Some(Self {
            project_id,
            entry_session_id,
            change_id: None,
            kind: SessionStateChangeKind::Activity { sessions },
            interaction: None,
        })
    }
}

#[cfg(test)]
mod tests;

fn record_publication_error(scope: &'static str, error: sdable_core::error::ErrorInput) {
    let mut failure = sdable_core::error::ErrorScope::named(scope).capture(error);
    crate::runtime_log::host_diagnostics::record(&mut failure);
}

pub(crate) fn publish_state_change(state: &RegistryState, change: SessionStateChange) {
    if let SessionStateChangeKind::ProjectPlan { plan_id } = &change.kind {
        publish_project_plan_view(
            state,
            &change.project_id,
            &change.entry_session_id,
            plan_id,
            None,
        );
        return;
    }
    if change.kind == SessionStateChangeKind::Queue {
        if let Err(error) = crate::commands::session_message_queue::publish_queue_for_session(
            state,
            &change.project_id,
            &change.entry_session_id,
            change.change_id.as_ref(),
        ) {
            record_publication_error("list_session_messages", error);
        }
        return;
    }
    if let SessionStateChangeKind::Activity { sessions } = &change.kind {
        let payload = match serde_json::to_value(sessions) {
            Ok(payload) => payload,
            Err(error) => {
                record_publication_error(
                    "session_activity",
                    sdable_core::error::ErrorInput::from(error),
                );
                return;
            }
        };
        emit(
            &state.app_handle,
            &state.session_realtime,
            SessionRealtimeKind::Activity,
            &change.project_id,
            Some(&change.entry_session_id),
            None,
            None,
            payload,
        );
        return;
    }
    let (kind, payload, entity_id) = match change.kind {
        SessionStateChangeKind::Queue
        | SessionStateChangeKind::ProjectPlan { .. }
        | SessionStateChangeKind::Activity { .. } => return,
        SessionStateChangeKind::Steering => {
            let id = &change.entry_session_id;
            let result = state.sessions.steering_projection(id).and_then(|steering| {
                serde_json::to_value(steering).map_err(sdable_core::error::ErrorInput::from)
            });
            match result {
                Ok(payload) => (
                    SessionRealtimeKind::Steering,
                    payload,
                    Some(id.as_str().to_owned()),
                ),
                Err(error) => {
                    record_publication_error("list_session_messages", error);
                    return;
                }
            }
        }
        SessionStateChangeKind::Interaction => {
            let entity_id = change
                .interaction
                .as_ref()
                .map(|request| request.request_id.clone());
            let payload = change
                .interaction
                .as_ref()
                .and_then(|request| serde_json::to_value(request).ok())
                .unwrap_or(serde_json::Value::Null);
            (SessionRealtimeKind::Interaction, payload, entity_id)
        }
        SessionStateChangeKind::Permission => {
            let attention = match state.sessions.permission_attention() {
                Ok(attention) => attention,
                Err(error) => {
                    record_publication_error("get_agent_permission_attention", error);
                    return;
                }
            };
            let attention = attention
                .into_iter()
                .filter(|item| item.project_id == change.project_id.as_str())
                .collect::<Vec<_>>();
            (
                SessionRealtimeKind::Permission,
                serde_json::to_value(attention).unwrap_or(serde_json::Value::Null),
                None,
            )
        }
    };
    emit(
        &state.app_handle,
        &state.session_realtime,
        kind,
        &change.project_id,
        Some(&change.entry_session_id),
        change.change_id.as_ref(),
        entity_id,
        payload,
    );
}
