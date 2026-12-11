use super::*;
use crate::orchestration::queue::{self, QueueObjectKind};
use crate::orchestration::queue_move;

impl OrchestrationRepository<'_> {
    pub fn move_prepared_queue_object(
        &mut self,
        project: &ProjectId,
        kind: QueueObjectKind,
        id: &str,
        target: crate::orchestration::QueueMoveTarget,
        anchor: Option<crate::orchestration::QueueAnchor>,
    ) -> Result<bool, AuthorityError> {
        self.mutate_orchestration(project, Scope::Project, |db, state| {
            if target == crate::orchestration::QueueMoveTarget::Outside {
                let objects = queue::read(db, project).map_err(error)?;
                if let Some(object) = objects
                    .iter()
                    .find(|object| object.kind == kind && object.id == id)
                {
                    for member in &object.members {
                        if let Some(subscription) = state
                            .subscriptions
                            .iter_mut()
                            .find(|task| task.change_id == member.change_id && task.current())
                        {
                            subscription.handed_over = true;
                        }
                    }
                }
                state.rebalance();
            }
            Ok(
                queue_move::move_object(db, project, kind, id, target, anchor.as_ref())
                    .map_err(error)?
                    == queue_move::QueueMoveOutcome::Updated,
            )
        })
    }
    pub fn observe_prepared_queue(&mut self, project: &ProjectId) -> Result<(), AuthorityError> {
        let tx = self
            .authority
            .begin_project_write(project, crate::project_storage::BeginWritePolicy::ORDINARY)
            .map_err(error)?;
        queue::reconcile(&tx, project).map_err(error)?;
        tx.commit().map_err(error)
    }

    pub fn rebuild_prepared_queue(&mut self, project: &ProjectId) -> Result<(), AuthorityError> {
        let tx = self
            .authority
            .begin_project_write(project, crate::project_storage::BeginWritePolicy::ORDINARY)
            .map_err(error)?;
        queue::rebuild(&tx, project).map_err(error)?;
        tx.commit().map_err(error)
    }
}
