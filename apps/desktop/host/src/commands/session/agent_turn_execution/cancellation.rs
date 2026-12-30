use super::super::*;

#[tauri::command(root = "crate")]
pub fn cancel_agent_turn(
    state: State<'_, RegistryState>,
    session_id: String,
    project_id: Option<String>,
    target_turn_id: Option<String>,
) -> Result<bool, crate::response::CommandError> {
    crate::command_error_scope!("cancel_agent_turn", {
        if let Some(target) = target_turn_id {
            let turn = super::super::agent_turn_submission::canonical_turn_id(target)?;
            let project =
                ProjectId::from(project_id.ok_or("First message stop requires a Project")?);
            return state
                .sessions
                .cancel_first_message(&project, &session_id, &turn);
        }
        let id = sdable_core::session::SessionId::from(session_id.clone());
        let store = state.sessions.read_family(&id)?;
        let mut family = store.children_of(&id);
        if let Some(session) = store.session(&id) {
            family.push(session);
        }
        drop(store);
        for session in family {
            if let Some(change) = session.change_id() {
                let changed_rounds =
                    state
                        .change
                        .authority
                        .write_owned(&session.project_id, |repository| {
                            repository.cancel_session_submissions(
                                &session.project_id,
                                change,
                                &session.id,
                                control_plane::now_ms()?,
                            )
                        })?;
                if !changed_rounds.is_empty() {
                    crate::commands::work_round::publish_round_change(
                        &state,
                        &session.project_id,
                        change,
                        &changed_rounds,
                        None,
                    );
                }
            }
        }
        state.sessions.cancel_turn(&session_id)?;
        Ok(true)
    })
}
