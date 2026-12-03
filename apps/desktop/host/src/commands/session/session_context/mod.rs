pub(super) use super::session_context_materials::agent_runtime_context_with_specs;
use super::*;
use sdable_core::error::ErrorInput;
use std::time::{SystemTime, UNIX_EPOCH};

pub(super) fn runtime_event_id(prefix: &str) -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_nanos());
    format!("{prefix}-{nanos}")
}

#[derive(Clone, Copy)]
enum SessionAccess<'a> {
    Business,
    Recovery(
        &'a ProjectId,
        &'a Arc<crate::control_plane::project_handle::ProjectLifecycle>,
    ),
}

impl SessionAccess<'_> {
    fn read_store(
        self,
        sessions: &agent_runtime::SessionController,
        id: &sdable_core::session::SessionId,
    ) -> Result<sdable_core::session::SessionStore, ErrorInput> {
        let scope = sdable_core::session::SessionReadScope::Session(id.clone());
        match self {
            Self::Business => sessions.read_session(id),
            Self::Recovery(project, lifecycle) => {
                sessions.read_recovery(project, &scope, lifecycle)
            }
        }
    }
    fn with_store<T>(
        self,
        sessions: &agent_runtime::SessionController,
        id: &sdable_core::session::SessionId,
        write: impl FnOnce(&mut agent_runtime::SessionStoreGuard) -> Result<T, ErrorInput>,
    ) -> Result<T, ErrorInput> {
        let scope = sdable_core::session::SessionReadScope::Session(id.clone());
        match self {
            Self::Business => sessions.with_session_owned(id, write),
            Self::Recovery(project, lifecycle) => {
                sessions.with_scope_recovery_owned(project, &scope, lifecycle, write)
            }
        }
    }
}

fn record_connection_with_access(
    controller: &agent_runtime::SessionController,
    session_id: &sdable_core::session::SessionId,
    status: sdable_core::session::SessionStatus,
    error: Option<String>,
    event_prefix: &str,
    access: SessionAccess<'_>,
) -> Result<(sdable_core::session::AgentSession, bool), ErrorInput> {
    access.with_store(controller, session_id, |sessions| {
        let current = sessions
            .session(session_id)
            .ok_or_else(|| "Agent session disappeared")?;
        let preserved_child_failure = status == sdable_core::session::SessionStatus::Disconnected
            && sessions.has_child_start_failure(session_id);
        if connection_observation_unchanged(&current, status, &error, preserved_child_failure) {
            return Ok((current, false));
        }
        let mut next = sessions.clone();
        let observed = next
            .record_connection(
                session_id,
                runtime_event_id(event_prefix),
                current.revision,
                status,
                error,
            )
            .map_err(ErrorInput::source)?;
        sessions.persist(next)?;
        Ok((observed, true))
    })
}

fn inactive_root_family(
    state: &RegistryState,
    session_id: &str,
) -> Result<Vec<String>, ErrorInput> {
    let id = sdable_core::session::SessionId::from(session_id.to_owned());
    let ids = {
        let sessions = state.sessions.read_family(&id)?;
        let session = sessions.session(&id).ok_or("Session is unavailable")?;
        if session.parent_session_id.is_some() {
            return Err("Subagent history is managed through its parent conversation".into());
        }
        let mut ids = sessions
            .children_of(&id)
            .into_iter()
            .map(|child| child.id.as_str().to_string())
            .collect::<Vec<_>>();
        ids.push(session_id.to_owned());
        ids
    };
    if ids.iter().any(|id| state.sessions.has_active_turn(id)) {
        return Err(
            "Stop the conversation and its active subagents before archiving or deleting it".into(),
        );
    }
    Ok(ids)
}

#[tauri::command(root = "crate")]
pub fn archive_agent_session(
    state: State<'_, RegistryState>,
    session_id: String,
    command_id: String,
    expected_revision: u64,
) -> Result<sdable_core::session::AgentSession, crate::response::CommandError> {
    crate::command_error_scope!("archive_agent_session", {
        let runtime_session_ids = inactive_root_family(&state, &session_id)?;
        let session_id = sdable_core::session::SessionId::from(session_id);
        ensure_registered_session(&state, &session_id)?;
        let session = state.sessions.with_family_owned(&session_id, |sessions| {
            let mut next = sessions.clone();
            let session = next
                .archive_session(&session_id, command_id, expected_revision)
                .map_err(ErrorInput::source)?;
            sessions.persist(next)?;
            Ok(session)
        })?;
        for id in runtime_session_ids {
            state.sessions.drop_session(&id);
        }
        emit_domain_projection_invalidation(
            &state,
            sdable_core::action::ActionDomain::Session,
            session.project_id.clone(),
            Some(session_id.as_str().to_owned()),
        );
        Ok(session)
    })
}

#[tauri::command(root = "crate")]
pub fn delete_agent_session(
    state: State<'_, RegistryState>,
    session_id: String,
    expected_revision: u64,
    command_id: String,
) -> Result<(), crate::response::CommandError> {
    crate::command_error_scope!("delete_agent_session", {
        let runtime_session_ids = inactive_root_family(&state, &session_id)?;
        let session_id = sdable_core::session::SessionId::from(session_id);
        ensure_registered_session(&state, &session_id)?;
        let project = state.sessions.with_family_owned(&session_id, |sessions| {
            let mut next = sessions.clone();
            next.delete_session(&session_id, command_id, expected_revision)
                .map_err(ErrorInput::source)?;
            sessions.persist(next)?;
            Ok(sessions.project_id().clone())
        })?;
        for id in runtime_session_ids {
            state.sessions.drop_session(&id);
        }
        emit_domain_projection_invalidation(
            &state,
            sdable_core::action::ActionDomain::Session,
            project,
            Some(session_id.as_str().to_owned()),
        );
        Ok(())
    })
}

pub(super) fn project_sessions(
    state: &RegistryState,
    project_id: &ProjectId,
) -> Result<Vec<sdable_core::session::AgentSession>, ErrorInput> {
    project_sessions_with_recovery(state, project_id, None)
}
pub(super) fn project_sessions_with_recovery(
    state: &RegistryState,
    project_id: &ProjectId,
    recovery: Option<&Arc<crate::control_plane::project_handle::ProjectLifecycle>>,
) -> Result<Vec<sdable_core::session::AgentSession>, ErrorInput> {
    let scope = sdable_core::session::SessionReadScope::Index;
    match recovery {
        Some(lifecycle) => state.sessions.read_recovery(project_id, &scope, lifecycle),
        None => state.sessions.read_scope(project_id, &scope),
    }
    .map(|sessions| sessions.sessions_for_project(project_id))
}

pub(super) async fn wait_for_project_agent_turns_with_recovery(
    state: &RegistryState,
    project_id: &ProjectId,
    recovery: Option<&Arc<crate::control_plane::project_handle::ProjectLifecycle>>,
) -> Result<(), ErrorInput> {
    super::plan_generation::signal_project_materials(state, project_id, recovery)?;
    state
        .sessions
        .wait_for_project_turn_releases(project_id)
        .await;
    let settle_app = state.app_handle.clone();
    let settle_project = project_id.clone();
    let settle_recovery = recovery.cloned();
    control_plane::blocking::run("Stop project Turn reconciliation", move || {
        let state = settle_app.state::<RegistryState>();
        super::plan_generation::recover_project(&state, &settle_project, settle_recovery.as_ref())?;
        for session in state
            .sessions
            .project_stop_sessions_with_recovery(&settle_project, settle_recovery.as_ref())?
        {
            state.sessions.reconcile_stopped_turn_with_recovery(
                &session.id,
                settle_recovery
                    .as_ref()
                    .map(|lifecycle| (&settle_project, lifecycle)),
            )?;
        }
        Ok(())
    })
    .await?;
    Ok(())
}

pub(super) fn release_project_agent_transports(
    state: &RegistryState,
    sessions: &[sdable_core::session::AgentSession],
) -> Result<Vec<String>, ErrorInput> {
    release_project_agent_transports_with_recovery(state, sessions, None)
}
pub(super) fn release_project_agent_transports_with_recovery(
    state: &RegistryState,
    sessions: &[sdable_core::session::AgentSession],
    recovery: Option<&Arc<crate::control_plane::project_handle::ProjectLifecycle>>,
) -> Result<Vec<String>, ErrorInput> {
    let mut released = Vec::new();
    for session in sessions {
        state.sessions.stop_session_runtime(session.id.as_str())?;
        settle_closed_session_transport_with_recovery(
            state,
            &session.id,
            recovery.map_or(SessionAccess::Business, |lifecycle| {
                SessionAccess::Recovery(&session.project_id, lifecycle)
            }),
        )?;
        released.push(session.id.as_str().to_string());
    }
    Ok(released)
}

pub(super) fn settle_closed_session_transport(
    state: &RegistryState,
    id: &sdable_core::session::SessionId,
) -> Result<(), ErrorInput> {
    settle_closed_session_transport_with_recovery(state, id, SessionAccess::Business)
}

fn settle_closed_session_transport_with_recovery(
    state: &RegistryState,
    id: &sdable_core::session::SessionId,
    access: SessionAccess<'_>,
) -> Result<(), ErrorInput> {
    if let Some(project) = settle_closed_session_with_access(&state.sessions, id, access)? {
        emit_session_projection_invalidation(state, &project);
    }
    Ok(())
}

fn settle_closed_session_with_access(
    controller: &agent_runtime::SessionController,
    id: &sdable_core::session::SessionId,
    access: SessionAccess<'_>,
) -> Result<Option<ProjectId>, ErrorInput> {
    let current = access
        .read_store(controller, id)?
        .session(id)
        .ok_or_else(|| "Session disappeared during transport cleanup")?;
    if current.status == sdable_core::session::SessionStatus::Archived {
        return Ok(None);
    }
    let (observed, changed) = record_connection_with_access(
        controller,
        id,
        sdable_core::session::SessionStatus::Disconnected,
        None,
        "session-transport-stopped",
        access,
    )?;
    Ok(changed.then_some(observed.project_id))
}

#[tauri::command(root = "crate")]
pub fn read_agent_message_parts(
    state: State<'_, RegistryState>,
    session_id: String,
    event_id: String,
    before_index: Option<usize>,
    limit: Option<usize>,
) -> Result<crate::AgentPartPage, crate::response::CommandError> {
    crate::command_error_scope!("read_agent_message_parts", {
        let session_id = sdable_core::session::SessionId::from(session_id);
        ensure_registered_session(&state, &session_id)?;
        state.sessions.history_part_page(
            session_id.as_str(),
            &event_id,
            before_index,
            limit.unwrap_or(64),
        )
    })
}

#[tauri::command(root = "crate")]
pub fn read_agent_content(
    state: State<'_, RegistryState>,
    session_id: String,
    event_id: String,
    part_id: Option<String>,
    field: crate::AgentContentField,
    index: Option<usize>,
    offset: usize,
    max_bytes: usize,
) -> Result<crate::AgentContentRange, crate::response::CommandError> {
    crate::command_error_scope!("read_agent_content", {
        let session_id = sdable_core::session::SessionId::from(session_id);
        ensure_registered_session(&state, &session_id)?;
        state.sessions.history_content_range(
            session_id.as_str(),
            &event_id,
            part_id.as_deref(),
            field,
            index,
            offset,
            max_bytes,
        )
    })
}

fn read_agent_turns(
    sessions: &agent_runtime::SessionController,
    session_id: &sdable_core::session::SessionId,
) -> Result<Vec<sdable_core::session::AgentTurn>, ErrorInput> {
    sessions
        .read_session(session_id)
        .map(|store| store.turns_for_session(session_id))
}

#[tauri::command(root = "crate")]
pub fn list_agent_turns(
    state: State<'_, RegistryState>,
    session_id: String,
) -> Result<Vec<sdable_core::session::AgentTurn>, crate::response::CommandError> {
    crate::command_error_scope!("list_agent_turns", {
        let session_id = sdable_core::session::SessionId::from(session_id);
        ensure_registered_session(&state, &session_id)?;
        read_agent_turns(&state.sessions, &session_id)
    })
}

#[tauri::command(root = "crate")]
pub fn mark_agent_session_read(
    state: State<'_, RegistryState>,
    session_id: String,
    command_id: String,
    expected_revision: u64,
    read_through_sequence: Option<u64>,
) -> Result<sdable_core::session::AgentSession, crate::response::CommandError> {
    crate::command_error_scope!("mark_agent_session_read", {
        let session_id = sdable_core::session::SessionId::from(session_id);
        ensure_registered_session(&state, &session_id)?;
        let read_marker = command_id.clone();
        state
            .sessions
            .with_read_marker_owned(&session_id, &read_marker, |sessions| {
                sessions.mark_read(
                    &session_id,
                    command_id,
                    expected_revision,
                    read_through_sequence,
                )
            })
    })
}

#[cfg(test)]
#[path = "../session_context_read_tests.rs"]
mod read_tests;

fn connection_observation_unchanged(
    current: &sdable_core::session::AgentSession,
    status: sdable_core::session::SessionStatus,
    error: &Option<String>,
    preserved_child_failure: bool,
) -> bool {
    current.status == status && (&current.last_error == error || preserved_child_failure)
}

mod closing_batch;
pub(crate) use closing_batch::settle_closed_sessions;

pub(super) use closing_batch::ClosingBatch;
pub(super) use closing_batch::is_close_unconfirmed;
