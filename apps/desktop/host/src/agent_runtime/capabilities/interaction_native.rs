use super::*;

impl SessionController {
    pub(crate) fn request_native_elicitation(
        self: &Arc<Self>,
        session_id: &str,
        turn_id: &str,
        request: agents::AgentElicitationRequest,
        respond: agents::AgentElicitationResponder,
    ) -> Result<agents::AgentPermissionCancellation, ErrorInput> {
        let payload: InteractionPayload =
            serde_json::from_value(request.payload).map_err(ErrorInput::from)?;
        if !matches!(
            payload,
            InteractionPayload::Form(_) | InteractionPayload::Url(_)
        ) {
            return Err(invalid("Native elicitation must be form or URL"));
        }
        let request_id = self.register_interaction(
            session_id,
            turn_id,
            payload,
            InteractionReply::Elicitation {
                respond,
                tool_call_id: request.tool_call_id,
            },
            None,
            None,
        )?;
        let weak = Arc::downgrade(self);
        Ok(Box::new(move || {
            if let Some(controller) = weak.upgrade() {
                controller.cancel_interaction(&request_id);
            }
        }))
    }

    pub(crate) fn respond_native_elicitation(
        &self,
        session_id: &str,
        request_id: &str,
        response: Value,
    ) -> Result<(), ErrorInput> {
        let mut pending = self
            .pending_interactions
            .lock()
            .map_err(|_| inactive("Interaction lock poisoned"))?;
        let item = pending
            .get(request_id)
            .ok_or_else(|| inactive("Native request expired"))?;
        if item.request.session_id != session_id
            || !self.interaction_turn_active(session_id, &item.request.turn_id)?
            || !matches!(item.reply, Some(InteractionReply::Elicitation { .. }))
        {
            return Err(inactive("Native request is not active in this Session"));
        }
        item.request.payload.validate_response(&response)?;
        let mut item = pending.remove(request_id).unwrap();
        drop(pending);
        let result = item.reply.take().unwrap().deliver(response);
        item.notify();
        let session = SessionId::from(session_id.to_owned());
        if let Ok(store) = self.read_session(&session)
            && let Some(owner) = store.session(&session)
        {
            let mut request = item.request;
            request.processed = true;
            self.notify_interaction_change(&owner, request);
        }
        result
    }
}

#[cfg(test)]
#[path = "interaction_native/tests.rs"]
mod tests;
