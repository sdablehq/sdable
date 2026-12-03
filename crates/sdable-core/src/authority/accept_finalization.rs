use super::*;

impl AuthorityStore {
    pub fn prepare_accept_finalization(
        &mut self,
        project: &ProjectId,
        id: &ChangeId,
        lease: &WriterLease,
    ) -> Result<AcceptProgress, AuthorityError> {
        if &lease.project_id != project || !self.lease_is_current(lease) {
            return Err(AuthorityError::StaleLease);
        }
        let change = self
            .changes
            .get(id)
            .ok_or_else(|| AuthorityError::ChangeNotFound(id.clone()))?;
        let mut progress = self
            .accept_progress(id)
            .ok_or_else(|| AuthorityError::Persistence("Accept progress is missing".into()))?;
        if &change.project_id != project || &progress.project_id != project {
            return Err(AuthorityError::ProjectMismatch);
        }
        if progress.done {
            return Ok(progress);
        }
        if change.stage != Stage::Ready || !progress.external_effects_complete() {
            return Err(AuthorityError::Persistence(
                "Accept external postconditions are incomplete".into(),
            ));
        }
        if change.revision != progress.revision {
            return Err(AuthorityError::StaleRevision {
                expected: progress.revision,
                actual: change.revision,
            });
        }
        if let Some(cleanup) = self.pending_cleanup(id) {
            if progress.finalization_started_at_ms.is_none() {
                return Err(cleanup.conflict(
                    crate::authority::cleanup::CleanupConflictAttempt::OrdinaryMutation(
                        crate::authority::cleanup::OrdinaryMutationOperation::StartAcceptFinalization,
                    ),
                    "Accept finalization cannot begin after Change cleanup",
                ));
            }
            self.require_cleanup_handoff(
                &progress,
                crate::authority::cleanup::RecoveryOperation::ResumeAcceptFinalization,
            )?;
            return Ok(progress);
        }
        if progress.finalization_started_at_ms.is_none() {
            progress.finalization_started_at_ms = Some(self.command_time_ms()?);
        }
        progress.failed = false;
        progress.failure = None;
        self.set_accept_progress(progress.clone())?;
        Ok(progress)
    }

    pub fn complete_accept_finalization(
        &mut self,
        project: &ProjectId,
        id: &ChangeId,
        lease: &WriterLease,
    ) -> Result<AcceptProgress, AuthorityError> {
        let progress = self
            .accept_progress(id)
            .ok_or_else(|| AuthorityError::Persistence("Accept progress is missing".into()))?;
        if &progress.project_id != project {
            return Err(AuthorityError::ProjectMismatch);
        }
        if progress.done {
            return Ok(progress);
        }
        if &lease.project_id != project || !self.lease_is_current(lease) {
            return Err(AuthorityError::StaleLease);
        }
        if progress.finalization_started_at_ms.is_none() || !progress.external_effects_complete() {
            return Err(AuthorityError::Persistence(
                "Accept finalization was not prepared".into(),
            ));
        }
        let change = self
            .changes
            .get(id)
            .ok_or_else(|| AuthorityError::ChangeNotFound(id.clone()))?;
        if change.revision != progress.revision {
            return Err(AuthorityError::StaleRevision {
                expected: progress.revision,
                actual: change.revision,
            });
        }
        self.require_cleanup_handoff(
            &progress,
            crate::authority::cleanup::RecoveryOperation::CompleteAcceptFinalization,
        )?;
        let cleanup = self
            .pending_cleanup(id)
            .map(|pending| pending.key())
            .and_then(|key| self.cleanup_progress.remove_entry(&key));
        self.accept_progress
            .get_mut(id)
            .expect("progress checked")
            .finalization_started_at_ms = None;
        if let Err(error) = self.transition(
            project,
            id,
            CommandId::from(format!("{}:done", progress.command_id)),
            progress.revision,
            Stage::Done,
            TransitionOwner::A1,
        ) {
            if let Some((key, pending)) = cleanup {
                self.cleanup_progress.insert(key, pending);
            }
            self.accept_progress.insert(id.clone(), progress);
            return Err(error);
        }
        let mut completed = progress;
        completed.done = true;
        completed.failed = false;
        completed.failure = None;
        self.set_accept_progress(completed.clone())?;
        self.release_writer_lease(lease)?;
        Ok(completed)
    }
}

#[cfg(test)]
mod tests;
