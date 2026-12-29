use super::*;

pub(super) fn provider_handlers(
    state: &RegistryState,
    app: &tauri::AppHandle,
    session_id: &sdable_core::session::SessionId,
    active_turn_guard: &agent_runtime::SessionTurnGuard,
    surface: &Arc<agent_runtime::capabilities::TurnSurface>,
) -> (
    Option<agents::AgentPermissionHandler>,
    agents::AgentElicitationHandler,
) {
    let permission_controller = Arc::clone(&state.sessions);
    let permission_app = app.clone();
    let permission_session_id = session_id.as_str().to_string();
    let permission_surface = Arc::clone(surface);
    let permission_turn_id = active_turn_guard.turn_id().as_str().to_string();
    let permission_handler: Option<agents::AgentPermissionHandler> =
        Some(Arc::new(move |request, respond| {
            crate::agent_runtime::resolve_permission(
                &permission_surface,
                request,
                respond,
                |request, respond| {
                    permission_controller.request_permission(
                        &permission_app,
                        &permission_session_id,
                        &permission_turn_id,
                        request,
                        respond,
                    )
                },
            )
        }));

    let elicitation_controller = Arc::clone(&state.sessions);
    let elicitation_session = session_id.as_str().to_owned();
    let elicitation_turn = active_turn_guard.turn_id().as_str().to_owned();
    let elicitation_handler: agents::AgentElicitationHandler = Arc::new(move |request, respond| {
        elicitation_controller.request_native_elicitation(
            &elicitation_session,
            &elicitation_turn,
            request,
            respond,
        )
    });

    (permission_handler, elicitation_handler)
}
