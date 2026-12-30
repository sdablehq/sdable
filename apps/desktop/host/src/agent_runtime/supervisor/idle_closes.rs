use super::*;
use crate::agent_runtime::acp_host::AcpSessionRuntimeSnapshot;
use crate::control_plane::project_handle::ProjectContinuation;
use std::sync::Weak;

#[derive(Clone)]
pub(in crate::agent_runtime) struct IdleSessionClose {
    pub(in crate::agent_runtime) session: String,
    pub(in crate::agent_runtime) project: ProjectId,
    pub(in crate::agent_runtime) continuation: ProjectContinuation,
    pub(in crate::agent_runtime) snapshot: AcpSessionRuntimeSnapshot,
    pub(in crate::agent_runtime) server: Arc<AcpServer>,
    host: Weak<AcpHost>,
}

impl IdleSessionClose {
    pub(in crate::agent_runtime) fn commit(
        &self,
        owners: &AcpProcessOwners,
        commit: impl FnOnce() -> Result<(), ErrorInput>,
    ) -> Result<(), ErrorInput> {
        if let Some(host) = self.host.upgrade() {
            host.complete_idle_close(&self.session, &self.snapshot.instance_id, commit)
        } else {
            owners.commit_idle_close(&self.session, &self.server.process, commit)
        }
    }
}

impl AgentRuntimeSupervisor {
    pub(in crate::agent_runtime) fn begin_idle_close(
        &self,
        host: &Arc<AcpHost>,
        session: &str,
        snapshot: &AcpSessionRuntimeSnapshot,
        selected_at: Instant,
        project: ProjectId,
        continuation: ProjectContinuation,
    ) -> Result<(), ErrorInput> {
        let hosts = self.acp.lock().map_err(|_| "ACP Host map lock poisoned")?;
        if !hosts.values().any(|current| Arc::ptr_eq(current, host)) {
            return Ok(());
        }
        let mut closes = self
            .idle_closes
            .lock()
            .map_err(|_| "ACP idle close index lock poisoned")?;
        let server = host.exact_server(session, &snapshot.instance_id)?;
        let result = host.begin_idle_close(session, &snapshot.instance_id, selected_at);
        if server.process.retained_for_commit() {
            closes
                .entry((session.to_owned(), snapshot.instance_id.clone()))
                .or_insert_with(|| IdleSessionClose {
                    session: session.to_owned(),
                    project,
                    continuation,
                    snapshot: snapshot.clone(),
                    server,
                    host: Arc::downgrade(host),
                });
        }
        result.map(|_| ())
    }

    pub(in crate::agent_runtime) fn idle_closes(
        &self,
    ) -> Result<Vec<IdleSessionClose>, ErrorInput> {
        Ok(self
            .idle_closes
            .lock()
            .map_err(|_| "ACP idle close index lock poisoned")?
            .values()
            .cloned()
            .collect())
    }

    pub(in crate::agent_runtime) fn forget_idle_close(
        &self,
        close: &IdleSessionClose,
    ) -> Result<(), ErrorInput> {
        let mut recent = self
            .recent_sessions
            .lock()
            .map_err(|_| "recent Session work ownership lock poisoned")?;
        if self
            .idle_closes
            .lock()
            .map_err(|_| "ACP idle close index lock poisoned")?
            .remove(&(close.session.clone(), close.snapshot.instance_id.clone()))
            .is_some()
        {
            recent.remove(&close.session);
            drop(recent);
            if let Some(host) = close.host.upgrade() {
                self.forget_idle_binding(&close.session, host)?;
            }
        }
        Ok(())
    }

    pub(in crate::agent_runtime) fn retains_idle_close(
        &self,
        close: &IdleSessionClose,
    ) -> Result<bool, ErrorInput> {
        Ok(self
            .idle_closes
            .lock()
            .map_err(|_| "ACP idle close index lock poisoned")?
            .contains_key(&(close.session.clone(), close.snapshot.instance_id.clone())))
    }
}
