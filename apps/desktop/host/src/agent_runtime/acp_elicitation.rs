use super::acp_permission::AcpPermissionRoute;
use super::capabilities::{FormArgs, InteractionPayload, UrlArgs};
use super::*;
use sdable_core::error::{ErrorInput, ErrorScope};
use std::sync::Condvar;

const RESPONSE_TIMEOUT: Duration = Duration::from_secs(600);

mod schema;

fn invalid(message: impl Into<String>) -> ErrorInput {
    ErrorScope::named("agentInteractionInvalid")
        .message(message)
        .into()
}
fn inactive() -> ErrorInput {
    ErrorScope::named("agentInteractionInactive")
        .message("Native elicitation is no longer active")
        .into()
}

fn parse(params: &Value) -> Result<InteractionPayload, ErrorInput> {
    if params.get("requestId").is_some()
        || params
            .get("sessionId")
            .and_then(Value::as_str)
            .is_none_or(str::is_empty)
    {
        return Err(invalid(
            "This client supports elicitation only in an active Session",
        ));
    }
    let message = params
        .get("message")
        .and_then(Value::as_str)
        .ok_or_else(|| invalid("Elicitation message is missing"))?
        .to_owned();
    let payload = match params.get("mode").and_then(Value::as_str).unwrap_or("form") {
        "form" => {
            let schema = params
                .get("requestedSchema")
                .cloned()
                .ok_or_else(|| invalid("Elicitation schema is missing"))?;
            InteractionPayload::Form(FormArgs {
                message,
                requested_schema: schema::form(schema)?,
            })
        }
        "url" => {
            if params
                .get("elicitationId")
                .and_then(Value::as_str)
                .is_none_or(str::is_empty)
            {
                return Err(invalid("URL elicitation requires elicitationId"));
            }
            InteractionPayload::Url(UrlArgs {
                message,
                url: params
                    .get("url")
                    .and_then(Value::as_str)
                    .ok_or_else(|| invalid("URL is missing"))?
                    .to_owned(),
            })
        }
        _ => return Err(invalid("Unsupported native elicitation mode")),
    };
    payload.validate()?;
    Ok(payload)
}

#[derive(Default)]
struct State {
    settled: bool,
    callback: Option<agents::AgentPermissionCancellation>,
}
struct Pending {
    id: Value,
    session: String,
    url_id: Option<String>,
    route: AcpPermissionRoute,
    payload: InteractionPayload,
    state: Mutex<State>,
    wake: Condvar,
}
#[derive(Clone)]
pub(super) struct AcpElicitationRegistry {
    stdin: Arc<Mutex<Option<ChildStdin>>>,
    pending: Arc<Mutex<BTreeMap<String, Arc<Pending>>>>,
    seen: Arc<Mutex<BTreeSet<String>>>,
    url_ids: Arc<Mutex<BTreeMap<String, String>>>,
}
impl AcpElicitationRegistry {
    pub(super) fn new(stdin: Arc<Mutex<Option<ChildStdin>>>) -> Self {
        Self {
            stdin,
            pending: Arc::default(),
            seen: Arc::default(),
            url_ids: Arc::default(),
        }
    }
    fn write(&self, id: Value, result: Result<Value, ErrorInput>) -> Result<(), ErrorInput> {
        let response = match result {
            Ok(value) => json!({"jsonrpc":"2.0","id":id,"result":value}),
            Err(error) => {
                json!({"jsonrpc":"2.0","id":id,"error":{"code":-32602,"message":error.as_error().to_string()}})
            }
        };
        let mut input = self.stdin.lock().map_err(|_| inactive())?;
        agents::write_rpc(input.as_mut().ok_or_else(inactive)?, response).map_err(|error| {
            ErrorScope::named("agentInteractionDelivery")
                .capture(error)
                .into()
        })
    }
    fn finish(&self, key: &str, entry: &Arc<Pending>, response: Value) -> Result<(), ErrorInput> {
        let admission = entry.route.admission.lock().map_err(|_| inactive())?;
        if admission.is_none() {
            return Err(inactive());
        }
        entry.payload.validate_response(&response)?;
        let mut state = entry.state.lock().map_err(|_| inactive())?;
        if state.settled {
            return Err(inactive());
        }
        state.settled = true;
        let callback = state.callback.take();
        entry.wake.notify_all();
        drop(state);
        self.pending.lock().map_err(|_| inactive())?.remove(key);
        if let Some(id) = &entry.url_id {
            self.url_ids
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .remove(id);
        }
        let mut response = response;
        if response.get("content").is_some_and(Value::is_null) {
            response.as_object_mut().unwrap().remove("content");
        }
        let result = self.write(entry.id.clone(), Ok(response));
        // Closing a still-open URL modal can synchronously call this responder again.
        drop(admission);
        if let Some(callback) = callback {
            callback();
        }
        if let Err(error) = &result {
            let _ = entry.route.failures.send(error.clone());
        }
        result
    }
    fn cancel(&self, key: &str, entry: &Arc<Pending>) {
        let callback = {
            let mut state = entry
                .state
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if state.settled {
                return;
            }
            state.settled = true;
            entry.wake.notify_all();
            state.callback.take()
        };
        self.pending
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .remove(key);
        if let Some(id) = &entry.url_id {
            self.url_ids
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .remove(id);
        }
        if let Some(callback) = callback {
            callback();
        }
        if let Err(error) = self.write(entry.id.clone(), Ok(json!({"action":"cancel"}))) {
            let _ = entry.route.failures.send(error);
        }
    }
    pub(super) fn dispatch(&self, rpc: &Value, route: Option<AcpPermissionRoute>, replaying: bool) {
        self.dispatch_with_timeout(rpc, route, replaying, RESPONSE_TIMEOUT);
    }
    #[expect(
        clippy::disallowed_methods,
        reason = "The pending elicitation owns this bounded timer, wakes it on settlement, and receives timer failures through its original route."
    )]
    fn dispatch_with_timeout(
        &self,
        rpc: &Value,
        route: Option<AcpPermissionRoute>,
        replaying: bool,
        timeout: Duration,
    ) {
        let Some(id) = rpc.get("id").cloned() else {
            return;
        };
        let parsed = rpc
            .get("params")
            .ok_or_else(|| invalid("Missing elicitation params"))
            .and_then(parse);
        let payload = match parsed {
            Ok(payload) => payload,
            Err(error) => {
                let _ = self.write(id, Err(error));
                return;
            }
        };
        let Some(route) = route.filter(|route| route.elicitation_handler.is_some() && !replaying)
        else {
            let _ = self.write(id, Ok(json!({"action":"cancel"})));
            return;
        };
        let key = id.to_string();
        let admission = route
            .admission
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if admission.is_none() {
            let _ = self.write(id, Ok(json!({"action":"cancel"})));
            return;
        }
        if !self
            .seen
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(key.clone())
        {
            let _ = self.write(id, Err(invalid("Duplicated elicitation request identity")));
            return;
        }
        let url_id = matches!(payload, InteractionPayload::Url(_))
            .then(|| rpc["params"]["elicitationId"].as_str().unwrap().to_owned());
        if let Some(url_id) = &url_id {
            let mut ids = self
                .url_ids
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if ids.contains_key(url_id) {
                drop(ids);
                let _ = self.write(id, Err(invalid("Duplicated outstanding URL elicitationId")));
                return;
            }
            ids.insert(url_id.clone(), key.clone());
        }
        let entry = Arc::new(Pending {
            id,
            url_id,
            session: rpc["params"]["sessionId"].as_str().unwrap().into(),
            route: route.clone(),
            payload: payload.clone(),
            state: Mutex::default(),
            wake: Condvar::new(),
        });
        self.pending
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(key.clone(), entry.clone());
        drop(admission);
        let registry = self.clone();
        let response_key = key.clone();
        let response_entry = entry.clone();
        let request = agents::AgentElicitationRequest {
            payload: serde_json::to_value(payload).unwrap(),
            tool_call_id: rpc
                .pointer("/params/toolCallId")
                .and_then(Value::as_str)
                .filter(|id| !id.is_empty())
                .map(str::to_owned),
        };
        let handler = route.elicitation_handler.as_ref().unwrap();
        match handler(
            request,
            Box::new(move |response| registry.finish(&response_key, &response_entry, response)),
        ) {
            Ok(callback) => {
                let mut state = entry
                    .state
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                if state.settled {
                    drop(state);
                    callback();
                    return;
                }
                state.callback = Some(callback);
            }
            Err(error) => {
                let _ = route.failures.send(error);
                self.cancel(&key, &entry);
                return;
            }
        }
        let registry = self.clone();
        let timer_entry = entry.clone();
        let timer_key = key.clone();
        let spawned = thread::Builder::new()
            .name("acpElicitationExpiry".into())
            .spawn(move || {
                let entry = timer_entry;
                let key = timer_key;
                let outcome = crate::response::unwind::sync(
                    "acpElicitationExpiry",
                    std::panic::AssertUnwindSafe(|| {
                        let state = entry
                            .state
                            .lock()
                            .unwrap_or_else(std::sync::PoisonError::into_inner);
                        let (state, _) = entry
                            .wake
                            .wait_timeout_while(state, timeout, |state| !state.settled)
                            .unwrap_or_else(std::sync::PoisonError::into_inner);
                        let expired = !state.settled;
                        drop(state);
                        if expired {
                            registry.cancel(&key, &entry);
                        }
                    }),
                );
                if let Err(error) = outcome {
                    let _ = entry.route.failures.send(error.into());
                }
            });
        if let Err(error) = spawned {
            let _ = route.failures.send(
                ErrorScope::named("agentInteractionDelivery")
                    .capture(ErrorInput::source(error))
                    .into(),
            );
            self.cancel(&key, &entry);
        }
    }
    pub(super) fn complete_url(&self, elicitation_id: &str) {
        let key = self
            .url_ids
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(elicitation_id)
            .cloned();
        let Some(key) = key else { return };
        let entry = self
            .pending
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(&key)
            .cloned();
        if let Some(entry) = entry {
            let _ = self.finish(&key, &entry, json!({"action":"accept"}));
        }
    }

    pub(super) fn has_pending(&self, id: &Value) -> bool {
        self.pending
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .contains_key(&id.to_string())
    }

    pub(super) fn cancel_request(&self, id: &Value) {
        let key = id.to_string();
        let entry = self
            .pending
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(&key)
            .cloned();
        if let Some(entry) = entry {
            self.cancel(&key, &entry);
        }
    }
    pub(super) fn cancel_session(&self, session: &str) {
        let pending: Vec<_> = self
            .pending
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .iter()
            .filter(|(_, item)| item.session == session)
            .map(|(key, item)| (key.clone(), item.clone()))
            .collect();
        for (key, item) in pending {
            self.cancel(&key, &item);
        }
    }
    pub(super) fn cancel_all(&self) {
        let pending = self
            .pending
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        for (key, item) in pending {
            self.cancel(&key, &item);
        }
    }
}

#[cfg(test)]
mod tests;
