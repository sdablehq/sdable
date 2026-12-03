use super::*;
use crate::control_plane::task_supervisor::{self, TaskLifetime};
use sdable_core::session_context::OutputLocale;

pub(in crate::commands) fn steer_fact(
    app: &tauri::AppHandle,
    target: &SessionId,
    fact_id: &str,
    locale: OutputLocale,
    parent_result: bool,
) -> Result<&'static str, ErrorInput> {
    let state = app.state::<RegistryState>();
    let stored_status = || -> Result<&'static str, ErrorInput> {
        let store = state.sessions.read_family(target)?;
        let Some(fact) = store.delegated_fact(fact_id) else {
            return Ok("storedForFollowup");
        };
        let (_target, status) = delegated_delivery_projection(&store, &fact);
        Ok(status.unwrap_or("storedForFollowup"))
    };
    let Some((active, connection)) = state.sessions.steering_candidate(target)? else {
        return stored_status();
    };
    let owner = task_supervisor::supervisor(app)?;
    let receipt = state.sessions.with_family_owned(target, |store| {
        let mut next = store.clone();
        let receipt = next.prepare_delegated_steering(target, &active, fact_id, locale.key())?;
        if receipt.is_some() {
            store.persist(next)?;
        }
        Ok(receipt)
    })?;
    let Some(receipt) = receipt else {
        return stored_status();
    };
    let delivery_app = app.clone();
    let receiver = target.clone();
    let original = active.clone();
    let scheduled = owner.submit_reported("delegated_steering", TaskLifetime::Work, async move {
        let scope = sdable_core::error::ErrorScope::named("delegated_steering");
        let delivery = super::super::session_message_steering::deliver_steering(
            delivery_app.clone(),
            receiver.clone(),
            receipt,
            original,
            connection,
        )
        .await
        .map_err(|error| scope.capture(error))?;
        if parent_result
            && matches!(
                delivery.outcome,
                super::super::session_message_steering::SteeringOutcome::PromptRequired
            )
        {
            super::super::subagents::resume_pending_parent_deliveries(
                &delivery_app,
                &receiver,
                locale,
            )
            .map_err(|error| scope.capture(error))?;
        }
        Ok(())
    });
    if let Err(primary) = scheduled {
        let mut primary = primary;
        if let Err(secondary) = state.sessions.settle_steering_delivery(
            target,
            &TurnId::from(fact_id.to_owned()),
            &active,
            sdable_core::session::SteeringSettlement::Rejected,
            None,
        ) {
            primary.handling_failed(
                sdable_core::error::ErrorScope::named("delegated_steering").capture(secondary),
            );
        }
        return Err(primary.into());
    }
    Ok("steeringRequested")
}
