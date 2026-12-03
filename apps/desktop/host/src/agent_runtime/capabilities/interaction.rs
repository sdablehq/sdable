use super::*;
use crate::agent_runtime::capabilities::InteractionPayload;
use sdable_core::error::{ErrorInput, ErrorScope};

#[path = "interaction_native.rs"]
mod native;
#[path = "interaction_permission.rs"]
mod permission;
pub use permission::PermissionAttention;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InteractionRequest {
    pub source_anchor: Option<sdable_core::session::SessionSourceAnchor>,
    pub request_id: String,
    pub project_id: Option<String>,
    pub processed: bool,
    pub expired: bool,
    pub parent_session_id: Option<String>,
    pub source_title: Option<String>,
    pub source_agent: Option<String>,
    pub history_text: Option<String>,
    pub result: Option<sdable_core::session::InteractionResult>,
    pub continuation: Option<sdable_core::session::InteractionContinuation>,
    pub session_id: String,
    pub turn_id: String,
    pub turn_started_at_ms: Option<u64>,
    pub created_sequence: Option<u64>,
    pub payload: InteractionPayload,
    pub revision: u64,
    pub presentation: String,
    pub definition_proposal: Option<Value>,
}

enum InteractionReply {
    Permission(agents::AgentPermissionResponder),
    Elicitation {
        respond: agents::AgentElicitationResponder,
        tool_call_id: Option<String>,
    },
}
impl InteractionReply {
    fn deliver(self, response: Value) -> Result<(), ErrorInput> {
        match self {
            Self::Elicitation { respond, .. } => respond(response),
            Self::Permission(respond) => {
                let response = serde_json::from_value(response).map_err(ErrorInput::from)?;
                respond(response)
            }
        }
    }
    fn cancel(self) {
        match self {
            Self::Permission(respond) => {
                let _ = respond(agents::AgentPermissionResponse::Cancelled);
            }
            Self::Elicitation { respond, .. } => {
                let _ = respond(json!({"action":"cancel","content":null}));
            }
        }
    }
}

struct InteractionCompletion {
    response: Value,
    result: Option<Result<SessionEvent, ErrorInput>>,
}

pub(super) struct PendingInteraction {
    request: InteractionRequest,
    source_anchor: Option<(String, String)>,
    reply: Option<InteractionReply>,
    completion: Option<InteractionCompletion>,
    attention: Option<PermissionAttention>,
    changed: Option<Arc<dyn Fn() + Send + Sync>>,
}
impl PendingInteraction {
    fn notify(&self) {
        if let Some(changed) = &self.changed {
            changed();
        }
    }
}

fn inactive(detail: &str) -> ErrorInput {
    ErrorScope::named("agentInteractionInactive")
        .message(detail)
        .into()
}
fn invalid(detail: &str) -> ErrorInput {
    ErrorScope::named("agentInteractionInvalid")
        .message(detail)
        .into()
}
fn sequence(request: &InteractionRequest) -> u64 {
    request
        .request_id
        .rsplit(':')
        .next()
        .and_then(|value| value.parse().ok())
        .unwrap_or(u64::MAX)
}

impl SessionController {
    pub(crate) fn durable_response_anchor(
        &self,
        item: &sdable_core::session::SessionInteraction,
    ) -> Result<Option<(String, String)>, ErrorInput> {
        let store = self.read_scope(
            &item.project_id,
            &sdable_core::session::SessionReadScope::Project,
        )?;
        Ok(store
            .interaction_source_anchor(&item.interaction_id)
            .map(|source| (source.assistant_event_id, source.after_part_id)))
    }
    fn remove_interactions(&self, matches: impl Fn(&InteractionRequest) -> bool) {
        let removed = self
            .pending_interactions
            .lock()
            .map(|mut pending| {
                let ids: Vec<_> = pending
                    .values()
                    .filter(|item| matches(&item.request))
                    .map(|item| item.request.request_id.clone())
                    .collect();
                ids.into_iter()
                    .filter_map(|id| pending.remove(&id))
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        for mut item in removed {
            item.notify();
            let owner = self
                .read_session(&sdable_core::session::SessionId::from(
                    item.request.session_id.clone(),
                ))
                .ok()
                .and_then(|store| {
                    store.session(&sdable_core::session::SessionId::from(
                        item.request.session_id.clone(),
                    ))
                });
            if let Some(owner) = owner {
                let mut request = item.request.clone();
                request.processed = true;
                self.notify_interaction_change(&owner, request);
                self.notify_permission_change(&owner);
            }
            if let Some(reply) = item.reply.take() {
                reply.cancel();
            }
        }
    }

    pub(super) fn cancel_interactions_for_session(&self, session_id: &str) {
        self.remove_interactions(|request| request.session_id == session_id);
    }
    pub(super) fn cancel_interactions_for_turn(&self, session_id: &str, turn_id: &str) {
        self.remove_interactions(|request| {
            request.session_id == session_id && request.turn_id == turn_id
        });
    }
    fn cancel_interaction(&self, request_id: &str) {
        self.remove_interactions(|request| request.request_id == request_id);
    }

    fn interaction_turn_active(&self, session_id: &str, turn_id: &str) -> Result<bool, ErrorInput> {
        let live = self
            .active_turns
            .lock()
            .map_err(|_| inactive("Active Turn lock poisoned"))?
            .values()
            .any(|turn| turn.session_id.as_str() == session_id && turn.turn_id.as_str() == turn_id);
        if !live {
            return Ok(false);
        }
        let id = sdable_core::session::TurnId::from(turn_id.to_string());
        let store = self.read_turn_state(&id)?;
        Ok(store.turn(&id).is_some_and(|turn| {
            turn.session_id.as_str() == session_id
                && !turn.status.is_terminal()
                && turn.status != sdable_core::session::AgentTurnStatus::Cancelling
        }))
    }

    fn register_interaction(
        &self,
        session_id: &str,
        turn_id: &str,
        payload: InteractionPayload,
        reply: InteractionReply,
        attention: Option<PermissionAttention>,
        changed: Option<Arc<dyn Fn() + Send + Sync>>,
    ) -> Result<String, ErrorInput> {
        payload
            .validate()
            .map_err(|error| ErrorScope::named("agentInteractionInvalid").capture(error))?;
        if !self.interaction_turn_active(session_id, turn_id)? {
            return Err(inactive("Interaction requires the original active Turn"));
        }
        let part = match (&payload, &reply) {
            (InteractionPayload::Permission(request), _) => {
                request.tool_call.get("toolCallId").and_then(Value::as_str)
            }
            (_, InteractionReply::Elicitation { tool_call_id, .. }) => tool_call_id.as_deref(),
            _ => None,
        };
        let source_anchor = if let Some(part) = part {
            let store =
                self.read_turn_state(&sdable_core::session::TurnId::from(turn_id.to_owned()))?;
            store
                .turn(&sdable_core::session::TurnId::from(turn_id.to_owned()))
                .map(|turn| (turn.event_id.clone(), part.to_owned()))
        } else {
            None
        };
        let is_permission = matches!(payload, InteractionPayload::Permission(_));
        let source_agent = if is_permission {
            let store = self.read_session(&SessionId::from(session_id.to_owned()))?;
            let session = store
                .session(&SessionId::from(session_id.to_owned()))
                .ok_or_else(|| inactive("Interaction Session disappeared"))?;
            if crate::agent_runtime::capabilities::for_session(&session)
                .approval
                .residual
                == crate::agent_runtime::capabilities::ResidualApproval::Deny
            {
                return Err(ErrorScope::named("changeAuthorityRejected")
                    .message("This Session role cannot request additional permissions")
                    .into());
            }
            Some(session.adapter.clone())
        } else {
            None
        };
        let request_id = format!(
            "input:{}:{}",
            turn_id,
            self.permission_sequence.fetch_add(1, Ordering::Relaxed)
        );
        let request = InteractionRequest {
            source_anchor: source_anchor.as_ref().map(|(event, part)| {
                sdable_core::session::SessionSourceAnchor {
                    provider_session_id: None,
                    provider_turn_id: None,
                    assistant_event_id: event.clone(),
                    after_part_id: part.clone(),
                }
            }),
            request_id: request_id.clone(),
            project_id: None,
            processed: false,
            expired: false,
            result: None,
            continuation: None,
            parent_session_id: attention.as_ref().and_then(|attention| {
                (attention.parent_session_id != attention.session_id)
                    .then_some(attention.parent_session_id.clone())
            }),
            source_title: attention
                .as_ref()
                .map(|attention| attention.session_title.clone()),
            source_agent,
            history_text: None,
            session_id: session_id.into(),
            turn_id: turn_id.into(),
            turn_started_at_ms: None,
            created_sequence: None,
            payload,
            revision: 0,
            presentation: "modal".into(),
            definition_proposal: None,
        };
        let owner = self
            .read_session(&sdable_core::session::SessionId::from(
                session_id.to_owned(),
            ))
            .ok()
            .and_then(|store| {
                store.session(&sdable_core::session::SessionId::from(
                    session_id.to_owned(),
                ))
            });
        let mut attention = attention;
        if let Some(attention) = &mut attention {
            attention.request_id = request_id.clone();
        }
        let published = request.clone();
        {
            let mut pending = self
                .pending_interactions
                .lock()
                .map_err(|_| inactive("Interaction lock poisoned"))?;
            pending.insert(
                request_id.clone(),
                PendingInteraction {
                    request,
                    source_anchor,
                    reply: Some(reply),
                    completion: None,
                    attention,
                    changed: changed.clone(),
                },
            );
        }
        if let Some(changed) = changed {
            changed();
        }
        if let Some(owner) = owner {
            self.notify_interaction_change(&owner, published);
            if is_permission {
                self.notify_permission_change(&owner);
            }
        }
        Ok(request_id)
    }

    pub fn request_interaction(
        &self,
        session_id: &str,
        turn_id: &str,
        payload: InteractionPayload,
    ) -> Result<Value, ErrorInput> {
        self.submit_durable_interaction(session_id, turn_id, payload, false, None)
    }

    pub fn pending_interaction(
        &self,
        session_id: &str,
    ) -> Result<Option<InteractionRequest>, ErrorInput> {
        let durable = self.durable_interactions_for_session(session_id)?;
        if let Some(request) = durable.into_iter().find(|request| !request.processed) {
            return Ok(Some(request));
        }
        let mut requests: Vec<_> = self
            .pending_interactions
            .lock()
            .map_err(|_| inactive("Interaction lock poisoned"))?
            .values()
            .filter(|item| item.reply.is_some() && item.request.session_id == session_id)
            .map(|item| item.request.clone())
            .collect();
        requests.sort_by_key(sequence);
        for item in requests {
            if self.interaction_turn_active(session_id, &item.turn_id)? {
                return Ok(Some(item));
            }
        }
        Ok(None)
    }

    pub fn pending_interaction_for_family(
        &self,
        parent_session_id: &str,
        request_id: Option<&str>,
    ) -> Result<Option<InteractionRequest>, ErrorInput> {
        if let Some(id) = request_id {
            if let Some(request) = self.durable_request_for_family(parent_session_id, id)? {
                return Ok(Some(request));
            }
        }
        Ok(self
            .interactions_for_family(parent_session_id)?
            .into_iter()
            .find(|request| request_id.is_none_or(|id| id == request.request_id)))
    }

    pub fn respond_interaction(
        &self,
        session_id: &str,
        request_id: &str,
        response: Value,
    ) -> Result<SessionEvent, ErrorInput> {
        if self
            .read_session(&SessionId::from(session_id.to_owned()))?
            .interaction(request_id)
            .is_some()
        {
            return self.respond_durable_interaction(session_id, request_id, response);
        }
        let mut pending = self
            .pending_interactions
            .lock()
            .map_err(|_| inactive("Interaction lock poisoned"))?;
        let item = pending
            .get_mut(request_id)
            .ok_or_else(|| inactive("Interaction request is no longer active"))?;
        if item.request.session_id != session_id
            || !self.interaction_turn_active(session_id, &item.request.turn_id)?
        {
            return Err(inactive(
                "Interaction does not belong to the original active Session Turn",
            ));
        }
        item.request
            .payload
            .validate_response(&response)
            .map_err(|error| ErrorScope::named("agentInteractionInvalid").capture(error))?;
        if let Some(completed) = &item.completion {
            if completed.response != response {
                return Err(invalid(
                    "A different response was already recorded for this request",
                ));
            }
            return completed.result.clone().unwrap_or_else(|| {
                Err(inactive("The recorded response is still being delivered"))
            });
        }
        if matches!(item.reply, Some(InteractionReply::Elicitation { .. })) {
            return Err(invalid(
                "Native elicitation requires its non-persistent response boundary",
            ));
        }
        let session = SessionId::from(session_id.to_string());
        let store = self.read_session(&session)?;
        let owner = store
            .session(&session)
            .ok_or_else(|| inactive("Interaction Session disappeared"))?;
        let is_permission = matches!(item.request.payload, InteractionPayload::Permission(_));
        if is_permission
            && crate::agent_runtime::capabilities::for_session(&owner)
                .approval
                .residual
                == crate::agent_runtime::capabilities::ResidualApproval::Deny
        {
            return Err(ErrorScope::named("changeAuthorityRejected")
                .message("This Session role cannot acquire additional permissions")
                .into());
        }
        drop(store);
        let anchor = item.source_anchor.clone();
        let request = serde_json::to_value(&item.request.payload).map_err(ErrorInput::from)?;
        let event = self
            .with_session_owned(&session, |store| {
            let mut next = store.clone();
            let admission = next.record_interaction_response(
                request_id,
                &session,
                Some(&sdable_core::session::TurnId::from(
                    item.request.turn_id.clone(),
                )),
                crate::agent_runtime::capabilities::interaction_kind(&item.request.payload),
                request,
                response.clone(),
                anchor
                    .as_ref()
                    .map(|(assistant, part)| (assistant.as_str(), part.as_str())),
            )?;
            let event =
                crate::agent_runtime::capabilities::interaction_event(&next, &admission.fact)?;
            store.persist(next)?;
            Ok(event)
            })
        .map_err(|error| ErrorScope::named("agentInteractionStorage").capture(error))?;
        let reply = item
            .reply
            .take()
            .ok_or_else(|| inactive("Interaction response is already being delivered"))?;
        let changed = item.changed.clone();
        let mut published = item.request.clone();
        published.processed = true;
        if is_permission {
            item.completion = Some(InteractionCompletion {
                response: response.clone(),
                result: None,
            });
        } else {
            pending.remove(request_id);
        }
        drop(pending);
        if let Some(changed) = changed {
            changed();
        }
        if let Ok(store) = self.read_session(&session) {
            if let Some(owner) = store.session(&session) {
                drop(store);
                self.notify_interaction_change(&owner, published);
                self.notify_permission_change(&owner);
            }
        }
        let result: Result<SessionEvent, ErrorInput> =
            reply.deliver(response).map(|()| event).map_err(|error| {
                ErrorScope::named("agentInteractionDelivery")
                    .capture(error)
                    .into()
            });
        if is_permission
            && let Ok(mut pending) = self.pending_interactions.lock()
            && let Some(item) = pending.get_mut(request_id)
            && let Some(completed) = &mut item.completion
        {
            completed.result = Some(result.clone());
        }
        result
    }
}

#[cfg(test)]
#[path = "interaction_permission_tests.rs"]
mod permission_tests;
#[cfg(test)]
#[path = "../../../../../../quality/cases/rust/desktop/agent_runtime/capabilities/tests.rs"]
mod tests;

#[path = "durable_interaction.rs"]
mod durable;
