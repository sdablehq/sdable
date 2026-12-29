use super::*;
use sdable_core::session::{InteractionKind, InteractionResult, SessionInteraction, TurnId};

fn kind(payload: &InteractionPayload) -> Result<InteractionKind, ErrorInput> {
    Ok(match payload {
        InteractionPayload::Questions(_) => InteractionKind::Questions,
        InteractionPayload::Form(_) => InteractionKind::Form,
        InteractionPayload::Url(_) => InteractionKind::Url,
        InteractionPayload::DefinitionRevision(_) => InteractionKind::DefinitionRevision,
        InteractionPayload::Permission(_) => {
            return Err(invalid(
                "Native permission belongs to its original execution callback",
            ));
        }
    })
}

pub(crate) fn project(
    item: &SessionInteraction,
    store: &SessionStore,
) -> Result<InteractionRequest, ErrorInput> {
    let payload: InteractionPayload =
        serde_json::from_value(item.payload.clone()).map_err(ErrorInput::from)?;
    payload.validate()?;
    if kind(&payload)? != item.kind {
        return Err(invalid("Stored interaction kind differs from its payload"));
    }
    let turn = item.origin_turn_id.as_ref().and_then(|id| store.turn(id));
    let modal = item.is_async_modal()
        || !item.deferred && turn.as_ref().is_some_and(|turn| {
            !turn.status.is_terminal()
                && turn.status != sdable_core::session::AgentTurnStatus::Cancelling
        });
    let continuation = item.continuation.clone();
    let source = item
        .source_session_id
        .as_ref()
        .and_then(|id| store.session(id));
    let cancelled_history = if item.result == Some(InteractionResult::Ignored)
        && matches!(
            payload,
            InteractionPayload::Questions(_)
                | InteractionPayload::Form(_)
                | InteractionPayload::Url(_)
        ) {
        store.interaction_response(&item.interaction_id).and_then(|fact| {
            let sdable_core::session::InteractionResponseValue::Validated { request, response } = &fact.value else { return None; };
            let cancelled = response.get("cancelled").and_then(Value::as_bool) == Some(true)
                || response.get("action").and_then(Value::as_str) == Some("cancel");
            if item.source_session_id.as_ref() != Some(&fact.session_id)
                || *request != item.payload || fact.kind != crate::agent_runtime::capabilities::interaction_kind(&payload) || !cancelled
            { return None; }
            Some(fact)
        }).map(|fact| crate::agent_runtime::capabilities::interaction_event(store, &fact).map(|event| event.parts[0].text.clone())).transpose()?
    } else {
        None
    };
    let history_text = item.result.as_ref().map(|result| match result {
        InteractionResult::Answered { response } => payload.history(response).0,
        InteractionResult::Ignored => cancelled_history
            .clone()
            .unwrap_or_else(|| "Ignored without answering.".into()),
        InteractionResult::Withdrawn => {
            "Withdrawn by the source Agent without a Human answer.".into()
        }
    });
    let source_anchor = store.interaction_source_anchor(&item.interaction_id);
    Ok(InteractionRequest {
        source_anchor,
        request_id: item.interaction_id.clone(),
        parent_session_id: source.as_ref().and_then(|session| {
            session
                .parent_session_id
                .as_ref()
                .map(|id| id.as_str().to_owned())
        }),
        source_title: source.as_ref().and_then(|session| session.title.clone()),
        source_agent: None,
        history_text,
        project_id: Some(item.project_id.as_str().to_owned()),
        processed: item.result.is_some(),
        expired: false,
        result: item.result.clone(),
        continuation,
        session_id: item
            .source_session_id
            .as_ref()
            .map(|id| id.as_str())
            .unwrap_or_default()
            .into(),
        turn_id: item
            .origin_turn_id
            .as_ref()
            .map(|id| id.as_str())
            .unwrap_or_default()
            .into(),
        turn_started_at_ms: turn.map(|turn| turn.started_at_ms),
        created_sequence: item.created_sequence,
        payload,
        revision: item.revision,
        presentation: if modal { "modal" } else { "blocker" }.into(),
        definition_proposal: None,
    })
}

impl SessionController {
    pub(crate) fn submit_durable_interaction(
        &self,
        session_id: &str,
        turn_id: &str,
        payload: InteractionPayload,
        deferred: bool,
        stable_id: Option<&str>,
    ) -> Result<Value, ErrorInput> {
        payload.validate_submission()?;
        let kind = kind(&payload)?;
        let encoded = serde_json::to_value(&payload).map_err(ErrorInput::from)?;
        let invocation = agents::current_tool_invocation();
        if invocation
            .as_ref()
            .is_some_and(|call| call.session_id != session_id)
        {
            return Err(agents::tool_rejection(
                "Interaction caller differs from the authenticated tool invocation",
            ));
        }
        let id = match stable_id {
            Some(id) => id.to_owned(),
            None => {
                let call = invocation.as_ref().ok_or_else(|| {
                    agents::tool_rejection(
                        "A Human request requires its authenticated tool invocation identity",
                    )
                })?;
                format!("interaction:{session_id}:{}", call.invocation_id)
            }
        };
        let session = SessionId::from(session_id.to_owned());
        self.with_session_owned(&session, |store| {
        if deferred && store.session(&session).and_then(|owner| owner.change_id().cloned()).is_none() {
            return Err(agents::tool_rejection(
                "Blocking interactions require a Change-bound workflow Session",
            ));
        }
        let mut next = store.clone();
        let existed = next.interaction(&id).is_some();
        let mut item = next.submit_interaction(
            &id,
            &session,
            Some(&TurnId::from(turn_id.to_owned())),
            kind,
            encoded,
            deferred,
        )?;
        if !existed && let Some(call) = &invocation {
            next.record_interaction_source(&id, &session, &call.invocation_id)?;
            item = next.interaction(&id).expect("just submitted");
        }
        let published = next.session(&session).zip(project(&item, &next).ok());
        store.persist(next)?;
        if let Some((owner, request)) = published {
            self.notify_interaction_change(&owner, request);
        }
        let instruction = if item.is_async_modal() {
            "This asynchronous request stays answerable after this Turn ends or is interrupted. Human submission sends the saved answer to the source Session current Turn or starts a subsequent Turn. Continue independent work without waiting for this tool."
        } else {
            "The request is durable. Continue independent work or end this Turn; submitting an answer automatically continues the source Session."
        };
        Ok(serde_json::json!({"interactionId":item.interaction_id,"status":"submitted","instruction":instruction}))
        })
    }

    pub(super) fn durable_interactions_for_session(
        &self,
        session_id: &str,
    ) -> Result<Vec<InteractionRequest>, ErrorInput> {
        let session = SessionId::from(session_id.to_owned());
        let store = self.read_session(&session)?;
        store
            .interactions_for_session(&session)
            .iter()
            .map(|item| project(item, &store))
            .collect::<Result<Vec<_>, _>>()
            .map(|requests| requests)
    }

    pub(crate) fn interaction_for_source(
        &self,
        source: &SessionId,
        id: &str,
    ) -> Result<Option<InteractionRequest>, ErrorInput> {
        let store = self.read_interaction(source, id)?;
        let Some(item) = store.interaction(id) else {
            return Ok(None);
        };
        if item.source_session_id.as_ref() != Some(source) {
            return Err(invalid("Interaction source Session differs"));
        }
        project(&item, &store).map(Some)
    }

    pub fn interactions_for_family(
        &self,
        parent_session_id: &str,
    ) -> Result<Vec<InteractionRequest>, ErrorInput> {
        let parent = SessionId::from(parent_session_id.to_owned());
        let store = self.read_family(&parent)?;
        let owner = store
            .session(&parent)
            .ok_or_else(|| inactive("Session is unavailable"))?;
        if owner.parent_session_id.is_some() {
            return Err(invalid(
                "Subagent interaction must be presented through its parent Session",
            ));
        }
        let mut family = store
            .children_of(&parent)
            .into_iter()
            .map(|child| child.id)
            .collect::<Vec<_>>();
        family.push(parent);
        let mut requests = Vec::new();
        for session in &family {
            for item in store.interactions_for_session(session) {
                let request = project(&item, &store)?;
                requests.push(request);
            }
        }
        drop(store);
        let permissions = self
            .pending_interactions
            .lock()
            .map_err(|_| inactive("Interaction lock poisoned"))?
            .values()
            .filter(|item| {
                item.reply.is_some()
                    && family
                        .iter()
                        .any(|id| id.as_str() == item.request.session_id)
            })
            .map(|item| item.request.clone())
            .collect::<Vec<_>>();
        for request in permissions {
            if self.interaction_turn_active(&request.session_id, &request.turn_id)? {
                requests.push(request);
            }
        }
        Ok(requests)
    }

    pub(crate) fn interactions_for_change(
        &self,
        project_id: &sdable_core::ProjectId,
        change: &sdable_core::authority::ChangeId,
    ) -> Result<Vec<InteractionRequest>, ErrorInput> {
        let store = self.read_scope(
            project_id,
            &sdable_core::session::SessionReadScope::Change(change.clone()),
        )?;
        store
            .interactions_for_change(change)
            .iter()
            .map(|item| project(item, &store))
            .collect::<Result<Vec<_>, _>>()
            .map(|requests| requests)
    }

    pub(super) fn durable_request_for_family(
        &self,
        parent_session_id: &str,
        id: &str,
    ) -> Result<Option<InteractionRequest>, ErrorInput> {
        let parent = SessionId::from(parent_session_id.to_owned());
        let store = self.read_family(&parent)?;
        let Some(item) = store.interaction(id) else {
            return Ok(None);
        };
        let permitted = item.source_session_id.as_ref().is_some_and(|source| {
            source == &parent
                || store
                    .children_of(&parent)
                    .iter()
                    .any(|child| &child.id == source)
        });
        if !permitted {
            return Err(invalid(
                "Interaction does not belong to this Session family",
            ));
        }
        project(&item, &store).map(Some)
    }

    pub(super) fn respond_durable_interaction(
        &self,
        session_id: &str,
        id: &str,
        response: Value,
    ) -> Result<SessionEvent, ErrorInput> {
        let session = SessionId::from(session_id.to_owned());
        let store = self.read_session(&session)?;
        let item = store
            .interaction(id)
            .ok_or_else(|| inactive("Interaction is unavailable"))?;
        if item.source_session_id.as_ref() != Some(&session) {
            return Err(invalid("Interaction source Session differs"));
        }
        let project = item.project_id.clone();
        drop(store);
        self.process_durable_interaction(&project, id, response)?
            .ok_or_else(|| invalid("Interaction has no source Session history"))
    }

    pub(crate) fn process_durable_interaction(
        &self,
        project_id: &sdable_core::ProjectId,
        id: &str,
        response: Value,
    ) -> Result<Option<SessionEvent>, ErrorInput> {
        let store =
            self.read_scope(project_id, &sdable_core::session::SessionReadScope::Project)?;
        let item = store
            .interaction(id)
            .ok_or_else(|| inactive("Interaction is unavailable"))?;
        let payload: InteractionPayload =
            serde_json::from_value(item.payload.clone()).map_err(ErrorInput::from)?;
        payload.validate_response(&response)?;
        let ignored = response.get("cancelled").and_then(Value::as_bool) == Some(true)
            || response.get("action").and_then(Value::as_str) == Some("cancel");
        // Deferred declines are recorded without restarting the blocked workflow.
        let auto_continue = !ignored
            && (item.is_async_modal() || matches!(payload, InteractionPayload::Questions(_))
                || response["action"] == "accept");
        let result = if ignored {
            InteractionResult::Ignored
        } else {
            InteractionResult::Answered {
                response: response.clone(),
            }
        };
        let anchor = self.durable_response_anchor(&item)?;
        self.with_scope_owned(
            project_id,
            &sdable_core::session::SessionReadScope::Project,
            |store| {
                let mut next = store.clone();
                let saved = next.process_interaction(id, item.revision, result)?;
                // Replaying a historical answer must not create a new send intent.
                if auto_continue && item.result.is_none() && saved.continuation.is_none() {
                    next.record_interaction_continuation(
                        id,
                        sdable_core::session::InteractionContinuation {
                            command_id: Self::interaction_continuation_command(id),
                            turn_id: None,
                            error: None,
                        },
                    )?;
                }
                let event = if let Some(session) = item
                    .source_session_id
                    .as_ref()
                    .filter(|session| next.session(session).is_some())
                {
                    let fact = next.record_interaction_response(
                        id,
                        session,
                        item.origin_turn_id.as_ref(),
                        crate::agent_runtime::capabilities::interaction_kind(&payload),
                        item.payload,
                        response,
                        anchor
                            .as_ref()
                            .map(|(assistant, part)| (assistant.as_str(), part.as_str())),
                    )?;
                    Some(crate::agent_runtime::capabilities::interaction_event(
                        &next, &fact.fact,
                    )?)
                } else {
                    None
                };
                let published = item
                    .source_session_id
                    .as_ref()
                    .and_then(|source| next.session(source))
                    .zip(
                        next.interaction(id)
                            .and_then(|current| project(&current, &next).ok()),
                    );
                store.persist(next)?;
                if let Some((owner, request)) = published {
                    self.notify_interaction_change(&owner, request);
                }
                Ok(event)
            },
        )
    }

    pub(crate) fn withdraw_durable_interaction(
        &self,
        session_id: &str,
        turn_id: &str,
        id: &str,
    ) -> Result<Value, ErrorInput> {
        if !self.interaction_turn_active(session_id, turn_id)? {
            return Err(agents::tool_rejection(
                "Withdrawal requires the source Session's active Turn",
            ));
        }
        let invocation = agents::current_tool_invocation().ok_or_else(|| {
            agents::tool_rejection("Withdrawal requires an authenticated invocation")
        })?;
        if invocation.session_id != session_id {
            return Err(agents::tool_rejection(
                "Withdrawal invocation source differs",
            ));
        }
        let session = SessionId::from(session_id.to_owned());
        self.with_session_owned(&session, |store| {
            let item = store
                .interaction(id)
                .ok_or_else(|| agents::tool_rejection("Interaction is unavailable"))?;
            if item
                .source_call
                .as_ref()
                .map(|source| source.invocation_id.as_str())
                != Some(invocation.invocation_id.as_str())
            {
                return Err(agents::tool_rejection(
                    "Withdrawal requires the request's original invocation",
                ));
            }
            if item.kind == InteractionKind::DefinitionRevision {
                return Err(agents::tool_rejection(
                    "Definition proposal withdrawal requires its dedicated business handler",
                ));
            }
            let mut next = store.clone();
            next.withdraw_interaction(id, &session, item.revision)?;
            let published = next.session(&session).zip(
                next.interaction(id)
                    .and_then(|current| project(&current, &next).ok()),
            );
            store.persist(next)?;
            if let Some((owner, request)) = published {
                self.notify_interaction_change(&owner, request);
            }
            Ok(serde_json::json!({"interactionId":id,"status":"withdrawn"}))
        })
    }

    pub(crate) fn observe_interaction_delivery(
        &self,
        source: &SessionId,
        turn: &TurnId,
        result: &Value,
    ) -> Result<(), ErrorInput> {
        let Some(answers) = result
            .get("data")
            .and_then(|data| data.get("humanInteractions"))
            .and_then(Value::as_array)
        else {
            return Ok(());
        };
        self.with_session_owned(source, |store| {
            let mut next = store.clone();
            let mut changed = false;
            for answer in answers {
                let Some(id) = answer.get("interactionId").and_then(Value::as_str) else {
                    continue;
                };
                let Some(item) = next.interaction(id) else {
                    return Err(invalid("Delivered interaction is unavailable"));
                };
                if item.source_session_id.as_ref() != Some(source)
                    || serde_json::to_value(item.kind).map_err(ErrorInput::from)? != answer["kind"]
                    || item.payload != answer["request"]
                    || serde_json::to_value(&item.result).map_err(ErrorInput::from)?
                        != answer["result"]
                {
                    return Err(invalid(
                        "Delivered answer differs from its persisted source",
                    ));
                }
                if item.delivered_to_turn_id.is_none() {
                    next.record_interaction_delivery(id, turn)?;
                    changed = true;
                }
            }
            if changed {
                store.persist(next)?;
            }
            Ok(())
        })
    }

    #[cfg(test)]
    pub(crate) fn interaction_answers(&self, session: &SessionId) -> Result<Value, ErrorInput> {
        self.project_interaction_answers(session, false)
    }

    pub(crate) fn undelivered_interaction_answers(
        &self,
        session: &SessionId,
    ) -> Result<Value, ErrorInput> {
        self.project_interaction_answers(session, true)
    }

    pub(crate) fn interaction_answer_projection(
        item: &SessionInteraction,
    ) -> Result<Value, ErrorInput> {
        let payload: InteractionPayload =
            serde_json::from_value(item.payload.clone()).map_err(ErrorInput::from)?;
        payload.validate()?;
        if kind(&payload)? != item.kind {
            return Err(invalid("Stored interaction kind differs from its payload"));
        }
        if item.result.is_none() {
            return Err(invalid("Interaction has no saved result"));
        }
        Ok(
            serde_json::json!({"interactionId":item.interaction_id,"kind":item.kind,"request":item.payload,"result":item.result}),
        )
    }

    pub(crate) fn interaction_continuation_command(id: &str) -> String {
        use sha2::{Digest, Sha256};
        format!("interaction-continue:{:x}", Sha256::digest(id.as_bytes()))
    }

    pub(crate) fn prepare_interaction_continuation(
        input: &mut sdable_core::session_context::AgentInput,
        continuation: Option<&SessionInteraction>,
    ) -> Result<(), ErrorInput> {
        if let Some(item) = continuation
            && Self::is_ordinary_continuation(item, &input.user_message)?
        {
            let exact = Self::interaction_answer_projection(item)?;
            let mut answers = input
                .context
                .get("humanInteractions")
                .and_then(serde_json::Value::as_array)
                .cloned()
                .unwrap_or_default();
            answers.retain(|answer| answer["interactionId"] != exact["interactionId"]);
            answers.push(exact);
            input.context["humanInteractions"] = serde_json::Value::Array(answers);
            input.user_message = format!(
                "{}{}",
                Self::CONTINUATION_REFERENCE_PREFIX,
                item.interaction_id
            );
        }
        Ok(())
    }

    const CONTINUATION_REFERENCE_PREFIX: &str =
        "Continue from the Human's saved request and result in humanInteractions.\nInteraction: ";

    pub(crate) fn ordinary_continuation_content(
        item: &SessionInteraction,
    ) -> Result<Option<String>, ErrorInput> {
        if !matches!(
            item.kind,
            InteractionKind::Questions | InteractionKind::Form | InteractionKind::Url
        ) {
            return Ok(None);
        }
        Self::interaction_answer_projection(item)?;
        let payload: InteractionPayload = serde_json::from_value(item.payload.clone())?;
        let body = match item.result.as_ref().expect("validated saved result") {
            InteractionResult::Answered { response } => {
                payload.validate_response(response)?;
                payload.history(response).0
            }
            InteractionResult::Ignored => "未作答。".into(),
            InteractionResult::Withdrawn => "请求已撤回，未作答。".into(),
        };
        Ok(Some(body))
    }

    pub(crate) fn is_ordinary_continuation(
        item: &SessionInteraction,
        content: &str,
    ) -> Result<bool, ErrorInput> {
        let Some(body) = Self::ordinary_continuation_content(item)? else {
            return Ok(false);
        };
        Ok(body == content)
    }

    fn project_interaction_answers(
        &self,
        session: &SessionId,
        undelivered: bool,
    ) -> Result<Value, ErrorInput> {
        let store = self.read_session(session)?;
        Self::project_interaction_answers_from(&store, session, undelivered)
    }

    pub(crate) fn interaction_answers_from(
        &self,
        store: &SessionStore,
        session: &SessionId,
    ) -> Result<Value, ErrorInput> {
        Self::project_interaction_answers_from(store, session, false)
    }

    fn project_interaction_answers_from(
        store: &SessionStore,
        session: &SessionId,
        undelivered: bool,
    ) -> Result<Value, ErrorInput> {
        let answers = store
            .interactions_for_session(session)
            .into_iter()
            .filter(|item| {
                item.kind != InteractionKind::DefinitionRevision
                    && item.result.is_some()
                    && item.result != Some(InteractionResult::Withdrawn)
                    && (!undelivered || item.delivered_to_turn_id.is_none())
            })
            .map(|item| Self::interaction_answer_projection(&item))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(serde_json::json!(answers))
    }
}

#[cfg(test)]
#[path = "durable_interaction_tests.rs"]
mod tests;
