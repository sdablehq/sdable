use super::session_message_queue::notify;
use super::*;
use crate::agent_runtime::{STEERING_TURN_ENDED_DIAGNOSTIC, SteeringResult};
use sdable_core::error::{ErrorInput, ErrorScope};
use sdable_core::session::{
    QueueMessageState, QueuedMessage, SessionId, SteeringSettlement, TurnId,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum SteeringOutcome {
    Queued,
    Steered,
    PromptRequired,
    Uncertain,
}

pub(super) struct SteeringDelivery {
    pub(super) outcome: SteeringOutcome,
    pub(super) diagnostic: Option<String>,
}

async fn notify_owner(app: &tauri::AppHandle, id: &SessionId) -> Result<(), ErrorInput> {
    let app = app.clone();
    let id = id.clone();
    crate::control_plane::blocking::run("Steering notify", move || {
        let state = app.state::<RegistryState>();
        notify(&app, &state, &id);
        Ok(())
    })
    .await
}

async fn settle_before_send(
    app: &tauri::AppHandle,
    id: &SessionId,
    message_id: &TurnId,
    active_turn_id: &TurnId,
    primary: ErrorInput,
) -> ErrorInput {
    let settle_app = app.clone();
    let settle_id = id.clone();
    let settle_message = message_id.clone();
    let settle_turn = active_turn_id.clone();
    let settled = crate::control_plane::blocking::run("Steering pre-send settlement", move || {
        Ok(settle_app
            .state::<RegistryState>()
            .sessions
            .settle_steering_before_send(
                &settle_id,
                &settle_message,
                &settle_turn,
                "Steering input was not sent; it remains available for an explicit retry.",
            ))
    })
    .await;
    match settled {
        Ok(Ok(_)) => primary,
        Ok(Err(secondary)) => handling_failed(
            primary,
            secondary.context("Could not release the unsent steering input"),
        ),
        Err(secondary) => handling_failed(
            primary,
            secondary.context("Could not release the unsent steering input"),
        ),
    }
}

#[expect(
    clippy::disallowed_methods,
    reason = "The admitted Host caller retains this bounded blocking step and receives its typed completion before owner settlement."
)]
pub(super) async fn deliver_steering(
    app: tauri::AppHandle,
    id: SessionId,
    message: QueuedMessage,
    active_turn_id: TurnId,
    connection: crate::agent_runtime::SteeringConnection,
) -> Result<SteeringDelivery, ErrorInput> {
    let message_id = message.turn_id.clone();
    let input_app = app.clone();
    let input_id = id.clone();
    let input_message = message.clone();
    let input = match crate::control_plane::blocking::run("Steering input", move || {
        input_app
            .state::<RegistryState>()
            .sessions
            .prepare_steering_input(&input_id, &input_message)
    })
    .await
    {
        Ok(input) => input,
        Err(error) => {
            return Err(settle_before_send(&app, &id, &message_id, &active_turn_id, error).await);
        }
    };
    let input_answers = input.interaction_observation();
    let delivery_connection = connection.clone();
    if let Err(error) = notify_owner(&app, &id).await {
        return Err(settle_before_send(&app, &id, &message_id, &active_turn_id, error).await);
    }
    let worker = crate::runtime_log::operation_trace::blocking(move || {
        delivery_connection.inject(input, &message.input.images, &message.input.image_offsets)
    });
    let outcome = tauri::async_runtime::spawn_blocking(worker)
        .await
        .map_err(|error| {
            ErrorInput::from(crate::response::unwind::tauri_join_failure(
                "deliver_steering",
                error,
            ))
        })
        .and_then(|result| result);
    let (result, diagnostic) = match &outcome {
        Ok(delivery) => match delivery.result {
            SteeringResult::Injected => (SteeringSettlement::Injected, None),
            SteeringResult::NoRunningTurn => (
                SteeringSettlement::NoRunningTurn,
                Some("The original Turn ended before it could consume this input.".to_owned()),
            ),
            SteeringResult::OriginalRunEnded => (
                SteeringSettlement::Rejected,
                Some("The original Turn is no longer available. Resume sending to continue.".to_owned()),
            ),
            SteeringResult::UnsupportedContent => (
                SteeringSettlement::Rejected,
                Some(
                    "The current Turn cannot consume this input format. Resume sending to continue."
                        .to_owned(),
                ),
            ),
        },
        Err(error) => (
            SteeringSettlement::Uncertain,
            Some(format!(
                "Steering delivery is uncertain; check the conversation before deleting this input. {}",
                error.as_error()
            )),
        ),
    };
    let delivery_error = match &outcome {
        Err(error) => Some(error.clone()),
        Ok(_) => None,
    };
    let delivery = outcome.ok();
    let position = delivery.as_ref().and_then(|value| value.position.clone());
    let settle_app = app.clone();
    let settle_id = id.clone();
    let settle_message = message_id.clone();
    let settle_turn = active_turn_id.clone();
    let settle_diagnostic = diagnostic.clone();
    let settled = crate::control_plane::blocking::run("Steering settlement", move || {
        Ok(settle_app
            .state::<RegistryState>()
            .sessions
            .settle_steering_at(
                &settle_id,
                &settle_message,
                &settle_turn,
                result,
                settle_diagnostic,
                position,
            ))
    })
    .await
    .and_then(|result| result);
    if let Some(delivery) = delivery {
        let accepted = matches!(&settled, Ok(QueueMessageState::Dispatched));
        if accepted && let Err(error) = app.emit("sdable-agent-steering-committed", id.as_str()) {
            crate::control_plane::task_supervisor::report(
                &app,
                sdable_core::error::ErrorScope::named("enqueue_session_message")
                    .capture(ErrorInput::source(error)),
            );
        }
        let injected = matches!(delivery.result, SteeringResult::Injected);
        let released =
            crate::control_plane::blocking::run("Steering boundary release", move || {
                delivery.release(accepted)
            })
            .await;
        if let Err(release) = released {
            return Err(match settled {
                Err(primary) => handling_failed(primary, release),
                Ok(_) => release
                    .context("Steering was recorded but its native boundary could not be released"),
            });
        }
        if injected
            && accepted
            && let Some(input_answers) = input_answers
        {
            let observe_app = app.clone();
            let observe_id = id.clone();
            let observation =
                crate::control_plane::blocking::run("Steering observation", move || {
                    observe_app
                        .state::<RegistryState>()
                        .sessions
                        .observe_interaction_delivery(&observe_id, &active_turn_id, &input_answers)
                })
                .await;
            if let Err(error) = observation {
                crate::control_plane::task_supervisor::report(
                    &app,
                    ErrorScope::named("errorHandlingFailed").capture(error),
                );
            }
        }
    }
    if settled.is_ok() {
        super::session_message_queue::kick(app.clone(), id.clone());
        notify_owner(&app, &id).await?;
    }
    match settled {
        Ok(state) => Ok(match state {
            QueueMessageState::Dispatched => SteeringDelivery {
                outcome: SteeringOutcome::Steered,
                diagnostic: None,
            },
            QueueMessageState::Pending => SteeringDelivery {
                outcome: SteeringOutcome::Queued,
                diagnostic: None,
            },
            QueueMessageState::Suspended | QueueMessageState::Removed => SteeringDelivery {
                outcome: SteeringOutcome::PromptRequired,
                diagnostic,
            },
            QueueMessageState::Uncertain => SteeringDelivery {
                outcome: SteeringOutcome::Uncertain,
                diagnostic: diagnostic.or_else(|| Some(STEERING_TURN_ENDED_DIAGNOSTIC.to_owned())),
            },
            _ => SteeringDelivery {
                outcome: SteeringOutcome::Uncertain,
                diagnostic,
            },
        }),
        Err(settlement) => Err(match delivery_error {
            Some(primary) => handling_failed(
                primary,
                settlement.context("Could not record the steering delivery result"),
            ),
            None => settlement,
        }),
    }
}

fn handling_failed(primary: ErrorInput, handling: ErrorInput) -> ErrorInput {
    let scope = ErrorScope::named("enqueue_session_message");
    let mut primary = scope.capture(primary);
    primary.handling_failed(scope.capture(handling));
    primary.into()
}
