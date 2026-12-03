use sdable_core::error::ErrorInput;

pub(super) enum DispatchReceipt {
    Known(Result<(), sdable_core::error::ScopedError>),
    Lost {
        uncertain: bool,
        diagnostic: sdable_core::error::ScopedError,
    },
}

pub(super) fn dispatch_receipt(
    result: Result<
        Result<(), sdable_core::error::ScopedError>,
        tokio::sync::oneshot::error::RecvError,
    >,
    settle: impl FnOnce(String) -> Result<bool, ErrorInput>,
) -> Result<DispatchReceipt, sdable_core::error::ScopedError> {
    match result {
        Ok(result) => Ok(DispatchReceipt::Known(result)),
        Err(_) => {
            let diagnostic = sdable_core::error::ErrorScope::named("enqueue_session_message")
                .message("Dispatch worker ended without a result");
            let uncertain = settle_lost_dispatch(diagnostic.clone(), settle)?;
            Ok(DispatchReceipt::Lost {
                uncertain,
                diagnostic,
            })
        }
    }
}

fn settle_lost_dispatch(
    mut primary: sdable_core::error::ScopedError,
    settle: impl FnOnce(String) -> Result<bool, ErrorInput>,
) -> Result<bool, sdable_core::error::ScopedError> {
    let summary = primary.to_string();
    match settle(summary) {
        Ok(uncertain) => Ok(uncertain),
        Err(handling) => {
            primary.handling_failed(
                sdable_core::error::ErrorScope::named("errorHandlingFailed").capture(handling),
            );
            Err(primary)
        }
    }
}

pub(super) fn release_failed_dispatch(
    error: ErrorInput,
    release: impl FnOnce(String) -> Result<(), ErrorInput>,
) -> Result<sdable_core::error::ScopedError, sdable_core::error::ScopedError> {
    let mut primary =
        sdable_core::error::ErrorScope::named("enqueue_session_message").capture(error);
    let summary = primary.to_string();
    let released = crate::response::unwind::sync(
        "session_message_queue:release",
        std::panic::AssertUnwindSafe(|| release(summary)),
    )
    .and_then(|result| {
        result.map_err(|error| {
            sdable_core::error::ErrorScope::named("errorHandlingFailed").capture(error)
        })
    });
    if let Err(handling) = released {
        primary.handling_failed(handling);
        return Err(primary);
    }
    Ok(primary)
}
