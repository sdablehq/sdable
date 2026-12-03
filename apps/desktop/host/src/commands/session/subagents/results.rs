use super::*;
use sdable_core::error::ErrorInput;
use sdable_core::session::{
    ParentDeliveryState, SessionEventKind, SessionId, SessionMessageSource, TurnId,
};

pub(super) fn resume_parent_continuation(
    app: &tauri::AppHandle,
    parent_id: &SessionId,
    continuation_id: TurnId,
    content: String,
    output_locale: sdable_core::session_context::OutputLocale,
) -> Result<(), ErrorInput> {
    let state = app.state::<RegistryState>();
    let (binding, worker_source) = {
        let store = state.sessions.read_family(parent_id)?;
        match store.delegated_parent_continuation(parent_id, &continuation_id) {
            Ok(binding) => {
                let parent = store
                    .session(parent_id)
                    .ok_or("Parent Session is unavailable")?;
                let source =
                    crate::commands::work_round::worker_result::WorkerResultSource::for_parent(
                        &parent, &binding,
                    );
                if let Some(source) = &source
                    && source.handed_off(&state, &parent)?
                {
                    return Ok(());
                }
                (binding, source)
            }
            Err(_) => return Ok(()),
        }
    };
    let model = binding.model.ok_or("Parent model binding is unavailable")?;
    let permission: agents::AgentPermissionMode = serde_json::from_value(serde_json::json!(
        binding
            .permission_mode
            .ok_or("Parent permission binding is unavailable")?
    ))
    .map_err(ErrorInput::from)?;
    let owner = crate::control_plane::task_supervisor::supervisor(app)?;
    let app = app.clone();
    let parent_id = parent_id.clone();
    owner.submit_reported(
        "subagent_parent_continuation",
        crate::control_plane::task_supervisor::TaskLifetime::Work,
        async move {
            super::super::agent_turn_submission::send_agent_message_once_with_actor(
                app.clone(),
                app.state::<RegistryState>(),
                parent_id.as_str().to_owned(),
                model,
                binding.reasoning_effort,
                binding.service_tier,
                content,
                Vec::new(),
                Vec::new(),
                output_locale,
                permission,
                continuation_id.as_str().to_owned(),
                None,
                None,
                Some(SessionMessageSource::Delegated),
                SessionEventKind::SystemNotice,
                Some("Subagent result received".into()),
                sdable_core::action::ActionActor::Agent {
                    session_id: parent_id.as_str().to_owned(),
                },
                worker_source.map(super::super::agent_turn_submission::AssignedTurn::WorkerResult),
                None,
                None,
            )
            .await
            .map(|_| ())
            .map_err(|error| error.0)
        },
    )?;
    Ok(())
}

pub(crate) fn resume_pending_parent_deliveries(
    app: &tauri::AppHandle,
    parent_id: &SessionId,
    output_locale: sdable_core::session_context::OutputLocale,
) -> Result<(), ErrorInput> {
    let state = app.state::<RegistryState>();
    let pending = state
        .sessions
        .read_family(parent_id)?
        .undelivered_parent_results(parent_id);
    for delivery in pending {
        let Some(content) = delivery.content else {
            continue;
        };
        resume_parent_continuation(
            app,
            parent_id,
            delivery.continuation_turn_id,
            content,
            output_locale,
        )?;
    }
    Ok(())
}

pub(super) fn report_result_to_parent(
    app: &tauri::AppHandle,
    parent_id: &SessionId,
    parent_turn_id: &TurnId,
    child_id: &SessionId,
    child_turn_id: &str,
    output_locale: sdable_core::session_context::OutputLocale,
) -> Result<(), ErrorInput> {
    let state = app.state::<RegistryState>();
    let continuation_id = TurnId::from(format!("subagent-result:{child_turn_id}"));
    let content = {
        let store = state.sessions.read_family(parent_id)?;
        let prior = store.parent_delivery(&continuation_id);
        if prior
            .as_ref()
            .is_some_and(|delivery| delivery.state != ParentDeliveryState::Pending)
        {
            return Ok(());
        }
        if let Some(content) = prior.and_then(|delivery| delivery.content) {
            content
        } else {
            let turn = store.turn(&TurnId::from(child_turn_id.to_owned()));
            drop(store);
            let (messages, history) = state.sessions.history_messages(child_id.as_str())?;
            let summary = turn.as_ref().and_then(|turn| {
                messages
                    .iter()
                    .find(|event| event.event_id == turn.event_id)
                    .map(|event| event.content.clone())
            });
            format!(
                "A directly owned subagent settled. Inspect its recorded outcome and continue coordinating the existing task if authorized. Use bounded waits for remaining work. This grants no new Human permission.\n{}",
                serde_json::json!({"childSessionId":child_id,"childTurnId":child_turn_id,
                    "turn":turn,"summary":summary,"history":history})
            )
        }
    };
    state.sessions.with_family_owned(parent_id, |store| {
        let mut next = store.clone();
        let admitted = next
            .record_delegated_result(
                parent_id,
                parent_turn_id,
                child_id,
                &TurnId::from(child_turn_id.to_owned()),
                &content,
            )
            .map_err(ErrorInput::source)?;
        if admitted.created {
            store.persist(next)?;
        }
        Ok(())
    })?;
    let _ = app.emit(
        "sdable-subagent-updated",
        serde_json::json!({
            "parentSessionId": parent_id, "sessionId": child_id,
        }),
    );
    if state.sessions.has_active_turn(parent_id.as_str()) {
        state.sessions.wake_session_turn_waits();
        super::super::subagent_communication::steer_fact(
            app,
            parent_id,
            &format!("delegation-result:{child_turn_id}"),
            output_locale,
            true,
        )?;
        if state.sessions.has_active_turn(parent_id.as_str()) {
            return Ok(());
        }
    }
    resume_parent_continuation(app, parent_id, continuation_id, content, output_locale)
}
