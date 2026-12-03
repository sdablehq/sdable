use super::*;
use sdable_core::ProjectId;

pub(super) struct DraftReservation {
    project: ProjectId,
    permission: agents::AgentPermissionMode,
}

impl AcpHost {
    pub(in crate::agent_runtime) fn prepare_draft_transport(
        &self,
        project: &ProjectId,
        session: &str,
        permission: agents::AgentPermissionMode,
    ) -> Result<bool, ErrorInput> {
        let mut drafts = self
            .draft_transports
            .lock()
            .map_err(|_| "Draft transport lock poisoned")?;
        if let Some(previous) = drafts.get(session) {
            if previous.permission == permission {
                return Ok(false);
            }
            self.detach_draft_server(session)?;
            drafts.remove(session);
        } else if self.servers.lock()
            .map_err(|_| "ACP server map lock poisoned")?.contains_key(session) {
            return Ok(false);
        }
        self.acquire_server_for_owner(session, &self.config.default_model, permission, true)?;
        drafts.insert(
            session.to_owned(),
            DraftReservation {
                project: project.clone(),
                permission,
            },
        );
        Ok(true)
    }

    pub(in crate::agent_runtime) fn acquire_turn_server(
        &self,
        session: &str,
        model: &str,
        permission: agents::AgentPermissionMode,
    ) -> Result<(Arc<AcpServer>, bool), ErrorInput> {
        Self::require_turn_permission(session, permission)?;
        let mut drafts = self
            .draft_transports
            .lock()
            .map_err(|_| "Draft transport lock poisoned")?;
        if let Some(draft) = drafts.remove(session) {
            let prepared = self.servers.lock().map_err(|_| "ACP server map lock poisoned")?
                .get(session).cloned();
            if draft.permission == permission
                && let Some(server) = prepared
                && server.is_alive()
                && self.owners.claim_draft(&server.process).is_ok()
            {
                return Ok((server, true));
            }
            self.detach_draft_server(session)?;
        }
        self.acquire_session_server(session, model, permission)
    }

    pub(in crate::agent_runtime) fn discard_draft_transports(
        &self,
        project: &ProjectId,
        draft: Option<(&str, agents::AgentPermissionMode)>,
    ) -> Result<(), ErrorInput> {
        let mut drafts = self
            .draft_transports
            .lock()
            .map_err(|_| "Draft transport lock poisoned")?;
        let keys: Vec<_> = drafts
            .iter()
            .filter(|(key, owner)| {
                &owner.project == project
                    && draft.is_none_or(|(id, permission)| {
                        id == key.as_str() && owner.permission == permission
                    })
            })
            .map(|(key, _)| key.clone())
            .collect();
        for key in keys {
            self.detach_draft_server(&key)?;
            drafts.remove(&key);
        }
        Ok(())
    }

    fn detach_draft_server(&self, key: &str) -> Result<(), ErrorInput> {
        let server = {
            let mut servers = self.servers.lock().map_err(|_| "ACP server map lock poisoned")?;
            let server = servers.remove(key);
            server
        };
        if let Some(server) = server {
            server.process.retire_unclaimed();
        }
        Ok(())
    }
}

impl super::super::SessionController {
    pub(crate) fn prepare_draft_transport(
        &self,
        project: &ProjectId,
        adapter: &str,
        session: &str,
        permission: agents::AgentPermissionMode,
    ) -> Result<bool, ErrorInput> {
        let host = self
            .runtime
            .acp
            .lock()
            .map_err(|_| "ACP Host map lock poisoned")?
            .get(adapter)
            .cloned()
            .ok_or("Agent ACP Host was not prepared")?;
        host.prepare_draft_transport(project, session, permission)
    }

    pub(crate) fn discard_draft_transports(
        &self,
        project: &ProjectId,
        draft: Option<(&str, agents::AgentPermissionMode)>,
    ) -> Result<(), ErrorInput> {
        for host in self.runtime.runtime_hosts()? {
            host.discard_draft_transports(project, draft)?;
        }
        Ok(())
    }
}
