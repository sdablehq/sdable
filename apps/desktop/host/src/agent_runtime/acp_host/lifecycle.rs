use super::*;

impl AcpHost {
    #[cfg(test)]
    pub(in crate::agent_runtime) fn cached_bridge_for_test(
        &self,
        session_id: &str,
    ) -> Option<Arc<AcpMcpBridge>> {
        self.bridges.lock().unwrap().get(session_id).cloned()
    }

    pub(in crate::agent_runtime) fn release_completed_runtime_indexes(
        &self,
        session_id: &str,
        server: &Arc<AcpServer>,
        servers: &mut BTreeMap<String, Arc<AcpServer>>,
    ) -> Result<bool, ErrorInput> {
        if !servers
            .get(session_id)
            .is_some_and(|current| Arc::ptr_eq(current, server))
            || !server.process.is_settled()
            || server.process.retained_for_commit()
        {
            return Ok(false);
        }
        let mut bridges = self
            .bridges
            .lock()
            .map_err(|_| "ACP bridge map lock poisoned")?;
        bridges.remove(session_id);
        servers.remove(session_id);
        Ok(true)
    }

    pub(in crate::agent_runtime) fn close_session(
        &self,
        session_id: &str,
    ) -> Result<(), ErrorInput> {
        let mut sessions = self
            .sessions
            .lock()
            .map_err(|_| "ACP session map lock poisoned")?;
        let Some(record) = sessions.get(session_id) else {
            return Ok(());
        };
        let server = self
            .servers
            .lock()
            .map_err(|_| "ACP server map lock poisoned")?
            .get(session_id)
            .cloned()
            .ok_or("ACP session owner unavailable; registration retained")?;
        if server.process.retained_for_commit() {
            return Err(
                "ACP idle owner still holds disconnect commit; Session registration retained"
                    .into(),
            );
        }
        if !server.process.is_settled() {
            server.close_session(&record.provider_session_id)?;
        }
        sessions.remove(session_id);
        Ok(())
    }

    #[cfg(test)]
    pub(in crate::agent_runtime) fn stop_session_runtime(
        &self,
        session_id: &str,
    ) -> Result<(), ErrorInput> {
        self.owners.stop_session(session_id, |_| Ok(()))?;
        self.release_closed_sessions(&[session_id.to_owned()])?;
        self.owners.finish_session_close(&[session_id.to_owned()])
    }

    pub(in crate::agent_runtime) fn release_closed_sessions(
        &self,
        session_ids: &[String],
    ) -> Result<(), ErrorInput> {
        let mut sessions = self
            .sessions
            .lock()
            .map_err(|_| "ACP session map lock poisoned")?;
        let mut servers = self
            .servers
            .lock()
            .map_err(|_| "ACP server map lock poisoned")?;
        let closed = servers
            .iter()
            .filter(|(session, server)| {
                session_ids.contains(session)
                    && server.process.is_settled()
                    && !server.process.retained_for_commit()
            })
            .map(|(key, server)| (key.clone(), Arc::clone(server)))
            .collect::<Vec<_>>();
        for (session, server) in closed {
            if self.release_completed_runtime_indexes(&session, &server, &mut servers)? {
                sessions.remove(&session);
            }
        }
        Ok(())
    }
}
