use super::session_message_queue::QueueView;
use super::*;
use crate::control_plane::session_realtime::{SessionActivityRow, SessionRealtimeKind, emit};
use sdable_core::authority::ChangeId;
use sdable_core::error::ErrorInput;
use sdable_core::session::{SessionId, SessionReadScope};
use std::collections::{BTreeMap, BTreeSet};

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QueueSnapshot {
    session_id: String,
    queue: QueueView,
    steering: crate::agent_runtime::SteeringAvailability,
    retry_turn_id: Option<sdable_core::session::TurnId>,
}

impl QueueSnapshot {
    fn from_projection(
        session_id: String,
        projection: super::session_message_queue::SessionQueueProjection,
    ) -> Self {
        Self {
            session_id,
            queue: projection.queue,
            steering: projection.steering,
            retry_turn_id: projection.retry_turn_id,
        }
    }
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DefinitionSnapshotMarker {
    session_revision: u64,
    change_revision: u64,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionRealtimeSnapshot {
    epoch: String,
    sequence: u64,
    session_id: Option<String>,
    change_id: Option<String>,
    queues: Vec<QueueSnapshot>,
    interactions: Vec<crate::agent_runtime::InteractionRequest>,
    permission_attention: Vec<crate::agent_runtime::PermissionAttention>,
    connection_states: BTreeMap<String, super::agent_connection_projection::AgentConnectionState>,
    definition: DefinitionSnapshotMarker,
    activity: Vec<SessionActivityRow>,
}

fn connection_states(
    state: &RegistryState,
    adapters: BTreeSet<String>,
) -> BTreeMap<String, super::agent_connection_projection::AgentConnectionState> {
    adapters
        .into_iter()
        .filter(|adapter| !adapter.is_empty())
        .map(|adapter| {
            let attempt = state.sessions.connection_attempt_state(&adapter);
            let connection = super::agent_connection_projection::project_agent_connection_state(
                state.sessions.is_connected(&adapter),
                attempt.as_ref(),
            );
            (adapter, connection)
        })
        .collect()
}

fn change_scope_adapters(
    sessions: &agent_runtime::SessionController,
    project: &ProjectId,
    change: &ChangeId,
) -> Result<BTreeSet<String>, ErrorInput> {
    let store = sessions.read_scope(
        project,
        &sdable_core::session::SessionReadScope::Change(change.clone()),
    )?;
    Ok(store
        .sessions_for_project(project)
        .into_iter()
        .filter(|session| session.change_id() == Some(change))
        .map(|session| session.adapter)
        .collect())
}

fn snapshot(
    state: &RegistryState,
    project_id: String,
    session_id: Option<String>,
    change_id: Option<String>,
    session_ids: Option<Vec<String>>,
) -> Result<SessionRealtimeSnapshot, ErrorInput> {
    let project = ProjectId::from(project_id);
    let (epoch, sequence) = state.session_realtime.marker(&project);
    let definition_session = session_id.as_ref().map(|id| SessionId::from(id.clone()));
    let definition_change = change_id.as_ref().map(|id| ChangeId::from(id.clone()));
    let (session_definition, change_definition) = state.session_realtime.definition_marker(
        &project,
        definition_session.as_ref(),
        definition_change.as_ref(),
    );
    let activity_requested = session_ids.is_some();
    let mut activity = session_ids
        .map(|ids| {
            let ids = ids.into_iter().map(SessionId::from).collect::<Vec<_>>();
            let store = state
                .sessions
                .read_scope(&project, &SessionReadScope::Activity(ids))?;
            Ok::<_, ErrorInput>(
                store
                    .session_activity_values()
                    .into_iter()
                    .map(|(session_id, active)| SessionActivityRow { session_id, active })
                    .collect::<Vec<_>>(),
            )
        })
        .transpose()?
        .unwrap_or_default();
    let mut queues = Vec::new();
    let mut interactions = Vec::new();
    let mut adapters = BTreeSet::new();
    match (session_id.as_deref(), change_id.as_deref()) {
        (Some(session), None) => {
            let id = SessionId::from(session.to_owned());
            let queue = super::session_message_queue::queue_projection(state, &id)?;
            queues.push(QueueSnapshot::from_projection(session.to_owned(), queue));
            let store = state.sessions.read_family(&id)?;
            let entry = store
                .session(&id)
                .map(|owner| owner.parent_session_id.clone().unwrap_or(id.clone()))
                .unwrap_or_else(|| id.clone());
            if let Some(owner) = store.session(&id) {
                adapters.insert(owner.adapter.clone());
                if let Some(parent) = owner.parent_session_id.as_ref() {
                    if let Some(parent) = store.session(parent) {
                        adapters.insert(parent.adapter.clone());
                    }
                }
            }
            if &entry != &id {
                if let Some(parent) = store.session(&entry) {
                    adapters.insert(parent.adapter.clone());
                }
            }
            for child in store.children_of(&entry) {
                adapters.insert(child.adapter.clone());
            }
            if !activity_requested {
                activity = store
                    .session_activity_values()
                    .into_iter()
                    .map(|(session_id, active)| SessionActivityRow { session_id, active })
                    .collect();
            }
            drop(store);
            interactions = state.sessions.interactions_for_family(entry.as_str())?;
            let plans = {
                let database = crate::commands::definition_instructions::project_database_path(
                    state, &project,
                )?;
                sdable_core::session::DefinitionPlanRepository::open(&database, &project)
                    .map_err(ErrorInput::source)?
            };
            super::agent_interaction::enrich_session_definition_proposals(
                &state.sessions,
                &state.change,
                Some(&plans),
                &mut interactions,
            )?;
        }
        (None, Some(change)) => {
            ensure_registered_project(state, &project)?;
            let change = ChangeId::from(change.to_owned());
            interactions = state.sessions.interactions_for_change(&project, &change)?;
            let plans = {
                let database = crate::commands::definition_instructions::project_database_path(
                    state, &project,
                )?;
                sdable_core::session::DefinitionPlanRepository::open(&database, &project)
                    .map_err(ErrorInput::source)?
            };
            super::agent_interaction::enrich_change_definition_proposals(
                &state.sessions,
                &state.change,
                Some(&plans),
                &project,
                &change,
                &mut interactions,
            )?;
            adapters.extend(change_scope_adapters(&state.sessions, &project, &change)?);
        }
        (None, None) if activity_requested => {}
        _ => return Err("A Session or Change scope is required".into()),
    }
    let permission_attention = state
        .sessions
        .permission_attention()?
        .into_iter()
        .filter(|item| item.project_id == project.as_str())
        .collect();
    Ok(SessionRealtimeSnapshot {
        epoch,
        sequence,
        session_id,
        change_id,
        queues,
        interactions,
        permission_attention,
        connection_states: connection_states(state, adapters),
        definition: DefinitionSnapshotMarker {
            session_revision: session_definition,
            change_revision: change_definition,
        },
        activity,
    })
}

#[tauri::command(async, root = "crate")]
pub async fn read_session_realtime_snapshot(
    state: State<'_, RegistryState>,
    project_id: String,
    session_id: Option<String>,
    change_id: Option<String>,
    session_ids: Option<Vec<String>>,
) -> Result<SessionRealtimeSnapshot, crate::response::CommandError> {
    let worker_app = state.app_handle.clone();
    crate::command_error_scope!("read_session_realtime_snapshot", async {
        crate::control_plane::blocking::run("read_session_realtime_snapshot", move || {
            let state = worker_app.state::<RegistryState>();
            snapshot(&state, project_id, session_id, change_id, session_ids)
        })
        .await
    })
}

pub(super) fn publish_connection(state: &RegistryState, adapter: &str) {
    let attempt = state.sessions.connection_attempt_state(adapter);
    let payload = serde_json::json!({
        "adapter": adapter,
        "state": super::agent_connection_projection::project_agent_connection_state(
            state.sessions.is_connected(adapter),
            attempt.as_ref(),
        ),
    });
    let projects = state
        .registry
        .lock()
        .map(|registry| {
            registry
                .projects()
                .iter()
                .map(|project| project.id.clone())
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    for project in &projects {
        emit(
            &state.app_handle,
            &state.session_realtime,
            SessionRealtimeKind::Connection,
            project,
            None,
            None,
            Some(adapter.to_owned()),
            payload.clone(),
        );
    }
    crate::commands::work_round::executor_wait::wake_availability(state, adapter);
    for project in &projects {
        crate::commands::orchestration::wake(state, project);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snapshot_preserves_the_same_retry_fact_as_queue_events() {
        for retry_turn_id in [
            Some(sdable_core::session::TurnId::from("retry".to_owned())),
            None,
        ] {
            let projection = super::super::session_message_queue::SessionQueueProjection {
                queue: sdable_core::session::MessageQueue::default().into(),
                steering: crate::agent_runtime::SteeringAvailability::default(),
                retry_turn_id,
            };
            let event = serde_json::to_value(&projection).unwrap();
            let snapshot =
                serde_json::to_value(QueueSnapshot::from_projection("session".into(), projection))
                    .unwrap();
            let mut observed = snapshot["queue"].clone();
            observed["steering"] = snapshot["steering"].clone();
            observed["retryTurnId"] = snapshot["retryTurnId"].clone();
            assert_eq!(observed, event);
        }
    }
}

#[cfg(test)]
#[path = "session_realtime_read_tests.rs"]
pub(super) mod read_tests;
