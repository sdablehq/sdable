use super::*;

pub(super) fn record_start_failure(
    app: &tauri::AppHandle,
    id: &SessionId,
    error: &sdable_core::error::ScopedError,
) {
    let Some(owner) = app.try_state::<QueueDispatcher>() else {
        return;
    };
    let state = app.state::<RegistryState>();
    let generation = owner
        .pending
        .lock()
        .ok()
        .and_then(|pending| pending.get(id).copied());
    let queue = match state
        .sessions
        .read_session(id)
        .and_then(|store| store.message_queue(id).map_err(ErrorInput::message))
    {
        Ok(queue) => queue,
        Err(handling) => {
            owner.defer_read_failure(id, std::time::Instant::now());
            let mut primary = error.clone();
            primary.handling_failed(
                sdable_core::error::ErrorScope::named("errorHandlingFailed").capture(handling),
            );
            crate::control_plane::task_supervisor::report(app, primary);
            return;
        }
    };
    if let Some(turn) = queue
        .messages
        .iter()
        .find(|message| message.state == sdable_core::session::QueueMessageState::Dispatching)
        .map(|message| message.turn_id.clone())
    {
        match mutate(&state, id, |store| {
            Ok(store.mark_queue_dispatch_uncertain(id, &turn, error.to_string()))
        }) {
            Ok(true) => {
                owner.retire(id, generation);
                notify(app, &state, id);
                return;
            }
            Ok(false) => {}
            Err(handling) => {
                let mut primary = error.clone();
                primary.handling_failed(
                    sdable_core::error::ErrorScope::named("errorHandlingFailed").capture(handling),
                );
                crate::control_plane::task_supervisor::report(app, primary);
                return;
            }
        }
    }
    let head = {
        queue
            .messages
            .into_iter()
            .find(|message| message.state == sdable_core::session::QueueMessageState::Pending)
            .map(|message| message.turn_id)
    };
    let Some(head) = head else {
        owner.retire(id, generation);
        return;
    };
    let Some(attempts) = owner.record_failure(id, &head, std::time::Instant::now()) else {
        return;
    };
    let result = mutate(&state, id, |store| {
        Ok(if attempts >= 3 {
            store.pause_queue_admission_failure(id, &head, error.to_string())
        } else {
            store.record_queue_admission_retry(id, &head, error.to_string())
        })
    });
    match result {
        Ok(true) if attempts >= 3 => {
            owner.retire(id, generation);
            if let Ok(mut failures) = owner.failures.lock() {
                failures.remove(id);
            }
        }
        Ok(_) => {}
        Err(handling) => {
            let mut primary = error.clone();
            primary.handling_failed(
                sdable_core::error::ErrorScope::named("errorHandlingFailed").capture(handling),
            );
            crate::control_plane::task_supervisor::report(app, primary);
        }
    }
    notify(app, &state, id);
}
