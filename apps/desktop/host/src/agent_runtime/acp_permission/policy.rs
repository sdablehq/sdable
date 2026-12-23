use super::*;

pub(in crate::agent_runtime) fn sdable_mcp_tool_identity(
    update: &Value,
    provider: AcpProviderId,
) -> Option<(&str, &str)> {
    provider_definition(provider)
        .local
        .mcp_tool_identity(update)
}

pub(in crate::agent_runtime) fn take_sdable_mcp_permission(
    request: &Value,
    provider: AcpProviderId,
    pending_sdable_mcp_calls: &mut BTreeMap<ToolCallKey, String>,
) -> Option<String> {
    if !provider_definition(provider).local.mcp_approval(request) {
        return None;
    }
    pending_sdable_mcp_calls.remove(&ToolCallKey::from_permission(request)?)
}

pub(in crate::agent_runtime) struct InteractionRoutes<'a> {
    pub replaying: &'a Mutex<BTreeSet<String>>,
    pub handlers: &'a Mutex<BTreeMap<String, AcpPermissionRoute>>,
    pub provider: AcpProviderId,
    pub capabilities: &'a Mutex<ConnectionCapabilities>,
}

impl InteractionRoutes<'_> {
    fn replaying(&self, session: &str) -> bool {
        self.replaying
            .lock()
            .map_or(true, |sessions| sessions.contains(session))
    }

    pub(in crate::agent_runtime) fn resolve(
        &self,
        request: &Value,
    ) -> (Option<AcpPermissionRoute>, bool) {
        let Some(session) = request.pointer("/params/sessionId").and_then(Value::as_str) else {
            return (None, false);
        };
        let replaying = self.replaying(session);
        let route = self
            .handlers
            .lock()
            .ok()
            .and_then(|routes| routes.get(session).cloned());
        (route, replaying)
    }

    pub(in crate::agent_runtime) fn observe(&self, session: &str, update: &Value) {
        if self.replaying(session) {
            return;
        }
        let Ok(routes) = self.handlers.lock() else {
            return;
        };
        let Some(route) = routes.get(session) else {
            return;
        };
        route.observe_native_tool(session, update, self.provider);
        if let Some((call_id, tool)) = sdable_mcp_tool_identity(update, self.provider)
            && let Ok(mut matrix) = self.capabilities.lock()
            && matrix.observe(
                ConnectionCapability::McpIdentity,
                "session/update: adapter-validated MCP tool identity",
            )
        {
            route.record_mcp_call(session, call_id, tool);
        }
    }
}
