use super::*;

impl AcpHost {
    pub(in crate::agent_runtime) fn ensure_bridge(
        &self,
        session_id: &str,
    ) -> Result<Arc<AcpMcpBridge>, ErrorInput> {
        let servers = self
            .servers
            .lock()
            .map_err(|_| "ACP server map lock poisoned")?;
        let mut bridges = self.bridges.lock().map_err(|_| {
            ErrorInput::message(format!(
                "{} MCP bridge lock poisoned",
                self.config.display_name
            ))
        })?;
        self.owners.admit_mcp_listener(Some(session_id), || {
            let server = servers.get(session_id);
            if let Some(server) = server {
                server.process.require_work()?;
            }
            if let Some(bridge) = bridges.get(session_id) {
                return Ok(Arc::clone(bridge));
            }
            let listener = {
                let mut listener = self
                    .mcp_listener
                    .lock()
                    .map_err(|_| "Provider MCP listener lock poisoned")?;
                if listener.as_ref().is_none_or(|owner| !owner.is_running()) {
                    *listener = Some(super::acp_mcp_bridge::ProviderMcpListener::start(
                        &self.config.adapter_id,
                    )?);
                }
                Arc::clone(listener.as_ref().expect("MCP listener was prepared"))
            };
            let bridge = Arc::new(AcpMcpBridge::attach(listener, session_id.to_string())?);
            if let Some(server) = server {
                server.process.install_bridge(Arc::clone(&bridge))?;
            }
            bridges.insert(session_id.to_string(), Arc::clone(&bridge));
            Ok(bridge)
        })
    }

    pub(in crate::agent_runtime) fn close_mcp_listener(
        &self,
        deadline: Instant,
        retry: bool,
    ) -> Result<(), ErrorInput> {
        let mut listener = self
            .mcp_listener
            .lock()
            .map_err(|_| "Provider MCP listener lock poisoned")?;
        if let Some(owner) = listener.as_ref() {
            owner.close_until(deadline, retry)?;
            *listener = None;
        }
        Ok(())
    }
}
