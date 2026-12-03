use super::*;
use crate::control_plane::guide::GuideController;
use sdable_core::error::ErrorInput;
use sdable_core::{
    ProjectId,
    acceptance::AcceptProgress,
    authority::{ChangeId, WriterLease},
};

impl ChangeController {
    pub(crate) fn settle_registered_finalization(
        &self,
        guide: &GuideController,
        project: &ProjectId,
        id: &ChangeId,
    ) -> Result<(), ErrorInput> {
        if !self.authority.read_owned(project, |repo| {
            Ok(repo.accept_progress(id)?.is_some_and(|progress| {
                !progress.done && progress.finalization_started_at_ms.is_some()
            }))
        })? {
            return Ok(());
        }
        let lease = self.update_authority(project, id, &[], &[], |next| {
            let Some(progress) = next.accept_progress(id) else {
                return Ok(None);
            };
            if progress.done || progress.finalization_started_at_ms.is_none() {
                return Ok(None);
            }
            if next.pending_cleanup(id).is_none() {
                return Ok(None);
            }
            next.require_cleanup_handoff(
                &progress,
                sdable_core::authority::cleanup::RecoveryOperation::RecoverAcceptFinalization,
            )?;
            next.acquire_writer_lease(project, "desktop-accept-finalization-recovery")
                .map(Some)
                .map_err(ErrorInput::from)
        })?;
        if let Some(lease) = lease {
            self.finalize_accept(guide, project, id, &lease)?;
        }
        Ok(())
    }

    pub(crate) fn finalize_accept(
        &self,
        guide: &GuideController,
        project: &ProjectId,
        id: &ChangeId,
        lease: &WriterLease,
    ) -> Result<AcceptProgress, ErrorInput> {
        self.finalize_accept_using(project, id, lease, |at| {
            guide.update(project, |next| {
                next.accept_change(project, id, at);
                Ok(())
            })
        })
    }

    pub(crate) fn finalize_accept_with_continuation(
        &self,
        guide: &GuideController,
        project: &ProjectId,
        id: &ChangeId,
        lease: &WriterLease,
        permit: &crate::control_plane::project_handle::ProjectContinuation,
    ) -> Result<AcceptProgress, ErrorInput> {
        self.finalize_accept_using_owner(project, id, lease, Some(permit), |at| {
            guide.update_with_continuation(project, permit, |next| {
                next.accept_change(project, id, at);
                Ok(())
            })
        })
    }

    fn finalize_accept_using(
        &self,
        project: &ProjectId,
        id: &ChangeId,
        lease: &WriterLease,
        persist_guide: impl FnOnce(u64) -> Result<(), ErrorInput>,
    ) -> Result<AcceptProgress, ErrorInput> {
        self.finalize_accept_using_owner(project, id, lease, None, persist_guide)
    }

    fn finalize_accept_using_owner(
        &self,
        project: &ProjectId,
        id: &ChangeId,
        lease: &WriterLease,
        permit: Option<&crate::control_plane::project_handle::ProjectContinuation>,
        persist_guide: impl FnOnce(u64) -> Result<(), ErrorInput>,
    ) -> Result<AcceptProgress, ErrorInput> {
        let result: Result<_, ErrorInput> = (|| {
            let progress = self.update_accept_finalization(project, id, permit, |next| {
                next.prepare_accept_finalization(project, id, lease)
                    .map_err(ErrorInput::from)
            })?;
            if progress.done {
                return Ok(progress);
            }
            let at = progress
                .finalization_started_at_ms
                .ok_or("Accept finalization intent is missing")?;
            persist_guide(at)?;
            self.update_accept_finalization(project, id, permit, |next| {
                next.complete_accept_finalization(project, id, lease)
                    .map_err(ErrorInput::from)
            })
        })();
        if let Err(error) = result {
            let cleanup = self.update_accept_finalization(project, id, permit, |next| {
                if next.accept_progress(id).is_some_and(|progress| {
                    !progress.done && progress.finalization_started_at_ms.is_some()
                }) {
                    next.record_accept_failure(id, error.as_error().to_string())?;
                }
                if permit.is_none() {
                    next.release_writer_lease(lease).map_err(ErrorInput::from)?;
                }
                Ok(())
            });
            return Err(match cleanup {
                Ok(()) => error,
                Err(handling) => ErrorInput::combined(
                    "Accept finalization failed and cleanup also failed",
                    vec![error, handling],
                ),
            });
        }
        result
    }

    fn update_accept_finalization<T>(
        &self,
        project: &ProjectId,
        id: &ChangeId,
        permit: Option<&crate::control_plane::project_handle::ProjectContinuation>,
        update: impl FnOnce(&mut sdable_core::authority::AuthorityStore) -> Result<T, ErrorInput>,
    ) -> Result<T, ErrorInput> {
        let write = |authority: &mut sdable_core::authority_storage::AuthorityRepository| {
            authority.update_change(project, id, &[], &[], update)
        };
        match permit {
            Some(permit) => self
                .authority
                .write_owned_continuation(project, permit, write),
            None => self.authority.write_owned(project, write),
        }
    }
}

#[cfg(test)]
mod tests;
