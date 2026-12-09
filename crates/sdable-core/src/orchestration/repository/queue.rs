use super::*;
use crate::orchestration::queue::{self, QueueObjectKind};

impl OrchestrationRepository<'_> {
    /// Reconciles the Project waiting list with current readiness, preserving saved order.
    pub fn observe_prepared_queue(&mut self, project: &ProjectId) -> Result<(), AuthorityError> {
        let tx = self
            .authority
            .begin_project_write(project, crate::project_storage::BeginWritePolicy::ORDINARY)
            .map_err(error)?;
        queue::reconcile(&tx, project).map_err(error)?;
        tx.commit().map_err(error)
    }

    /// Rebuilds only the waiting list from the current initial candidate order.
    pub fn rebuild_prepared_queue(&mut self, project: &ProjectId) -> Result<(), AuthorityError> {
        let tx = self
            .authority
            .begin_project_write(project, crate::project_storage::BeginWritePolicy::ORDINARY)
            .map_err(error)?;
        queue::rebuild(&tx, project).map_err(error)?;
        tx.commit().map_err(error)
    }

    /// Records a Human decision to take one top-level object out of the waiting list.
    pub fn remove_prepared_queue_object(
        &mut self,
        project: &ProjectId,
        kind: QueueObjectKind,
        id: &str,
    ) -> Result<(), AuthorityError> {
        let tx = self
            .authority
            .begin_project_write(project, crate::project_storage::BeginWritePolicy::ORDINARY)
            .map_err(error)?;
        queue::remove_object(&tx, project, kind, id).map_err(error)?;
        tx.commit().map_err(error)
    }
}
