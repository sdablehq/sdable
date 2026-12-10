use super::*;
use sdable_core::ProjectId;

pub(super) struct DraftReservation {
    project: ProjectId,
    draft: String,
    permission: agents::AgentPermissionMode,
}

impl AcpHost {
    pub(in crate::agent_runtime) fn prepare_draft_transport(
        &self,
        project: &ProjectId,
        draft: &str,
        session: &str,
        permission: agents::AgentPermissionMode,
    ) -> Result<bool, ErrorInput> {
        {
            let mut drafts = self
                .draft_transports
                .lock()
                .map_err(|_| "Draft transport lock poisoned")?;
            if let Some(previous) = drafts.get(session) {
                if previous.permission == permission {
                    return Ok(false);
                }
            } else if self
                .servers
                .lock()
                .map_err(|_| "ACP server map lock poisoned")?
                .contains_key(session)
            {
                return Ok(false);
            }
            drafts.remove(session);
        }
        self.detach_draft_server(session)?;
        self.acquire_server_for_owner(session, &self.config.default_model, permission, true)?;
        self.draft_transports
            .lock()
            .map_err(|_| "Draft transport lock poisoned")?
            .insert(
                session.to_owned(),
                DraftReservation {
                    project: project.clone(),
                    draft: draft.to_owned(),
                    permission,
                },
            );
        Ok(true)
    }

    #[allow(clippy::too_many_arguments)]
    pub(in crate::agent_runtime) fn prepare_draft_model(
        &self,
        project: &ProjectId,
        draft: &str,
        session: &str,
        permission: agents::AgentPermissionMode,
        cwd: &Path,
        writable_roots: &[PathBuf],
        model: &str,
        name: String,
        description: Option<String>,
        is_default: bool,
    ) -> Result<(agents::AgentModelOption, bool), ErrorInput> {
        // Serialize preparation per Host so two model selections for the same draft
        // cannot both open a native transport and leave one unowned.
        let _preparing = self
            .draft_preparation
            .lock()
            .map_err(|_| "Draft preparation lock poisoned")?;
        self.prepare_draft_transport(project, draft, session, permission)?;
        let server = self
            .servers
            .lock()
            .map_err(|_| "ACP server map lock poisoned")?
            .get(session)
            .cloned()
            .ok_or("Prepared draft connection was not found")?;
        let existing = self
            .sessions
            .lock()
            .map_err(|_| "ACP Session lock poisoned")?
            .get(session)
            .map(|record| record.provider_session_id.clone());
        let bridge = existing
            .is_none()
            .then(|| {
                self.config
                    .mcp_launcher
                    .as_ref()
                    .map(|_| self.ensure_bridge(session))
                    .transpose()
            })
            .transpose()?
            .flatten();
        let prepared = provider_definition(self.config.provider)
            .local
            .read_draft_model_parameters(
                &server,
                existing.as_deref(),
                cwd,
                writable_roots,
                self.config.mcp_launcher.as_ref(),
                bridge.as_deref(),
                &self.config.default_model,
                model,
                name,
                description,
                is_default,
            )?;
        if let Some(provider_session_id) = prepared.provider_session_id {
            let record = AcpSessionRecord {
                cwd: cwd.to_path_buf(),
                permission_mode: permission,
                writable_roots: writable_roots.to_vec(),
                provider_session_id,
                mcp_bridged: bridge.is_some(),
                // The first Turn publishes its tool surface after admission; the prepared
                // session has no surface digest to compare yet.
                projection_digest: None,
                rework_handoff: None,
            };
            self.sessions
                .lock()
                .map_err(|_| "ACP Session lock poisoned")?
                .insert(session.to_owned(), record);
        }
        Ok((prepared.option, prepared.read_only))
    }

    pub(in crate::agent_runtime) fn claim_prepared_draft(
        &self,
        session: &str,
        permission: agents::AgentPermissionMode,
    ) -> Result<(), ErrorInput> {
        let reservation = self
            .draft_transports
            .lock()
            .map_err(|_| "Draft transport lock poisoned")?
            .get(session)
            .map(|reservation| reservation.permission);
        let Some(reserved_permission) = reservation else {
            return Ok(());
        };
        if reserved_permission != permission {
            self.draft_transports
                .lock()
                .map_err(|_| "Draft transport lock poisoned")?
                .remove(session);
            self.detach_draft_server(session)?;
            return Ok(());
        }
        let server = self
            .servers
            .lock()
            .map_err(|_| "ACP server map lock poisoned")?
            .get(session)
            .cloned();
        if let Some(server) = server {
            self.owners.claim_draft(&server.process)?;
        }
        self.draft_transports
            .lock()
            .map_err(|_| "Draft transport lock poisoned")?
            .remove(session);
        Ok(())
    }

    pub(in crate::agent_runtime) fn acquire_turn_server(
        &self,
        session: &str,
        model: &str,
        permission: agents::AgentPermissionMode,
    ) -> Result<(Arc<AcpServer>, bool), ErrorInput> {
        Self::require_turn_permission(session, permission)?;
        if self
            .draft_transports
            .lock()
            .map_err(|_| "Draft transport lock poisoned")?
            .contains_key(session)
        {
            self.claim_prepared_draft(session, permission)?;
            if let Some(server) = self
                .servers
                .lock()
                .map_err(|_| "ACP server map lock poisoned")?
                .get(session)
                .cloned()
                && server.is_alive()
            {
                return Ok((server, true));
            }
        }
        self.acquire_session_server(session, model, permission)
    }

    pub(in crate::agent_runtime) fn discard_draft_transports(
        &self,
        project: &ProjectId,
        draft: Option<&str>,
    ) -> Result<(), ErrorInput> {
        // Serialize with preparation. The page only releases after its in-flight
        // parameter queries settle, so this lock orders a release after the
        // preparation it must reclaim; a released draft stays preparable later.
        let _releasing = self
            .draft_preparation
            .lock()
            .map_err(|_| "Draft preparation lock poisoned")?;
        let keys: Vec<_> = self
            .draft_transports
            .lock()
            .map_err(|_| "Draft transport lock poisoned")?
            .iter()
            .filter(|(_, owner)| {
                &owner.project == project && draft.is_none_or(|id| owner.draft == id)
            })
            .map(|(key, _)| key.clone())
            .collect();
        for key in keys {
            self.draft_transports
                .lock()
                .map_err(|_| "Draft transport lock poisoned")?
                .remove(&key);
            self.detach_draft_server(&key)?;
        }
        Ok(())
    }

    fn detach_draft_server(&self, key: &str) -> Result<(), ErrorInput> {
        let record = self
            .sessions
            .lock()
            .map_err(|_| "ACP Session lock poisoned")?
            .remove(key);
        let server = self
            .servers
            .lock()
            .map_err(|_| "ACP server map lock poisoned")?
            .remove(key);
        let Some(server) = server else {
            return Ok(());
        };
        let closed = match (server.is_alive(), record) {
            (true, Some(record)) => server.close_session(&record.provider_session_id),
            _ => Ok(()),
        };
        server.process.retire_unclaimed();
        self.bridges
            .lock()
            .map_err(|_| "ACP bridge map lock poisoned")?
            .remove(key);
        if let Err(error) = closed {
            return Err(error.context("Prepared draft Session could not be closed normally"));
        }
        Ok(())
    }
}

impl super::super::SessionController {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn prepare_draft_model(
        &self,
        project: &ProjectId,
        adapter: &str,
        draft: &str,
        session: &str,
        permission: agents::AgentPermissionMode,
        cwd: &Path,
        writable_roots: &[PathBuf],
        model: &str,
        name: String,
        description: Option<String>,
        is_default: bool,
    ) -> Result<(agents::AgentModelOption, bool), ErrorInput> {
        let host = self
            .runtime
            .acp
            .lock()
            .map_err(|_| "ACP Host map lock poisoned")?
            .get(adapter)
            .cloned()
            .ok_or("Agent ACP Host was not prepared")?;
        host.prepare_draft_model(
            project,
            draft,
            session,
            permission,
            cwd,
            writable_roots,
            model,
            name,
            description,
            is_default,
        )
    }

    pub(crate) fn discard_draft_transports(
        &self,
        project: &ProjectId,
        adapter: Option<&str>,
        draft: Option<&str>,
    ) -> Result<(), ErrorInput> {
        match adapter {
            Some(adapter) => {
                if let Some(host) = self
                    .runtime
                    .acp
                    .lock()
                    .map_err(|_| "ACP Host map lock poisoned")?
                    .get(adapter)
                    .cloned()
                {
                    host.discard_draft_transports(project, draft)?;
                }
            }
            None => {
                for host in self.runtime.runtime_hosts()? {
                    host.discard_draft_transports(project, draft)?;
                }
            }
        }
        Ok(())
    }
}
