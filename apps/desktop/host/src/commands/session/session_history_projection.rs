use super::*;
use sdable_core::error::ErrorInput;

pub(super) async fn page(
    state: &RegistryState,
    session_id: &sdable_core::session::SessionId,
    before_cursor: Option<&str>,
    limit: usize,
    _include_definition_materials: bool,
) -> Result<AgentEventPage, ErrorInput> {
    let app = state.app_handle.clone();
    let session_id = session_id.clone();
    let before_cursor = before_cursor.map(str::to_owned);
    control_plane::blocking::run("session_history_projection", move || {
        project_page(
            &app.state::<RegistryState>(),
            &session_id,
            before_cursor.as_deref(),
            limit,
            _include_definition_materials,
        )
    })
    .await
}

pub(super) async fn turn_result(
    state: &RegistryState,
    session_id: &sdable_core::session::SessionId,
    turn: sdable_core::session::AgentTurn,
) -> Result<AgentTurnResult, ErrorInput> {
    let app = state.app_handle.clone();
    let session_id = session_id.clone();
    control_plane::blocking::run("session_turn_result_projection", move || {
        let state = app.state::<RegistryState>();
        let session = state
            .sessions
            .read_session(&session_id)?
            .session(&session_id)
            .ok_or("Agent session disappeared")?;
        let transcript = project_page(&state, &session_id, None, 50, true)?;
        let event_count = state.sessions.history_message_count(session_id.as_str())?;
        Ok(AgentTurnResult {
            turn,
            session,
            transcript,
            event_count,
        })
    })
    .await
}

fn project_page(
    state: &RegistryState,
    session_id: &sdable_core::session::SessionId,
    before_cursor: Option<&str>,
    limit: usize,
    _include_definition_materials: bool,
) -> Result<AgentEventPage, ErrorInput> {
    let started = std::time::Instant::now();
    let mut page = state
        .sessions
        .history_page(session_id.as_str(), before_cursor, limit)?;
    ensure_registered_session(state, session_id)?;
    state
        .sessions
        .inspect_session_turn(session_id, |sessions, active_turn_id| {
            if let Some(history) =
                super::agent_provider_route::history_status(sessions, session_id, active_turn_id)?
            {
                page.history = history;
            }
            page.governance_events =
                super::session_governance_projection::ordinary_governance_events(
                    sessions, session_id,
                )?;
            page.governance_read_through_sequence = sessions.latest_anchor_sequence(session_id);
            Ok(())
        })?;
    crate::runtime_log::operation_trace::history(
        page.messages.len(),
        before_cursor.is_some(),
        page.has_more,
        started.elapsed(),
    );
    Ok(page)
}
