pub(super) mod policy;
use super::connection_capabilities::{ConnectionCapabilities, ConnectionCapability};
use super::*;
use agent_transport::acp::ToolCallKey;
use policy::take_sdable_mcp_permission;
use sdable_core::error::{ErrorInput, ErrorScope};

#[derive(Clone)]
pub(super) struct AcpPermissionRoute {
    pub(super) handler: agents::AgentPermissionHandler,
    pub(super) elicitation_handler: Option<agents::AgentElicitationHandler>,
    pub(super) failures: mpsc::Sender<ErrorInput>,
    pub(super) turn_surface: Option<Arc<super::capabilities::TurnSurface>>,
    pub(super) admission: Arc<Mutex<Option<BTreeMap<ToolCallKey, String>>>>,
    observed_mcp: Arc<Mutex<BTreeMap<ToolCallKey, Value>>>,
}

impl AcpPermissionRoute {
    pub(super) fn new(
        handler: agents::AgentPermissionHandler,
        failures: mpsc::Sender<ErrorInput>,
        turn_surface: Option<Arc<super::capabilities::TurnSurface>>,
    ) -> Self {
        Self {
            handler,
            elicitation_handler: None,
            failures,
            turn_surface,
            admission: Arc::new(Mutex::new(Some(BTreeMap::new()))),
            observed_mcp: Arc::new(Mutex::new(BTreeMap::new())),
        }
    }

    pub(super) fn record_mcp_call(&self, session_id: &str, call_id: &str, tool: &str) {
        if self
            .turn_surface
            .as_ref()
            .is_some_and(|surface| !surface.publishes(tool))
        {
            return;
        }
        if let Ok(mut admission) = self.admission.lock()
            && let Some(calls) = admission.as_mut()
        {
            calls.insert(ToolCallKey::new(session_id, call_id), tool.to_owned());
        }
    }

    pub(super) fn observe_native_tool(
        &self,
        session: &str,
        update: &Value,
        provider: AcpProviderId,
    ) {
        let Some((id, observed)) = provider_definition(provider)
            .local
            .observe_native_tool_update(update)
        else {
            return;
        };
        let Ok(admission) = self.admission.lock() else {
            return;
        };
        if admission.is_some()
            && let Ok(mut calls) = self.observed_mcp.lock()
        {
            calls
                .entry(ToolCallKey::new(session, &id))
                .or_insert(observed);
        }
    }

    fn take_observed_mcp(&self, session: &str, request: &Value) -> Option<Value> {
        let id = request.get("toolCallId")?.as_str()?;
        self.observed_mcp
            .lock()
            .ok()?
            .remove(&ToolCallKey::new(session, id))
    }

    fn retire(&self) {
        *self
            .admission
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = None;
        if let Ok(mut calls) = self.observed_mcp.lock() {
            calls.clear();
        }
    }
}

struct PendingPermission {
    session_id: String,
    id: Value,
    request: agents::AgentPermissionRequest,
    route: AcpPermissionRoute,
    state: Mutex<PendingState>,
}

#[derive(Default)]
struct PendingState {
    settled: bool,
    cancelled: bool,
    callback: Option<agents::AgentPermissionCancellation>,
}

#[derive(Clone)]
pub(super) struct AcpPermissionRegistry {
    pending: Arc<Mutex<BTreeMap<String, Arc<PendingPermission>>>>,
    stdin: Arc<Mutex<Option<ChildStdin>>>,
    routes: Arc<Mutex<BTreeMap<String, AcpPermissionRoute>>>,
}

impl AcpPermissionRegistry {
    pub(super) fn new(
        stdin: Arc<Mutex<Option<ChildStdin>>>,
        routes: Arc<Mutex<BTreeMap<String, AcpPermissionRoute>>>,
    ) -> Self {
        Self {
            pending: Arc::new(Mutex::new(BTreeMap::new())),
            stdin,
            routes,
        }
    }

    fn write_response(
        &self,
        id: Value,
        response: agents::AgentPermissionResponse,
    ) -> Result<(), ErrorInput> {
        let result = (|| {
            let input = &mut *self.stdin.lock().map_err(|_| "ACP stdin lock poisoned")?;
            agents::write_rpc(
                input.as_mut().ok_or("ACP connection is closing")?,
                json!({ "jsonrpc": "2.0", "id": id, "result": { "outcome": response } }),
            )
        })();
        result.map_err(|error| {
            ErrorScope::named("agentInteractionDelivery")
                .capture(error)
                .into()
        })
    }

    fn write_protocol_error(&self, id: Value, error: &ErrorInput) {
        if let Ok(mut input) = self.stdin.lock()
            && let Some(stdin) = input.as_mut()
        {
            let _ = agents::write_rpc(
                stdin,
                json!({
                    "jsonrpc": "2.0", "id": id,
                    "error": { "code": -32602, "message": error.as_error().to_string() }
                }),
            );
        }
    }

    fn complete(
        &self,
        key: &str,
        entry: &Arc<PendingPermission>,
        response: agents::AgentPermissionResponse,
    ) -> Result<(), ErrorInput> {
        let admission = entry.route.admission.lock().map_err(|_| {
            ErrorScope::named("agentInteractionInactive")
                .message("ACP permission route admission lock poisoned")
        })?;
        if admission.is_none() {
            return Err(ErrorScope::named("agentInteractionInactive")
                .message("ACP permission Turn is no longer accepting responses")
                .into());
        }
        let mut state = entry.state.lock().map_err(|_| {
            ErrorScope::named("agentInteractionInactive")
                .message("ACP permission completion lock poisoned")
        })?;
        if state.settled {
            return Err(ErrorScope::named("agentInteractionInactive")
                .message("ACP permission request is no longer active")
                .into());
        }
        if let Err(error) = entry.request.validate_response(&response) {
            drop(state);
            drop(admission);
            let error: ErrorInput = ErrorScope::named("agentPermissionProtocol")
                .capture(error)
                .into();
            let _ = entry.route.failures.send(error.clone());
            self.cancel_key(key, entry);
            return Err(error);
        }
        state.settled = true;
        drop(state);
        if let Ok(mut pending) = self.pending.lock() {
            pending.remove(key);
        }
        let result = self.write_response(entry.id.clone(), response);
        if let Err(error) = &result {
            let _ = entry.route.failures.send(error.clone());
        }
        result
    }

    pub(super) fn dispatch(
        &self,
        rpc: &Value,
        route: Option<AcpPermissionRoute>,
        provider: AcpProviderId,
        replaying: bool,
        connection_capabilities: &Mutex<ConnectionCapabilities>,
    ) {
        let Some(id) = rpc
            .get("id")
            .filter(|id| id.is_string() || id.is_number())
            .cloned()
        else {
            return;
        };
        let session_id = rpc.pointer("/params/sessionId").and_then(Value::as_str);
        let mut matrix = match connection_capabilities.lock() {
            Ok(matrix) => matrix,
            Err(_) => {
                let error = ErrorScope::named("agentPermissionProtocol")
                    .message("Connection capability lock poisoned");
                if let Some(route) = route {
                    let _ = route.failures.send(error.clone().into());
                }
                self.write_protocol_error(id, &error.into());
                return;
            }
        };
        let mut external_codex_mcp = false;
        let parsed = rpc
            .get("params")
            .cloned()
            .ok_or_else(|| ErrorInput::from("ACP permission params are missing"))
            .and_then(|mut params| {
                let object = params
                    .as_object_mut()
                    .ok_or("ACP permission params must be an object")?;
                object.remove("sessionId");
                serde_json::from_value::<agents::AgentPermissionRequest>(params)
                    .map_err(ErrorInput::source)
            });
        let request = match parsed.and_then(|mut request| {
            request.validate()?;
            provider_definition(provider)
                .local
                .validate_permission_request(&request)?;
            let local = provider_definition(provider).local;
            let identity = local
                .permission_tool_identity(&request)
                .filter(|_| {
                    !replaying
                        && session_id.is_some_and(|id| !id.is_empty())
                        && route.is_some()
                        && matrix.observe(
                            ConnectionCapability::McpIdentity,
                            "session/request_permission: adapter-validated MCP tool identity",
                        )
                })
                .map(str::to_owned);
            if let Some(call) = request.tool_call.as_object_mut() {
                call.remove("name");
                if let Some(identity) = identity {
                    call.insert("name".into(), json!(identity));
                }
            }
            if local.mcp_approval(rpc)
                && !replaying
                && let (Some(route), Some(session)) = (route.as_ref(), session_id)
                && let Some(observed) = route.take_observed_mcp(session, &request.tool_call)
            {
                external_codex_mcp = local.apply_observed_native_tool(&observed, &mut request);
            }
            local.normalize_permission_options(&mut request.options);
            let options = local.permission_options(&request);
            let presentation = local.permission_presentation(&request);
            if let Some(meta) = request
                .additional
                .get_mut("_meta")
                .and_then(Value::as_object_mut)
            {
                meta.remove("sdablePermissionOptions");
                meta.remove("sdablePermissionPresentation");
            }
            if let Some(options) = options {
                request
                    .additional
                    .entry("_meta")
                    .or_insert_with(|| json!({}))["sdablePermissionOptions"] = options;
            }
            if let Some(presentation) = presentation {
                request
                    .additional
                    .entry("_meta")
                    .or_insert_with(|| json!({}))["sdablePermissionPresentation"] = presentation;
            }
            Ok(request)
        }) {
            Ok(request) if session_id.is_some() => request,
            Ok(_) => {
                self.write_protocol_error(
                    id,
                    &ErrorScope::named("agentPermissionProtocol")
                        .message("ACP permission sessionId is missing")
                        .into(),
                );
                return;
            }
            Err(error) => {
                let error: ErrorInput = ErrorScope::named("agentPermissionProtocol")
                    .capture(error)
                    .into();
                if let Some(route) = route {
                    let _ = route.failures.send(error.clone());
                }
                self.write_protocol_error(id, &error);
                return;
            }
        };
        if replaying {
            if let Err(error) = self.write_response(id, agents::AgentPermissionResponse::Cancelled)
                && let Some(route) = route
            {
                let _ = route.failures.send(error);
            }
            return;
        }
        let Some(route) = route else {
            let _ = self.write_response(id, agents::AgentPermissionResponse::Cancelled);
            return;
        };
        let mut admission = match route.admission.lock() {
            Ok(admission) => admission,
            Err(_) => {
                let error = ErrorScope::named("agentInteractionInactive")
                    .message("ACP permission route admission lock poisoned");
                let _ = route.failures.send(error.clone().into());
                self.write_protocol_error(id, &error.into());
                return;
            }
        };
        let Some(calls) = admission.as_mut() else {
            if let Err(error) = self.write_response(id, agents::AgentPermissionResponse::Cancelled)
            {
                let _ = route.failures.send(error);
            }
            return;
        };
        if provider_definition(provider).local.mcp_approval(rpc) && !external_codex_mcp {
            let tool = matrix
                .supports(ConnectionCapability::McpIdentity)
                .then(|| take_sdable_mcp_permission(rpc, provider, calls))
                .flatten();
            let Some(tool) = tool else {
                super::permission::record_permission_decision(
                    route.turn_surface.as_deref(),
                    &request,
                    None,
                    "deniedUncorrelated",
                );
                drop(admission);
                if let Err(error) =
                    self.write_response(id, agents::AgentPermissionResponse::Cancelled)
                {
                    let _ = route.failures.send(error);
                }
                return;
            };
            let Some(option) = request
                .options
                .iter()
                .find(|option| option.kind == "allow_once")
            else {
                let error: ErrorInput = ErrorScope::named("agentPermissionProjection")
                    .message(format!(
                        "Published tool {tool} was offered no allow-once permission option"
                    ))
                    .into();
                let error = error.context(format!(
                    "turnId={}",
                    route
                        .turn_surface
                        .as_ref()
                        .map_or("", |surface| surface.turn_id.as_str())
                ));
                super::permission::record_permission_decision(
                    route.turn_surface.as_deref(),
                    &request,
                    Some(&tool),
                    "publishedWithoutAllowOnce",
                );
                let _ = route.failures.send(error.clone());
                drop(admission);
                self.write_protocol_error(id, &error);
                return;
            };
            super::permission::record_permission_decision(
                route.turn_surface.as_deref(),
                &request,
                Some(&tool),
                "satisfiedPublished",
            );
            let response = agents::AgentPermissionResponse::Selected {
                option_id: option.option_id.clone(),
            };
            drop(admission);
            if let Err(error) = self.write_response(id, response) {
                let _ = route.failures.send(error);
            }
            return;
        }
        let key = id.to_string();
        let entry = Arc::new(PendingPermission {
            session_id: session_id.unwrap().to_string(),
            id: id.clone(),
            request: request.clone(),
            route: route.clone(),
            state: Mutex::new(PendingState::default()),
        });
        let inserted = self.pending.lock().ok().is_some_and(|mut pending| {
            if pending.contains_key(&key) {
                return false;
            }
            pending.insert(key.clone(), Arc::clone(&entry));
            true
        });
        if !inserted {
            let error: ErrorInput = ErrorScope::named("agentPermissionProtocol")
                .message("ACP permission request ID is duplicated")
                .into();
            let _ = route.failures.send(error.clone());
            self.write_protocol_error(id, &error);
            return;
        }
        drop(admission);
        drop(matrix);
        let registry = self.clone();
        let response_key = key.clone();
        let response_entry = Arc::clone(&entry);
        let responder: agents::AgentPermissionResponder =
            Box::new(move |response| registry.complete(&response_key, &response_entry, response));
        match (route.handler)(request, responder) {
            Ok(callback) => {
                let call_now = match entry.state.lock() {
                    Ok(state) if state.cancelled => true,
                    Ok(mut state) if !state.settled => {
                        state.callback = Some(callback);
                        return;
                    }
                    _ => false,
                };
                if call_now {
                    callback();
                }
            }
            Err(error) => {
                let _ = route.failures.send(error.clone());
                self.cancel_key(&key, &entry);
            }
        }
    }

    fn cancel_key(&self, key: &str, entry: &Arc<PendingPermission>) {
        let callback = match entry.state.lock() {
            Ok(mut state) if !state.settled => {
                state.settled = true;
                state.cancelled = true;
                state.callback.take()
            }
            _ => return,
        };
        if let Ok(mut pending) = self.pending.lock() {
            pending.remove(key);
        }
        if let Some(callback) = callback {
            callback();
        }
        if let Err(error) =
            self.write_response(entry.id.clone(), agents::AgentPermissionResponse::Cancelled)
        {
            let _ = entry.route.failures.send(error);
        }
    }

    pub(super) fn has_pending(&self, id: &Value) -> bool {
        self.pending
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .contains_key(&id.to_string())
    }

    pub(super) fn cancel_request(&self, id: &Value) -> bool {
        let key = id.to_string();
        let entry = self
            .pending
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(&key)
            .cloned();
        let Some(entry) = entry else { return false };
        self.cancel_key(&key, &entry);
        true
    }

    pub(super) fn cancel_session(&self, session_id: &str) {
        if let Some(route) = self
            .routes
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(session_id)
        {
            route.retire();
        }
        let entries = self
            .pending
            .lock()
            .map(|pending| {
                pending
                    .iter()
                    .filter(|(_, entry)| entry.session_id == session_id)
                    .map(|(key, entry)| (key.clone(), Arc::clone(entry)))
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        for (key, entry) in entries {
            self.cancel_key(&key, &entry);
        }
    }

    pub(super) fn cancel_all(&self) {
        for route in self
            .routes
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .values()
        {
            route.retire();
        }
        let entries = self
            .pending
            .lock()
            .map(|pending| {
                pending
                    .iter()
                    .map(|(key, entry)| (key.clone(), Arc::clone(entry)))
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        for (key, entry) in entries {
            self.cancel_key(&key, &entry);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request() -> Value {
        json!({
            "jsonrpc":"2.0", "id":99, "method":"session/request_permission",
            "params": {
                "sessionId":"s1", "toolCall":{"toolCallId":"t1"},
                "options":[
                    {"optionId":"turn", "name":"Turn", "kind":"allow_once"},
                    {"optionId":"session", "name":"Session", "kind":"allow_once"}
                ]
            }
        })
    }

    fn reviewer_surface() -> super::super::capabilities::TurnSurface {
        use super::super::capabilities::{
            ApprovalPolicy, ResidualApproval, RoleIdentity, TurnSurface,
        };
        TurnSurface {
            role_identity: RoleIdentity::Reviewer,
            role_contract_revision: 1,
            turn_id: sdable_core::session::TurnId::from("turn".to_owned()),
            published_tools: Arc::from(vec!["sdable_submit_evidence_review".to_owned()]),
            approval: ApprovalPolicy {
                residual: ResidualApproval::Deny,
            },
            permission_mode: agents::AgentPermissionMode::RequestApproval,
            instructions: "review",
            mcp_launcher: None,
            digest: "digest".to_owned(),
        }
    }

    #[test]
    fn surface_correlates_only_published_mcp_calls() {
        let (failures, _) = mpsc::channel();
        let route = AcpPermissionRoute::new(
            Arc::new(|_, _| unreachable!("correlation alone does not require the handler")),
            failures,
            Some(Arc::new(reviewer_surface())),
        );
        route.record_mcp_call("s1", "published", "sdable_submit_evidence_review");
        route.record_mcp_call("s1", "unpublished", "sdable_request_ready");
        let admission = route.admission.lock().unwrap();
        let calls = admission.as_ref().unwrap();
        assert!(calls.contains_key(&ToolCallKey::new("s1", "published")));
        assert!(!calls.contains_key(&ToolCallKey::new("s1", "unpublished")));
    }

    #[test]
    fn wrong_option_fails_closed_and_cancels_host_registration() {
        let registry = AcpPermissionRegistry::new(
            Arc::new(Mutex::new(None)),
            Arc::new(Mutex::new(BTreeMap::new())),
        );
        let (responder_sender, responder_receiver) = mpsc::channel();
        let (failure_sender, failure_receiver) = mpsc::channel();
        let cancelled = Arc::new(AtomicBool::new(false));
        let cancellation_flag = Arc::clone(&cancelled);
        let route = AcpPermissionRoute::new(
            Arc::new(move |_, responder| {
                responder_sender.send(responder).unwrap();
                let flag = Arc::clone(&cancellation_flag);
                Ok(Box::new(move || flag.store(true, Ordering::Release)))
            }),
            failure_sender,
            None,
        );
        registry.dispatch(
            &request(),
            Some(route),
            AcpProviderId::Codex,
            false,
            &Mutex::new(ConnectionCapabilities::default()),
        );
        let responder = responder_receiver.recv().unwrap();
        let error = responder(agents::AgentPermissionResponse::Selected {
            option_id: "foreign".into(),
        })
        .unwrap_err();
        assert!(error.as_error().to_string().contains("foreign"));
        assert!(cancelled.load(Ordering::Acquire));
        assert!(
            failure_receiver
                .recv()
                .unwrap()
                .as_error()
                .to_string()
                .contains("foreign")
        );
    }

    #[test]
    fn response_write_error_reaches_original_turn_without_replaying_answer() {
        let registry = AcpPermissionRegistry::new(
            Arc::new(Mutex::new(None)),
            Arc::new(Mutex::new(BTreeMap::new())),
        );
        let (responder_sender, responder_receiver) = mpsc::channel();
        let (failure_sender, failure_receiver) = mpsc::channel();
        let route = AcpPermissionRoute::new(
            Arc::new(move |_, responder| {
                responder_sender.send(responder).unwrap();
                Ok(Box::new(|| {}))
            }),
            failure_sender,
            None,
        );
        registry.dispatch(
            &request(),
            Some(route),
            AcpProviderId::Codex,
            false,
            &Mutex::new(ConnectionCapabilities::default()),
        );
        let responder = responder_receiver.recv().unwrap();
        let error = responder(agents::AgentPermissionResponse::Selected {
            option_id: "session".into(),
        })
        .unwrap_err();
        assert!(error.as_error().to_string().contains("closing"));
        let turn_failure = failure_receiver.recv().unwrap();
        assert_eq!(
            error.as_error().to_string(),
            turn_failure.as_error().to_string()
        );
        assert!(std::ptr::eq(error.as_error(), turn_failure.as_error()));
        assert!(registry.pending.lock().unwrap().is_empty());
    }

    #[test]
    fn cancelled_request_rejects_late_answer() {
        let registry = AcpPermissionRegistry::new(
            Arc::new(Mutex::new(None)),
            Arc::new(Mutex::new(BTreeMap::new())),
        );
        let (responder_sender, responder_receiver) = mpsc::channel();
        let (failure_sender, _) = mpsc::channel();
        let cancelled = Arc::new(AtomicBool::new(false));
        let cancellation_flag = Arc::clone(&cancelled);
        let route = AcpPermissionRoute::new(
            Arc::new(move |_, responder| {
                responder_sender.send(responder).unwrap();
                let flag = Arc::clone(&cancellation_flag);
                Ok(Box::new(move || flag.store(true, Ordering::Release)))
            }),
            failure_sender,
            None,
        );
        registry
            .routes
            .lock()
            .unwrap()
            .insert("s1".into(), route.clone());
        registry.dispatch(
            &request(),
            Some(route),
            AcpProviderId::Codex,
            false,
            &Mutex::new(ConnectionCapabilities::default()),
        );
        let responder = responder_receiver.recv().unwrap();
        registry.cancel_session("s1");
        assert!(cancelled.load(Ordering::Acquire));
        assert!(
            responder(agents::AgentPermissionResponse::Selected {
                option_id: "turn".into()
            })
            .is_err()
        );
        assert!(registry.pending.lock().unwrap().is_empty());
    }
}
