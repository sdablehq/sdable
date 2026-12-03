use super::*;

struct ActivationSettlementGuard<'a> {
    owner: &'a StartupPreparation,
    id: ProjectId,
    request_id: String,
    lifecycle: Arc<crate::control_plane::project_handle::ProjectLifecycle>,
    armed: bool,
}

impl Drop for ActivationSettlementGuard<'_> {
    fn drop(&mut self) {
        if self.armed {
            let _ = self.owner.clear_post_activation_recovery_inflight(
                &self.id,
                &self.request_id,
                &self.lifecycle,
            );
        }
    }
}

impl ActivationSettlementGuard<'_> {
    fn finish(mut self) -> Result<(), ErrorInput> {
        let cleared = self.owner.clear_post_activation_recovery_inflight(
            &self.id,
            &self.request_id,
            &self.lifecycle,
        )?;
        self.armed = false;
        if cleared {
            Ok(())
        } else {
            Err("Project activation settlement is no longer current".into())
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ActivationResult {
    None,
    Completed,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::control_plane::exit::{AppExitPhase, AppExitRequest, ExitCoordinator};
    use crate::control_plane::project_handle::ProjectHandle;

    fn candidate(
        owner: &StartupPreparation,
        id: &ProjectId,
    ) -> (
        String,
        Arc<crate::control_plane::project_handle::ProjectLifecycle>,
        ProjectHandle<u32>,
    ) {
        let mut snapshot =
            PreparationSnapshot::new(format!("project:{}", id.as_str()), Some(id.clone()), 0);
        snapshot.lifecycle("Activating");
        let lifecycle = snapshot.project_lifecycle.clone().unwrap();
        let handle = ProjectHandle::with_lifecycle(id, 42, lifecycle.clone());
        let request = snapshot.request_id.clone();
        owner.projects.lock().unwrap().insert(id.clone(), snapshot);
        (request, lifecycle, handle)
    }

    #[test]
    fn result_and_cancel_share_one_original_candidate() {
        for before_cancel in [true, false] {
            let owner = StartupPreparation::default();
            let id = ProjectId::from("project".to_owned());
            let (request, lifecycle, handle) = candidate(&owner, &id);
            let exit = ExitCoordinator::default();
            exit.review_exit().unwrap();
            let exit_id = exit.request_id().unwrap().unwrap();
            exit.await_decision(
                &exit_id,
                AppExitRequest::empty(AppExitPhase::AwaitingDecision),
                vec![],
            )
            .unwrap();
            if before_cancel {
                assert!(
                    owner
                        .retain_project_activation(
                            &id,
                            &request,
                            &lifecycle,
                            project_data::PostActivationRecoveryOutcome::Complete,
                        )
                        .unwrap()
                );
                assert!(
                    owner
                        .commit_project_activation(&exit, &id, |_| panic!("closed"))
                        .is_err()
                );
                assert!(handle.lock().is_err());
            }
            assert!(exit.cancel(&exit_id));
            if !before_cancel {
                assert!(
                    owner
                        .retain_project_activation(
                            &id,
                            &request,
                            &lifecycle,
                            project_data::PostActivationRecoveryOutcome::Complete,
                        )
                        .unwrap()
                );
            }
            let snapshot = owner
                .commit_project_activation(&exit, &id, |current| {
                    assert!(Arc::ptr_eq(current, &lifecycle));
                    assert_eq!(*handle.lock_recovery(current)?, 42);
                    Ok(())
                })
                .unwrap()
                .unwrap();
            assert_eq!(snapshot.request_id, request);
            assert_eq!(snapshot.lifecycle_phase, "Active");
            assert_eq!(*handle.lock().unwrap(), 42);
            assert!(
                owner
                    .commit_project_activation(&exit, &id, |_| panic!("consumed"))
                    .unwrap()
                    .is_none()
            );
        }
    }

    #[test]
    fn activation_settlement_guard_keeps_close_admission_fenced_until_finish() {
        let owner = StartupPreparation::default();
        let id = ProjectId::from("guard".to_owned());
        let mut snapshot = PreparationSnapshot::new("project:guard".into(), Some(id.clone()), 0);
        snapshot.status = "ready";
        snapshot.lifecycle("Active");
        snapshot.record_post_activation_recovery(
            project_data::PostActivationRecoveryOutcome::from_action_failure(
                sdable_core::authority::ActionRecoveryFailure::project_level(
                    &id,
                    sdable_core::error::ErrorScope::named("changeStartupFailed")
                        .message("cleanup conflict")
                        .into(),
                ),
            ),
        );
        snapshot.post_activation_recovery_inflight = true;
        let request = snapshot.request_id.clone();
        let lifecycle = snapshot.project_lifecycle.clone().unwrap();
        owner.projects.lock().unwrap().insert(id.clone(), snapshot);

        let guard = owner.activation_settlement_guard(&id, &request, &lifecycle);
        assert!(owner.projects.lock().unwrap()[&id].post_activation_recovery_inflight);
        guard.finish().unwrap();
        let current = owner.projects.lock().unwrap();
        assert!(!current[&id].post_activation_recovery_inflight);
        assert!(matches!(
            current[&id].post_activation_recovery.as_ref(),
            Some(project_data::PostActivationRecoveryOutcome::Failed { .. })
        ));
    }

    #[test]
    fn activation_settlement_guard_clears_after_commit_validation_failure() {
        let owner = StartupPreparation::default();
        let id = ProjectId::from("failed-commit".to_owned());
        let mut snapshot =
            PreparationSnapshot::new("project:failed-commit".into(), Some(id.clone()), 0);
        snapshot.status = "ready";
        snapshot.lifecycle("Active");
        snapshot.record_post_activation_recovery(
            project_data::PostActivationRecoveryOutcome::from_action_failure(
                sdable_core::authority::ActionRecoveryFailure::project_level(
                    &id,
                    sdable_core::error::ErrorScope::named("changeStartupFailed")
                        .message("cleanup conflict")
                        .into(),
                ),
            ),
        );
        snapshot.project_activation = ActivationResult::Completed;
        snapshot.post_activation_recovery_inflight = true;
        let request = snapshot.request_id.clone();
        let lifecycle = snapshot.project_lifecycle.clone().unwrap();
        owner.projects.lock().unwrap().insert(id.clone(), snapshot);

        let exit = crate::control_plane::exit::ExitCoordinator::default();
        let guard = owner.activation_settlement_guard(&id, &request, &lifecycle);
        assert!(
            owner
                .commit_project_activation(&exit, &id, |_| {
                    Err("activation validation failed".into())
                })
                .is_err()
        );
        drop(guard);
        let current = owner.projects.lock().unwrap();
        assert!(!current[&id].post_activation_recovery_inflight);
        assert!(matches!(
            current[&id].post_activation_recovery.as_ref(),
            Some(project_data::PostActivationRecoveryOutcome::Failed { .. })
        ));
    }
}

impl StartupPreparation {
    pub(super) fn retain_project_activation(
        &self,
        id: &ProjectId,
        request_id: &str,
        lifecycle: &Arc<crate::control_plane::project_handle::ProjectLifecycle>,
        recovery: project_data::PostActivationRecoveryOutcome,
    ) -> Result<bool, ErrorInput> {
        let mut projects = self
            .projects
            .lock()
            .map_err(|_| "project preparation state lock poisoned")?;
        let Some(snapshot) = projects.get_mut(id) else {
            return Ok(false);
        };
        if snapshot.request_id != request_id
            || snapshot.project_close.is_some()
            || snapshot.pending_removal.is_some()
            || snapshot.phase == "Remove"
            || snapshot.status != "preparing"
            || !snapshot
                .project_lifecycle
                .as_ref()
                .is_some_and(|current| Arc::ptr_eq(current, lifecycle))
        {
            return Ok(false);
        }
        snapshot.record_post_activation_recovery(recovery);
        snapshot.post_activation_recovery_inflight = true;
        snapshot.project_activation = ActivationResult::Completed;
        Ok(true)
    }

    fn commit_project_activation(
        &self,
        exit: &crate::control_plane::exit::ExitCoordinator,
        id: &ProjectId,
        validate: impl FnOnce(
            &Arc<crate::control_plane::project_handle::ProjectLifecycle>,
        ) -> Result<(), ErrorInput>,
    ) -> Result<Option<PreparationSnapshot>, ErrorInput> {
        exit.admit(|| {
            let mut projects = self
                .projects
                .lock()
                .map_err(|_| "project preparation state lock poisoned")?;
            let Some(snapshot) = projects.get_mut(id) else {
                return Ok(None);
            };
            if snapshot.project_close.is_some()
                || snapshot.project_activation != ActivationResult::Completed
            {
                return Ok(None);
            }
            let lifecycle = snapshot
                .project_lifecycle
                .as_ref()
                .ok_or("Project lifecycle is unavailable")?;
            validate(lifecycle)?;
            snapshot.finish(None);
            snapshot.project_activation = ActivationResult::None;
            Ok(Some(snapshot.clone()))
        })
    }

    pub(super) fn settle_post_activation_recovery(
        &self,
        app: &tauri::AppHandle,
        id: &ProjectId,
        request_id: &str,
        lifecycle: &Arc<crate::control_plane::project_handle::ProjectLifecycle>,
        recovery: project_data::PostActivationRecoveryOutcome,
    ) -> Result<(), AppError> {
        let recovery_complete = recovery.is_complete();
        let recovery_diagnostic = (!recovery_complete).then(|| recovery.diagnostic_data());
        let settlement = self.activation_settlement_guard(id, request_id, lifecycle);
        let snapshot = {
            let mut projects = self
                .projects
                .lock()
                .map_err(|_| PROJECT_SCOPE.message("project preparation state lock poisoned"))?;
            let snapshot = projects
                .get_mut(id)
                .ok_or_else(|| PROJECT_SCOPE.message("Project preparation disappeared"))?;
            if snapshot.request_id != request_id
                || snapshot.status != "ready"
                || snapshot.lifecycle_phase != "Active"
                || !snapshot.post_activation_recovery_inflight
                || !snapshot
                    .project_lifecycle
                    .as_ref()
                    .is_some_and(|current| Arc::ptr_eq(current, lifecycle))
            {
                return Err(PROJECT_SCOPE
                    .message("Project post-activation recovery identity is no longer current"));
            }
            snapshot.record_post_activation_recovery(recovery);
            snapshot.clone()
        };
        if let Err(error) = Self::emit_terminal(app, snapshot, None) {
            crate::control_plane::task_supervisor::report(app, error);
        }
        if let Some(recovery_diagnostic) = recovery_diagnostic {
            crate::runtime_log::host_diagnostics::record_observation(
                "postActivationRecovery",
                recovery_diagnostic,
            );
        }
        if recovery_complete {
            let state = app.state::<RegistryState>();
            Self::wake_after_post_activation_recovery(&state, id);
        }
        settlement
            .finish()
            .map_err(|error| PROJECT_SCOPE.capture(error))?;
        Ok(())
    }

    pub(super) fn publish_completed_project(
        app: &tauri::AppHandle,
        id: &ProjectId,
        request_id: &str,
        lifecycle: &Arc<crate::control_plane::project_handle::ProjectLifecycle>,
    ) -> Result<(), ErrorInput> {
        let owner = app.state::<StartupPreparation>();
        let state = app.state::<RegistryState>();
        let settlement = owner.activation_settlement_guard(id, request_id, lifecycle);
        match owner.commit_project_activation(&state.exit_coordinator, id, |lifecycle| {
            project_data::admit_activated(&state, id, lifecycle)
        }) {
            Ok(Some(snapshot)) => {
                let recovery = snapshot.post_activation_recovery.clone();
                if let Err(error) = Self::emit_terminal(app, snapshot, None) {
                    crate::control_plane::task_supervisor::report(app, error);
                }
                let recovery_diagnostic = recovery
                    .as_ref()
                    .filter(|outcome| !outcome.is_complete())
                    .map(project_data::PostActivationRecoveryOutcome::diagnostic_data);
                if let Some(recovery_diagnostic) = recovery_diagnostic {
                    crate::runtime_log::host_diagnostics::record_observation(
                        "postActivationRecovery",
                        recovery_diagnostic,
                    );
                }
                let recovery_complete = recovery
                    .as_ref()
                    .is_some_and(|outcome| outcome.is_complete());
                if recovery_complete {
                    Self::wake_after_post_activation_recovery(&state, id);
                }
                settlement.finish()?;
                Ok(())
            }
            Ok(None) => Ok(()),
            Err(error) if crate::response::NotAdmitted::in_input(&error).is_some() => Ok(()),
            Err(error) => Err(error),
        }
    }

    pub(super) fn wake_after_post_activation_recovery(state: &RegistryState, id: &ProjectId) {
        crate::commands::schedule_project_execution_workspaces(state, id);
        crate::commands::schedule_retained_workspace_cleanup(state, id);
        crate::commands::orchestration::wake(state, id);
        crate::commands::work_round::observation::wake(state, id, None);
    }

    fn activation_settlement_guard<'a>(
        &'a self,
        id: &ProjectId,
        request_id: &str,
        lifecycle: &Arc<crate::control_plane::project_handle::ProjectLifecycle>,
    ) -> ActivationSettlementGuard<'a> {
        ActivationSettlementGuard {
            owner: self,
            id: id.clone(),
            request_id: request_id.to_owned(),
            lifecycle: Arc::clone(lifecycle),
            armed: true,
        }
    }

    fn clear_post_activation_recovery_inflight(
        &self,
        id: &ProjectId,
        request_id: &str,
        lifecycle: &Arc<crate::control_plane::project_handle::ProjectLifecycle>,
    ) -> Result<bool, ErrorInput> {
        let mut projects = self
            .projects
            .lock()
            .map_err(|_| "project preparation state lock poisoned")?;
        let Some(snapshot) = projects.get_mut(id) else {
            return Ok(false);
        };
        if snapshot.request_id != request_id
            || !snapshot
                .project_lifecycle
                .as_ref()
                .is_some_and(|current| Arc::ptr_eq(current, lifecycle))
        {
            return Ok(false);
        }
        Ok(snapshot.clear_post_activation_recovery_inflight())
    }

    pub(super) fn abandon_post_activation_recovery_retry(
        &self,
        app: &tauri::AppHandle,
        id: &ProjectId,
        request_id: &str,
        lifecycle: &Arc<crate::control_plane::project_handle::ProjectLifecycle>,
        mut primary: AppError,
    ) -> Result<(), AppError> {
        match self.clear_post_activation_recovery_inflight(id, request_id, lifecycle) {
            Ok(true) => match self.project(id) {
                Ok(Some(snapshot)) => {
                    if let Err(error) = Self::emit_terminal(app, snapshot, None) {
                        primary.handling_failed(error);
                    }
                }
                Ok(None) => {}
                Err(error) => primary.handling_failed(PROJECT_SCOPE.message(error)),
            },
            Ok(false) => {}
            Err(error) => primary.handling_failed(PROJECT_SCOPE.capture(error)),
        }
        Err(primary)
    }

    pub(crate) fn resume_completed_projects(app: &tauri::AppHandle) -> Result<(), ErrorInput> {
        let owner = app.state::<StartupPreparation>();
        let ids: Vec<_> = owner
            .projects
            .lock()
            .map_err(|_| "project preparation state lock poisoned")?
            .iter()
            .filter(|(_, snapshot)| snapshot.project_activation == ActivationResult::Completed)
            .map(|(id, _)| id.clone())
            .collect();
        for id in ids {
            let snapshot = owner
                .project(&id)
                .map_err(ErrorInput::message)?
                .ok_or("Project preparation disappeared")?;
            let lifecycle = snapshot
                .project_lifecycle
                .clone()
                .ok_or("Project lifecycle is unavailable")?;
            Self::publish_completed_project(app, &id, &snapshot.request_id, &lifecycle)?;
        }
        Ok(())
    }
}
