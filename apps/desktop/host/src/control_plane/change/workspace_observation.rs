use super::*;
use crate::control_plane::resource_access::ResourceUse;
use sdable_core::authority::{Stage, WorkspaceState};

impl ChangeController {
    pub(crate) fn borrow_workspace(
        &self,
        project: &ProjectId,
        change: &ChangeId,
    ) -> Result<Option<ResourceUse>, ErrorInput> {
        self.workspace_access
            .try_use(&(project.clone(), change.clone()))
    }

    pub(crate) fn observe_workspace(
        &self,
        project: &ProjectId,
        change: &ChangeId,
    ) -> Result<Option<ResourceUse>, ErrorInput> {
        let Some(usage) = self.borrow_workspace(project, change)? else {
            return Ok(None);
        };
        let authority = self.authority.read_owned(project, |repository| {
            repository
                .change_snapshot(project, change)
                .map_err(ErrorInput::from)
        })?;
        let record = authority
            .changes()
            .find(|record| &record.id == change && &record.project_id == project)
            .ok_or_else(|| {
                sdable_core::authority::AuthorityError::ChangeNotFound(change.clone())
            })?;
        let accepting = authority
            .accept_progress(change)
            .is_some_and(|progress| !progress.done);
        if accepting
            || authority.pending_cleanup(change).is_some()
            || matches!(record.stage, Stage::Done | Stage::Cancelled)
            || record.workspace.state == WorkspaceState::Removed
        {
            return Ok(None);
        }
        Ok(Some(usage))
    }

    pub(crate) fn retire_workspace<T>(
        &self,
        project: &ProjectId,
        change: &ChangeId,
        retire: impl FnOnce() -> Result<T, ErrorInput>,
    ) -> Result<T, ErrorInput> {
        self.workspace_access
            .exclusive(&(project.clone(), change.clone()), retire)
    }

    pub(crate) async fn retire_workspace_until(
        &self,
        project: &ProjectId,
        change: &ChangeId,
        deadline: std::time::Instant,
        check: impl Fn() -> Result<(), ErrorInput>,
    ) -> Result<tokio::sync::OwnedRwLockWriteGuard<()>, ErrorInput> {
        self.workspace_access
            .exclusive_until(&(project.clone(), change.clone()), deadline, check)
            .await
    }
}

#[cfg(test)]
mod tests;
