use super::*;
use sdable_core::session::MessageQueue;
use tauri::Manager;

fn enqueue_scope() -> sdable_core::error::ErrorScope {
    sdable_core::error::ErrorScope::named("enqueue_session_message")
}

pub(super) async fn settlement_queue(
    app: &tauri::AppHandle,
    id: &SessionId,
) -> Result<MessageQueue, sdable_core::error::ScopedError> {
    let app = app.clone();
    let id = id.clone();
    crate::control_plane::blocking::run("Session queue settlement observation", move || {
        let state = app.state::<RegistryState>();
        state
            .sessions
            .read_session(&id)
            .and_then(|store| store.message_queue(&id).map_err(ErrorInput::message))
    })
    .await
    .map_err(|error| enqueue_scope().capture(error))
}

pub(super) async fn notify_blocking(
    app: &tauri::AppHandle,
    id: SessionId,
) -> Result<(), sdable_core::error::ScopedError> {
    let app = app.clone();
    crate::control_plane::blocking::run("Session queue notification", move || {
        let state = app.state::<RegistryState>();
        super::notify(&app, &state, &id);
        Ok(())
    })
    .await
    .map_err(|error| enqueue_scope().capture(error))
}

pub(super) async fn claim(
    app: &tauri::AppHandle,
    id: &SessionId,
) -> Result<Option<sdable_core::session::QueuedMessage>, sdable_core::error::ScopedError> {
    let app = app.clone();
    let id = id.clone();
    let message = crate::control_plane::blocking::run("Session queue claim", move || {
        let state = app.state::<RegistryState>();
        Ok(crate::response::unwind::sync(
            "session_message_queue:claim",
            std::panic::AssertUnwindSafe(|| super::admission::claim(&state, &id)),
        )
        .and_then(|result| result.map_err(|error| enqueue_scope().capture(error))))
    })
    .await
    .map_err(|error| enqueue_scope().capture(error))??;
    Ok(message)
}

pub(super) async fn dispatch_facts(
    app: &tauri::AppHandle,
    id: &SessionId,
    turn: &TurnId,
) -> Result<
    (
        sdable_core::session::SessionMessageSource,
        Option<sdable_core::session::SessionInteraction>,
        sdable_core::session::SessionStore,
    ),
    ErrorInput,
> {
    let app = app.clone();
    let id = id.clone();
    let turn = turn.clone();
    crate::control_plane::blocking::run("Session dispatch facts", move || {
        let state = app.state::<RegistryState>();
        let store = state.sessions.read_session(&id)?;
        Ok((
            store.queued_message_source(&id, &turn),
            store.interaction_continuation_for_turn(&id, &turn),
            store,
        ))
    })
    .await
}

pub(super) async fn terminal_turn(
    app: &tauri::AppHandle,
    id: &SessionId,
    turn: &TurnId,
) -> Result<bool, sdable_core::error::ScopedError> {
    let app = app.clone();
    let id = id.clone();
    let turn = turn.clone();
    crate::control_plane::blocking::run("Session queue terminal observation", move || {
        let state = app.state::<RegistryState>();
        let store = state.sessions.read_session(&id)?;
        Ok(store
            .turn(&turn)
            .is_some_and(|turn| turn.status.is_terminal()))
    })
    .await
    .map_err(|error| enqueue_scope().capture(error))
}

pub(super) async fn turn_admitted_or_stopped(
    app: &tauri::AppHandle,
    id: &SessionId,
    turn: &TurnId,
) -> Result<bool, sdable_core::error::ScopedError> {
    let app = app.clone();
    let id = id.clone();
    let turn = turn.clone();
    crate::control_plane::blocking::run("Session dispatch state", move || {
        let state = app.state::<RegistryState>();
        let store = state.sessions.read_session(&id)?;
        Ok(store.turn(&turn).is_some()
            || store.queued_message(&id, &turn).is_some_and(|message| {
                message.state == sdable_core::session::QueueMessageState::Suspended
            }))
    })
    .await
    .map_err(|error| enqueue_scope().capture(error))
}
