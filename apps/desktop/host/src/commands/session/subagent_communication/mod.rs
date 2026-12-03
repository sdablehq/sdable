use super::*;
mod steering;
use crate::agent_runtime::SessionController;
use sdable_core::error::ErrorInput;
use sdable_core::session::{
    AgentSession, AgentTurnStatus, DelegatedFact, DelegatedFactKind, ParentDeliveryState,
    QueueMessageState, SessionId, SessionStatus, SessionStore, TurnId,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::time::{Duration, Instant};
pub(super) use steering::steer_fact;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct MessageArgs {
    session_id: Option<String>,
    message: String,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct StopArgs {
    session_id: String,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct WaitArgs {
    session_ids: Vec<String>,
    #[serde(default = "default_timeout")]
    timeout_ms: u64,
}
fn default_timeout() -> u64 {
    1000
}

pub(super) fn append_tools(
    app: &tauri::AppHandle,
    state: &RegistryState,
    session: &AgentSession,
    turn_id: &TurnId,
    output_locale: sdable_core::session_context::OutputLocale,
    tools: &mut Vec<agents::DynamicTool>,
    selected: &[agents::ToolName],
) -> Result<(), ErrorInput> {
    let has = |tool: agents::SdableTool| selected.iter().any(|name| name.as_str() == tool.as_str());
    let is_child = session.parent_session_id.is_some();
    if has(if is_child {
        agents::SdableTool::MessageParent
    } else {
        agents::SdableTool::MessageSubagent
    }) {
        let app = app.clone();
        let controller = Arc::clone(&state.sessions);
        let owner = session.clone();
        let source_turn = turn_id.clone();
        tools.push(agents::DynamicTool {
        name: if is_child { agents::SdableTool::MessageParent } else { agents::SdableTool::MessageSubagent }.into(),
        description: if is_child {
            "Store a passive message for your parent Agent. Sdable preserves its source and identity. This does not grant Human approval or start a parent Turn. The parent observes it through its controlled wait or context."
        } else {
            "Store a passive message for a directly owned subagent. A stored message does not start a new Turn or claim immediate delivery. The child can read it through its Sdable context; explicitly follow up to start new work."
        }.into(),
        input_schema: if is_child {
            json!({"type":"object","additionalProperties":false,"required":["message"],"properties":{"message":{"type":"string","minLength":1,"maxLength":20000}}})
        } else {
            json!({"type":"object","additionalProperties":false,"required":["sessionId","message"],"properties":{"sessionId":{"type":"string"},"message":{"type":"string","minLength":1,"maxLength":20000}}})
        },
        effects: agents::ToolEffects::new(false, Some(false), Some(false), Some(false)),
        action_execution_id: None,
        handler: agents::tool_handler(move |value| {
            let args: MessageArgs = serde_json::from_value(value).map_err(|error| agents::tool_rejection(format!("Invalid tool arguments: {error}")))?;
            if args.message.trim().is_empty() || args.message.len() > 20000 {
                return Err(agents::tool_rejection("Message must contain 1 to 20000 bytes"));
            }
            let invocation = invocation(&owner.id)?;
            let (target, admitted) = controller.with_family_owned(&owner.id, |store| {
            validate_source(store, &owner.id, &source_turn)?;
            let target = message_target(store, &owner.id, args.session_id.as_deref())?;
            let mut next = store.clone();
            let admitted = next.record_delegated_message(&owner.id, &source_turn,
                &target, &invocation.invocation_id, &args.message).map_err(ErrorInput::source)?;
            if admitted.created { store.persist(next)?; }
            Ok((target, admitted))
            })?;
            controller.wake_session_turn_waits();
            let status = steer_fact(&app, &target, &admitted.fact.id, output_locale, false)?;
            Ok(json!({"sessionId":target,"messageId":admitted.fact.id,"sequence":admitted.fact.sequence,
                "status": status}))
        }),
    });
    }
    if has(agents::SdableTool::StopSubagent) {
        let controller = Arc::clone(&state.sessions);
        let owner = session.clone();
        let source_turn = turn_id.clone();
        tools.push(agents::DynamicTool {
        name: agents::SdableTool::StopSubagent.into(),
        description: "Request stopping one directly owned subagent. Agent history remains available only when the Agent can supply it. The returned status reports the actual Turn; acceptance does not imply the process has already stopped.".into(),
        input_schema: json!({"type":"object","additionalProperties":false,"required":["sessionId"],"properties":{"sessionId":{"type":"string"}}}),
        effects: agents::ToolEffects::new(false, Some(true), Some(false), Some(true)),
        action_execution_id: None,
        handler: agents::tool_handler(move |value| {
            let args: StopArgs = serde_json::from_value(value).map_err(|error| agents::tool_rejection(format!("Invalid tool arguments: {error}")))?;
            let invocation = invocation(&owner.id)?;
            let child_id = SessionId::from(args.session_id);
            let target = controller.with_family_owned(&owner.id, |store| {
                validate_source(store, &owner.id, &source_turn)?;
                let mut next = store.clone();
                let (target, created) = admit_stop(&mut next, &owner.id, &source_turn, &child_id, &invocation.invocation_id)?;
                if created { store.persist(next)?; }
                Ok(target)
            })?;
            if let Some(target) = &target {
                controller.cancel_exact_subagent_turn(&child_id, target)?;
            }
            let store = controller.read_family(&owner.id)?;
            let mut result = child_snapshot(&store, &owner.id, &child_id)?;
            drop(store);
            attach_child_history(&controller, &child_id, &mut result)?;
            result["targetTurnId"] = json!(target);
            Ok(result)
        }),
    });
    }
    if has(agents::SdableTool::WaitSubagents) {
        let controller = Arc::clone(&state.sessions);
        let owner = session.clone();
        let source_turn = turn_id.clone();
        tools.push(agents::DynamicTool {
        name: agents::SdableTool::WaitSubagents.into(),
        description: "Observe at most 30 seconds for a listed directly owned child to change state or request Human input, or for a new message or result from those children. Returns compact durable status, pending inputs and recent in-process Agent history with its availability. Observed pending inputs are not consumed: only actual Turn input delivery binds them. Status, timeout and cancellation never claim a delivery, clear content, start work or create a continuation. Other children are not treated as progress. Repeat a bounded wait if timedOut is true. This never starts work.".into(),
        input_schema: json!({"type":"object","additionalProperties":false,"required":["sessionIds"],"properties":{"sessionIds":{"type":"array","minItems":1,"maxItems":8,"uniqueItems":true,"items":{"type":"string"}},"timeoutMs":{"type":"integer","minimum":0,"maximum":30000}}}),
        effects: agents::ToolEffects::read_only(Some(false)),
        action_execution_id: None,
        handler: agents::tool_handler(move |value| wait_for_subagents(&controller, &owner.id, &source_turn, value)),
    });
    }
    Ok(())
}

pub(crate) fn wait_for_subagents(
    controller: &Arc<SessionController>,
    owner: &SessionId,
    source_turn: &TurnId,
    value: Value,
) -> Result<agents::ToolOutcome, ErrorInput> {
    invocation(owner)?;
    let args: WaitArgs = serde_json::from_value(value)
        .map_err(|error| agents::tool_rejection(format!("Invalid tool arguments: {error}")))?;
    if args.session_ids.is_empty() || args.session_ids.len() > 8 || args.timeout_ms > 30000 {
        return Err(agents::tool_rejection(
            "Wait requires 1 to 8 children and a timeout from 0 to 30000 ms",
        ));
    }
    let ids = args
        .session_ids
        .into_iter()
        .map(SessionId::from)
        .collect::<Vec<_>>();
    if ids.iter().collect::<std::collections::BTreeSet<_>>().len() != ids.len() {
        return Err(agents::tool_rejection(
            "Wait child identities must be unique",
        ));
    }
    let selected: std::collections::BTreeSet<SessionId> = ids.iter().cloned().collect();
    let request = agents::current_tool_request();
    let wake_owner = Arc::clone(controller);
    let _wait = request.as_ref().map(|request| {
        request.on_cancel(move || {
            wake_owner.wake_session_turn_waits();
        })
    });
    let deadline = Instant::now() + Duration::from_millis(args.timeout_ms);
    let (first_states, first_messages, first_human_input) = {
        let store = controller.read_family(owner)?;
        validate_source(&store, owner, source_turn)?;
        (
            ids.iter()
                .map(|id| child_snapshot(&store, owner, id))
                .collect::<Result<Vec<_>, _>>()?,
            message_facts_for_children(&store, owner, &selected),
            human_input_baseline(&store, owner)?,
        )
    };
    loop {
        if let Some(request) = &request {
            request.check()?;
        }
        let (mut snapshots, messages, finished, new_human_input) = {
            let store = controller.read_family(owner)?;
            validate_source(&store, owner, source_turn)?;
            let snapshots = ids
                .iter()
                .map(|id| child_snapshot(&store, owner, id))
                .collect::<Result<Vec<_>, _>>()?;
            let finished = snapshots.iter().any(|item| item["settled"] == true);
            let current_human_input = human_input_baseline(&store, owner)?;
            let new_human_input = human_input_arrived(&first_human_input, &current_human_input);
            (
                snapshots,
                message_facts_for_children(&store, owner, &selected),
                finished,
                new_human_input,
            )
        };
        let changed = snapshots != first_states || messages != first_messages;
        let mut needs_input = false;
        for (id, snapshot) in ids.iter().zip(snapshots.iter_mut()) {
            attach_child_history(controller, id, snapshot)?;
            if let Some(request) = controller.pending_interaction(id.as_str())? {
                snapshot["interaction"] =
                    serde_json::to_value(request).map_err(ErrorInput::from)?;
                needs_input = true;
            }
        }
        if finished || needs_input || changed || new_human_input || Instant::now() >= deadline {
            let pending = pending_inputs(controller, owner, source_turn, &selected)?;
            let timed_out = !finished && !needs_input && !changed && !new_human_input;
            return Ok(agents::ToolOutcome::success(
                if timed_out {
                    "The bounded wait elapsed; current child status is available and no new event was observed"
                } else {
                    "The wait completed with current child status; inspect each child result before continuing"
                },
                json!({
                    "subagents":snapshots,"messages":messages, "pendingInputs":pending,
                    "interruptedByHumanInput":new_human_input,
                    "timedOut": timed_out
                }),
            ));
        }
        let remaining = deadline.saturating_duration_since(Instant::now());
        controller.wait_for_session_turn_change(remaining.min(Duration::from_millis(250)))?;
    }
}

fn human_input_baseline(
    store: &SessionStore,
    parent: &SessionId,
) -> Result<Vec<(TurnId, u64, QueueMessageState)>, ErrorInput> {
    Ok(store
        .message_queue(parent)
        .map_err(sdable_core::error::ErrorInput::message)?
        .messages
        .into_iter()
        .filter(|message| {
            store.queued_message_source(parent, &message.turn_id)
                != sdable_core::session::SessionMessageSource::Delegated
        })
        .map(|message| (message.turn_id, message.revision, message.state))
        .collect())
}

fn human_input_arrived(
    before: &[(TurnId, u64, QueueMessageState)],
    current: &[(TurnId, u64, QueueMessageState)],
) -> bool {
    current.iter().any(|(id, revision, state)| {
        let prior = before.iter().find(|(prior_id, _, _)| prior_id == id);
        match prior {
            None => *state != QueueMessageState::Removed,
            Some((_, old_revision, QueueMessageState::Pending)) => {
                revision > old_revision && *state != QueueMessageState::Removed
            }
            Some(_) => false,
        }
    })
}

fn admit_stop(
    store: &mut SessionStore,
    parent: &SessionId,
    source_turn: &TurnId,
    child: &SessionId,
    invocation_id: &str,
) -> Result<(Option<TurnId>, bool), ErrorInput> {
    store
        .child_for_parent(parent, child)
        .map_err(ErrorInput::source)?;
    let id = format!(
        "delegation-stop:{}:{}:{invocation_id}",
        parent.as_str(),
        source_turn.as_str()
    );
    if let Some(prior) = store.delegated_fact(&id) {
        if prior.source_session_id != *parent
            || prior.source_turn_id != *source_turn
            || prior.target_session_id != *child
        {
            return Err(agents::tool_rejection(
                "Stop invocation already belongs to different input",
            ));
        }
        let DelegatedFactKind::StopRequested { target_turn_id } = prior.kind else {
            return Err(agents::tool_rejection(
                "Stop invocation belongs to another operation",
            ));
        };
        return Ok((target_turn_id, false));
    }
    let target = store
        .active_turn_for_session(child)
        .map(|turn| turn.id)
        .or_else(|| store.pending_delegated_followup_turn(child))
        .or_else(|| {
            store
                .subagent_is_active(child)
                .then(|| sdable_core::session::initial_delegated_turn_id(child))
        });
    let admitted = store
        .record_delegated_stop(parent, source_turn, child, invocation_id, target.clone())
        .map_err(ErrorInput::source)?;
    Ok((target, admitted.created))
}

fn invocation(owner: &SessionId) -> Result<agents::ToolInvocation, ErrorInput> {
    let invocation = agents::current_tool_invocation()
        .ok_or_else(|| agents::tool_rejection("Authenticated MCP invocation is required"))?;
    if invocation.session_id != owner.as_str() {
        return Err(agents::tool_rejection("Tool belongs to another Session"));
    }
    Ok(invocation)
}

fn validate_source(
    store: &SessionStore,
    owner: &SessionId,
    turn_id: &TurnId,
) -> Result<(), ErrorInput> {
    let session = store
        .session(owner)
        .ok_or_else(|| agents::tool_rejection("Source Session is unavailable"))?;
    let turn = store
        .turn(turn_id)
        .ok_or_else(|| agents::tool_rejection("Source Turn is unavailable"))?;
    if session.status == SessionStatus::Archived
        || turn.session_id != *owner
        || !matches!(
            turn.status,
            AgentTurnStatus::Starting | AgentTurnStatus::Running
        )
    {
        return Err(agents::tool_rejection(
            "Source Turn is no longer accepting subagent operations",
        ));
    }
    Ok(())
}

fn message_target(
    store: &SessionStore,
    source: &SessionId,
    requested: Option<&str>,
) -> Result<SessionId, ErrorInput> {
    let owner = store
        .session(source)
        .ok_or_else(|| agents::tool_rejection("Source Session is unavailable"))?;
    if let Some(parent) = owner.parent_session_id {
        if requested.is_some() {
            return Err(agents::tool_rejection(
                "A child may only address its bound parent",
            ));
        }
        store
            .child_for_parent(&parent, source)
            .map_err(ErrorInput::source)?;
        Ok(parent)
    } else {
        let child = SessionId::from(
            requested
                .ok_or_else(|| agents::tool_rejection("sessionId is required"))?
                .to_owned(),
        );
        store
            .child_for_parent(source, &child)
            .map_err(ErrorInput::source)?;
        Ok(child)
    }
}

pub(super) fn child_snapshot(
    store: &SessionStore,
    parent: &SessionId,
    child: &SessionId,
) -> Result<Value, ErrorInput> {
    let session = store
        .child_for_parent(parent, child)
        .map_err(ErrorInput::source)?;
    let active = store.active_turn_for_session(child);
    let latest = store
        .turns_for_session(child)
        .into_iter()
        .max_by_key(|turn| turn.started_at_ms);
    let settled = !store.subagent_is_active(child)
        && (latest
            .as_ref()
            .is_some_and(|turn| turn.status.is_terminal())
            || session.last_error.is_some());
    let turn = active.or(latest);
    Ok(json!({
        "sessionId":child,"agent":session.adapter,"model":session.model,
        "status":session.status,"lastError":session.last_error,
        "turn":turn.map(|turn| json!({"id":turn.id,"status":turn.status,"phase":turn.phase,"outcome":turn.outcome,"error":turn.error})),
        "settled":settled,"pendingFollowup":store.has_pending_delegated_followup(child)
    }))
}

pub(super) fn attach_child_history(
    controller: &agent_runtime::SessionController,
    child: &SessionId,
    result: &mut Value,
) -> Result<(), ErrorInput> {
    let (messages, history) = controller.history_messages(child.as_str())?;
    let start = messages.len().saturating_sub(6);
    result["messages"] = json!(&messages[start..]);
    result["history"] = serde_json::to_value(history).map_err(ErrorInput::from)?;
    Ok(())
}

fn delegated_receipt(store: &SessionStore, fact: &DelegatedFact) -> (Option<TurnId>, bool, bool) {
    match &fact.kind {
        DelegatedFactKind::Message { .. } => {
            let message = store.pending_delegated_message(&fact.id);
            let claimed = message
                .as_ref()
                .and_then(|message| message.claimed_by_turn_id.clone());
            let settled = message
                .as_ref()
                .is_some_and(|message| message.content.is_none());
            let uncertain = !settled
                && claimed.as_ref().is_some_and(|turn| {
                    store
                        .turn(turn)
                        .is_none_or(|turn| turn.status.is_terminal())
                });
            (claimed, settled, uncertain)
        }
        DelegatedFactKind::Result { child_turn_id, .. } => {
            let delivery = store.parent_delivery(&TurnId::from(format!(
                "subagent-result:{}",
                child_turn_id.as_str()
            )));
            (
                delivery
                    .as_ref()
                    .and_then(|delivery| delivery.claimed_by_turn_id.clone()),
                delivery
                    .as_ref()
                    .is_some_and(|delivery| delivery.state == ParentDeliveryState::Settled),
                delivery
                    .as_ref()
                    .is_some_and(|delivery| delivery.state == ParentDeliveryState::Uncertain),
            )
        }
        DelegatedFactKind::StopRequested { .. } => (None, false, false),
    }
}

fn delegated_delivery_projection(
    store: &SessionStore,
    fact: &DelegatedFact,
) -> (Option<TurnId>, Option<&'static str>) {
    let (target_turn, settled, uncertain) = delegated_receipt(store, fact);
    if matches!(fact.kind, DelegatedFactKind::StopRequested { .. }) {
        return (None, None);
    }
    let receipt = store.queued_message(&fact.target_session_id, &TurnId::from(fact.id.clone()));
    let status = match receipt.map(|receipt| receipt.state) {
        Some(QueueMessageState::Steering) => "steeringRequested",
        Some(QueueMessageState::Dispatched) => "delivered",
        Some(QueueMessageState::Uncertain) => "deliveryUncertain",
        Some(_) | None if uncertain => "deliveryUncertain",
        Some(_) | None if settled => "delivered",
        Some(_) | None => "storedForFollowup",
    };
    (target_turn, Some(status))
}

fn fact_projection(store: &SessionStore, fact: sdable_core::session::DelegatedFact) -> Value {
    let mut value = json!(fact);
    let (target_turn, status) = delegated_delivery_projection(store, &fact);
    value["targetTurnId"] = json!(target_turn);
    value["steeringState"] = json!(status);
    value
}

pub(super) fn message_facts(store: &SessionStore, session: &SessionId) -> Vec<Value> {
    let mut facts = store.delegated_facts_for_target(session);
    facts.sort_by_key(|fact| fact.sequence);
    facts
        .into_iter()
        .rev()
        .take(32)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .map(|fact| fact_projection(store, fact))
        .collect()
}

fn message_facts_for_children(
    store: &SessionStore,
    session: &SessionId,
    children: &std::collections::BTreeSet<SessionId>,
) -> Vec<Value> {
    let mut facts: Vec<_> = store
        .delegated_facts_for_target(session)
        .into_iter()
        .filter(|fact| children.contains(&fact.source_session_id))
        .collect();
    facts.sort_by_key(|fact| fact.sequence);
    facts
        .into_iter()
        .rev()
        .take(32)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .map(|fact| fact_projection(store, fact))
        .collect()
}

fn pending_inputs(
    controller: &agent_runtime::SessionController,
    session: &SessionId,
    turn: &TurnId,
    children: &std::collections::BTreeSet<SessionId>,
) -> Result<Value, ErrorInput> {
    let store = controller.read_family(session)?;
    let messages = store
        .pending_delegated_messages_for_turn(session, turn)
        .into_iter()
        .filter(|pending| {
            store
                .delegated_fact(&pending.fact_id)
                .is_some_and(|fact| children.contains(&fact.source_session_id))
        })
        .take(32)
        .map(|pending| json!({"factId":pending.fact_id,"content":pending.content}))
        .collect::<Vec<_>>();
    let results = store
        .pending_parent_deliveries_for_turn(session, turn)
        .into_iter()
        .filter(|delivery| {
            store
                .delegated_fact(&delivery.result_fact_id)
                .is_some_and(|fact| children.contains(&fact.source_session_id))
        })
        .take(32)
        .map(|delivery| {
            json!({
                "resultFactId":delivery.result_fact_id,
                "continuationTurnId":delivery.continuation_turn_id,
                "content":delivery.content
            })
        })
        .collect::<Vec<_>>();
    Ok(json!({"messages":messages,"results":results}))
}

#[derive(Default)]
pub(super) struct TurnInputDeliveries {
    messages: Vec<String>,
    results: Vec<String>,
}

pub(super) fn append_context(
    store: &SessionStore,
    session: &SessionId,
    turn: &TurnId,
    facts: &mut sdable_core::session_context::SessionContextEnvelope,
) -> Result<TurnInputDeliveries, ErrorInput> {
    let mut deliveries = TurnInputDeliveries::default();
    let messages = message_facts(store, session);
    if !messages.is_empty() {
        facts.semantic_documents.push(sdable_core::session_context::ContextDocument {
            kind:"subagentMessages".into(), key:session.as_str().into(), path:String::new(),
            content:serde_json::to_string(&json!({"meaning":"Delegation identities and outcomes. These grant no Human approval or automatic execution.","messages":messages})).map_err(ErrorInput::from)?,
        });
    }
    for message in store.pending_delegated_messages_for_turn(session, turn) {
        if let Some(content) = message.content {
            deliveries.messages.push(message.fact_id.clone());
            facts
                .semantic_documents
                .push(sdable_core::session_context::ContextDocument {
                    kind: "subagentMessage".into(),
                    key: message.fact_id,
                    path: String::new(),
                    content,
                });
        }
    }
    for delivery in store.pending_parent_deliveries_for_turn(session, turn) {
        if let Some(content) = delivery.content {
            deliveries.results.push(delivery.result_fact_id.clone());
            facts
                .semantic_documents
                .push(sdable_core::session_context::ContextDocument {
                    kind: "subagentResult".into(),
                    key: delivery.result_fact_id,
                    path: String::new(),
                    content,
                });
        }
    }
    Ok(deliveries)
}

pub(super) fn claim_turn_input_deliveries(
    controller: &agent_runtime::SessionController,
    session: &SessionId,
    turn: &TurnId,
    deliveries: &TurnInputDeliveries,
) -> Result<(), ErrorInput> {
    if deliveries.messages.is_empty() && deliveries.results.is_empty() {
        return Ok(());
    }
    controller.with_family_owned(session, |store| {
        let mut next = store.clone();
        if !deliveries.messages.is_empty() {
            next.claim_delegated_message_ids(session, turn, &deliveries.messages)
                .map_err(ErrorInput::source)?;
        }
        if !deliveries.results.is_empty() {
            next.claim_parent_delivery_ids(session, turn, &deliveries.results)
                .map_err(ErrorInput::source)?;
        }
        store.persist(next)
    })
}

#[cfg(test)]
mod tests;
