use super::*;

enum CloseScope {
    Session,
    Draft,
    Connection,
}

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
        self.close_owned_session(session_id, CloseScope::Session)
    }

    pub(super) fn close_draft_session(&self, session_id: &str) -> Result<(), ErrorInput> {
        self.close_owned_session(session_id, CloseScope::Draft)
    }

    pub(in crate::agent_runtime) fn retire_session_connection(
        &self,
        session_id: &str,
    ) -> Result<(), ErrorInput> {
        self.close_owned_session(session_id, CloseScope::Connection)
    }

    fn close_owned_session(&self, session_id: &str, scope: CloseScope) -> Result<(), ErrorInput> {
        let discard_draft = matches!(scope, CloseScope::Draft);
        let (server, provider) = {
            let mut drafts = self
                .draft_transports
                .lock()
                .map_err(|_| "Draft transport lock poisoned")?;
            if discard_draft && !drafts.contains_key(session_id) {
                return Ok(());
            }
            let sessions = self
                .sessions
                .lock()
                .map_err(|_| "ACP session map lock poisoned")?;
            let provider = sessions
                .get(session_id)
                .map(|record| record.provider_session_id.clone());
            let mut servers = self
                .servers
                .lock()
                .map_err(|_| "ACP server map lock poisoned")?;
            let Some(server) = servers.get(session_id).cloned() else {
                return if provider.is_some() {
                    Err("ACP session owner unavailable; registration retained".into())
                } else {
                    Ok(())
                };
            };
            if let Some(reservation) = drafts.get_mut(session_id) {
                reservation.releasing = true;
            }
            if discard_draft && provider.is_none() {
                // Unopened drafts have no native identity to acknowledge. Keep their
                // asynchronous retirement under the existing process owner.
                self.bridges
                    .lock()
                    .map_err(|_| "ACP bridge map lock poisoned")?
                    .remove(session_id);
                servers.remove(session_id);
                drafts.remove(session_id);
                server.process.retire_unclaimed();
                return Ok(());
            }
            (server, provider)
        };
        if server.process.retained_for_commit() {
            return Err(
                "ACP idle owner still holds disconnect commit; Session registration retained"
                    .into(),
            );
        }

        // Drafts and incomplete acquisitions may own a connection without a published Session.
        // Only the process owner can prove that all of those resources have been released.
        // A replacement connection needs proof that the old writer exited,
        // including when the peer has no session/close capability.
        let retire = matches!(scope, CloseScope::Connection)
            || !server.process.is_session_owned()
            || server.acquisition_failed.load(Ordering::Acquire);
        if !server.process.is_settled() {
            match provider.as_deref() {
                Some(id) if !retire => server.close_session(id)?,
                _ => server.process.request_normal_close()?,
            }
        }

        // Never hold shared indexes across a provider round trip. The original reply
        // cannot retire a replacement published while waiting for confirmation.
        let mut drafts = self
            .draft_transports
            .lock()
            .map_err(|_| "Draft transport lock poisoned")?;
        let mut sessions = self
            .sessions
            .lock()
            .map_err(|_| "ACP session map lock poisoned")?;
        let mut servers = self
            .servers
            .lock()
            .map_err(|_| "ACP server map lock poisoned")?;
        if !servers
            .get(session_id)
            .is_some_and(|current| Arc::ptr_eq(current, &server))
            || sessions
                .get(session_id)
                .map(|r| r.provider_session_id.as_str())
                != provider.as_deref()
            || server.process.retained_for_commit()
        {
            return Err("ACP Session owner changed during release; registration retained".into());
        }
        if retire || provider.is_none() || server.process.is_settled() {
            if !self.release_completed_runtime_indexes(session_id, &server, &mut servers)? {
                return Err("ACP instance release is incomplete; indexes retained".into());
            }
            drafts.remove(session_id);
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
        let mut drafts = self
            .draft_transports
            .lock()
            .map_err(|_| "Draft transport lock poisoned")?;
        let mut sessions = self
            .sessions
            .lock()
            .map_err(|_| "ACP session map lock poisoned")?;
        let mut servers = self
            .servers
            .lock()
            .map_err(|_| "ACP server map lock poisoned")?;
        for session in session_ids {
            let Some(server) = servers.get(session).cloned() else {
                continue;
            };
            if !self.release_completed_runtime_indexes(session, &server, &mut servers)? {
                return Err(ErrorInput::message(format!(
                    "ACP instance {} has unfinished release or idle commit work; indexes retained",
                    server.process.instance_id
                )));
            }
            drafts.remove(session);
            sessions.remove(session);
        }
        Ok(())
    }
}
