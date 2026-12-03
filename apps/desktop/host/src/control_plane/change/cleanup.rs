use super::*;
use sdable_core::error::{ErrorInput, ErrorScope, diagnostic_contract::DiagnosticEnvelope};
use sdable_core::{
    ProjectId,
    authority::{
        ChangeId, ChangeRecord,
        cleanup::{CleanupKind, CleanupProgress, CleanupResult, CleanupStep},
    },
};
#[derive(Debug, serde::Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CleanupOutcome {
    #[serde(flatten)]
    pub result: CleanupResult,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub remaining_workspace_failure: Option<DiagnosticEnvelope>,
}

impl CleanupOutcome {
    pub(crate) fn from_progress(result: CleanupResult, progress: &CleanupProgress) -> Self {
        Self {
            result,
            remaining_workspace_failure: progress.remaining_workspace_failure().cloned(),
        }
    }
}

fn cleanup_diagnostic(error: &ErrorInput) -> DiagnosticEnvelope {
    let scoped =
        crate::response::transport_error(ErrorScope::named("delete_change"), error.clone());
    DiagnosticEnvelope {
        code: scoped.code.get(),
        data: crate::response::failure_data(&scoped),
        message: scoped.technical_detail,
    }
}

fn run_step(work: impl FnOnce() -> Result<(), ErrorInput>) -> Result<(), ErrorInput> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(work)).unwrap_or_else(|panic| {
        Err(crate::response::unwind::panic_failure("change_cleanup", panic).into())
    })
}

pub(crate) struct AdmittedCleanup<'a>(&'a CleanupProgress);

impl std::ops::Deref for AdmittedCleanup<'_> {
    type Target = CleanupProgress;
    fn deref(&self) -> &CleanupProgress {
        self.0
    }
}

impl AdmittedCleanup<'_> {
    pub(crate) fn session_stop_target(&self) -> Result<(&ProjectId, &ChangeId), ErrorInput> {
        if self.next_step() != Some(CleanupStep::SessionsStopped) {
            return Err(self
                .conflict(
                    sdable_core::authority::cleanup::CleanupConflictAttempt::CleanupOwner(
                        sdable_core::authority::cleanup::CleanupOwnerOperation::AcknowledgeStep,
                    ),
                    "Session stop requires the pending SessionsStopped step",
                )
                .into());
        }
        Ok((&self.project_id, &self.change_id))
    }
}

impl ChangeController {
    pub(crate) fn clear_cleanup_sessions(
        &self,
        sessions: &crate::agent_runtime::SessionController,
        project: &ProjectId,
        id: &ChangeId,
        progress: &CleanupProgress,
    ) -> Result<(), ErrorInput> {
        let key = progress.key();
        sessions.with_scope_owned(
            project,
            &sdable_core::session::SessionReadScope::Project,
            |sessions| {
                self.authority.write_owned(project, |repository| {
                    let (_, next) = repository.update_change_with_sessions(
                        project,
                        id,
                        &[],
                        sessions,
                        |authority, next| {
                            let pending = authority.pending_cleanup(id).ok_or_else(|| {
                                sdable_core::authority::AuthorityError::CleanupRequestNotFound(
                                    key.clone(),
                                )
                            })?;
                            if pending.key() != key
                                || pending.next_step() != Some(CleanupStep::Sessions)
                            {
                                return Err(pending.conflict(
                                    sdable_core::authority::cleanup::CleanupConflictAttempt::CleanupOwner(
                                        sdable_core::authority::cleanup::CleanupOwnerOperation::AcknowledgeStep,
                                    ),
                                    "Session cleanup has no matching pending step",
                                )
                                .into());
                            }
                            next.delete_for_change(project, id);
                            if pending.kind == CleanupKind::Remove {
                                next.remove_context_change(project, id);
                            }
                            authority.acknowledge_cleanup_step(&key, CleanupStep::Sessions)?;
                            Ok(())
                        },
                    )?;
                    sessions.adopt_committed(next)
                })
            },
        )
    }

    pub(crate) fn cleanup_using(
        &self,
        project: &ProjectId,
        id: &ChangeId,
        revision: u64,
        kind: CleanupKind,
        mut changed: impl FnMut(),
        mut execute: impl FnMut(
            CleanupStep,
            Option<&ChangeRecord>,
            &AdmittedCleanup<'_>,
        ) -> Result<(), ErrorInput>,
    ) -> Result<CleanupOutcome, ErrorInput> {
        let mut progress = self.update_authority(project, id, &[], &[], |next| {
            next.begin_cleanup(project, id, revision, kind)
                .map_err(ErrorInput::from)
        })?;
        let key = progress.key();
        changed();
        if progress.remaining_workspace_failure().is_some() {
            let retry =
                run_step(|| execute(CleanupStep::Workspace, None, &AdmittedCleanup(&progress)));
            progress = self.update_authority(project, id, &[], &[], |next| match &retry {
                Ok(()) => next
                    .acknowledge_cleanup_step(&key, CleanupStep::Workspace)
                    .map_err(ErrorInput::from),
                Err(error) => {
                    next.defer_cleanup_workspace(&key, cleanup_diagnostic(error))?;
                    next.cleanup_request(&key)
                        .ok_or_else(|| "Original Delete receipt disappeared".into())
                }
            })?;
            changed();
        }
        if let Some(result) = progress.result.clone() {
            return Ok(CleanupOutcome::from_progress(result, &progress));
        }
        if self.authority.read_owned(project, |authority| {
            authority.has_pending_change_commit(project, id)
        })? {
            return Err("Change has an incomplete commit; recover before cleanup".into());
        }
        let current = self.authority.read_owned(project, |authority| {
            authority.change(project, id).map_err(ErrorInput::from)
        })?;
        while let Some(step) = progress.next_step() {
            let executed = run_step(|| execute(step, Some(&current), &AdmittedCleanup(&progress)));
            if let Err(error) = executed {
                let deferred = self.update_authority(project, id, &[], &[], |next| {
                    let message = error.as_error().to_string();
                    if step == CleanupStep::Workspace
                        && next.defer_cleanup_workspace(&key, cleanup_diagnostic(&error))?
                    {
                        return Ok(next.cleanup_request(&key));
                    }
                    next.fail_cleanup(&key, step, message)?;
                    Ok(None)
                });
                changed();
                match deferred {
                    Ok(Some(next)) => {
                        progress = next;
                        continue;
                    }
                    Ok(None) => return Err(error),
                    Err(handling) => {
                        let mut primary =
                            sdable_core::error::ErrorScope::named("delete_change").capture(error);
                        primary.handling_failed(
                            sdable_core::error::ErrorScope::named("errorHandlingFailed")
                                .capture(handling),
                        );
                        return Err(primary.into());
                    }
                }
            }
            progress = self.update_authority(project, id, &[], &[], |next| {
                next.acknowledge_cleanup_step(&key, step)
                    .map_err(ErrorInput::from)
            })?;
            changed();
        }
        self.update_authority(project, id, &[], &[], |next| {
            let result = next.finish_cleanup(&key)?;
            let progress = next
                .cleanup_request(&key)
                .ok_or("Original Delete receipt disappeared")?;
            Ok(CleanupOutcome::from_progress(result, &progress))
        })
    }
}

#[cfg(test)]
mod tests;
