use super::*;
use crate::ExecutionRegistry;

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ProjectClose {
    request_id: String,
    #[serde(skip)]
    lifecycle: Arc<crate::control_plane::project_handle::ProjectLifecycle>,
    generation: u64,
    state: CloseState,
    failed_phase: Option<CloseState>,
    #[serde(serialize_with = "serialize_close_error")]
    error: Option<AppError>,
    preparation_pending: bool,
    handoff: bool,
    #[serde(skip)]
    retired: RetiredOwner,
    #[serde(skip)]
    stopped: Option<crate::StopProjectExecutionResult>,
    retirement_done: bool,
    lease_absent: bool,
    lease_handed_off: bool,
    #[serde(skip)]
    observation: Arc<Mutex<Option<CloseFinal>>>,
}
#[derive(Clone, Debug)]
struct CloseFinal {
    state: CloseState,
    error: Option<AppError>,
}
impl ProjectClose {
    pub(super) fn is_handoff_for(&self, request: &str) -> bool {
        self.handoff && self.request_id == request
    }
    pub(super) fn is_completed(&self) -> bool {
        self.state == CloseState::Completed
    }
}

#[derive(Clone, Default)]
pub(crate) struct RetiredOwner(Arc<Mutex<Option<project_data::ActiveProjectData>>>);
impl RetiredOwner {
    fn from_owner(owner: project_data::ActiveProjectData) -> Self {
        Self(Arc::new(Mutex::new(Some(owner))))
    }
}
impl std::fmt::Debug for RetiredOwner {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("RetiredOwner")
    }
}

fn serialize_close_error<S: serde::Serializer>(
    error: &Option<AppError>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    error
        .clone()
        .map(CommandError::Failure)
        .serialize(serializer)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum CloseState {
    Quiescing,
    Closing,
    Handoff,
    Failed,
    Completed,
}

#[derive(Clone, Debug)]
pub(crate) struct CloseTicket {
    project: ProjectId,
    request_id: String,
    lifecycle: Arc<crate::control_plane::project_handle::ProjectLifecycle>,
    generation: u64,
    handoff: bool,
    observation: Arc<Mutex<Option<CloseFinal>>>,
}

impl CloseTicket {
    pub(super) fn project(&self) -> &ProjectId {
        &self.project
    }
    pub(super) fn request_id(&self) -> &str {
        &self.request_id
    }
    pub(super) fn is_removal(&self) -> bool {
        self.handoff
    }
    pub(crate) fn lifecycle(&self) -> &Arc<crate::control_plane::project_handle::ProjectLifecycle> {
        &self.lifecycle
    }
}

#[derive(Clone, Debug)]
pub(crate) struct CloseView {
    pub(crate) request_id: String,
    pub(crate) state: CloseState,
    pub(crate) error: Option<AppError>,
    pub(crate) preparation_pending: bool,
    pub(crate) other_stop_pending: bool,
    pub(crate) handoff: bool,
}

impl StartupPreparation {
    pub(super) fn begin_project_activation(
        &self,
        app: &tauri::AppHandle,
        project: &ProjectId,
        request: &str,
        lifecycle: &Arc<crate::control_plane::project_handle::ProjectLifecycle>,
    ) -> Result<bool, ErrorInput> {
        let mut projects = self
            .projects
            .lock()
            .map_err(|_| "project preparation state lock poisoned")?;
        let Some(snapshot) = projects.get_mut(project) else {
            return Ok(false);
        };
        if snapshot.request_id != request
            || snapshot.project_close.is_some()
            || snapshot.pending_removal.is_some()
            || !snapshot
                .project_lifecycle
                .as_ref()
                .is_some_and(|current| Arc::ptr_eq(current, lifecycle))
        {
            return Ok(false);
        }
        snapshot.lifecycle("Activating");
        let updated = snapshot.clone();
        drop(projects);
        let _ = app.emit(EVENT, updated);
        Ok(true)
    }
    pub(super) fn project_close_requested(
        &self,
        project: &ProjectId,
        request: &str,
        lifecycle: &Arc<crate::control_plane::project_handle::ProjectLifecycle>,
    ) -> Result<bool, ErrorInput> {
        let projects = self
            .projects
            .lock()
            .map_err(|_| "project preparation state lock poisoned")?;
        Ok(projects.get(project).is_some_and(|snapshot| {
            snapshot.request_id == request
                && (snapshot.pending_removal.is_some()
                    || snapshot
                        .project_close
                        .as_ref()
                        .is_some_and(|close| Arc::ptr_eq(&close.lifecycle, lifecycle)))
        }))
    }
    pub(crate) fn project_close_candidates(&self) -> Result<Vec<ProjectId>, ErrorInput> {
        let projects = self
            .projects
            .lock()
            .map_err(|_| "project preparation state lock poisoned")?;
        Ok(projects
            .iter()
            .filter(|(_, snapshot)| {
                snapshot.phase != "Remove"
                    && snapshot.status != "closed"
                    && snapshot.status != "removed"
            })
            .map(|(id, _)| id.clone())
            .collect())
    }
    pub(crate) fn admit_project_close(
        &self,
        registry: &Mutex<ExecutionRegistry>,
        project: &ProjectId,
        request_id: &str,
        handoff: bool,
        activation_request_id: Option<&str>,
    ) -> Result<(CloseTicket, bool), ErrorInput> {
        let mut registry = registry
            .lock()
            .map_err(|_| "execution registry lock poisoned")?;
        let mut projects = self
            .projects
            .lock()
            .map_err(|_| "project preparation state lock poisoned")?;
        let snapshot = projects
            .get_mut(project)
            .ok_or("Project preparation is unavailable")?;
        if let Some(expected) = activation_request_id {
            if snapshot.request_id != expected {
                return Err("Project activation is no longer current".into());
            }
            if snapshot.status == "removed"
                || snapshot.phase == "Remove"
                || snapshot.pending_removal.is_some()
            {
                return Err("Project removal is not an ordinary close".into());
            }
            if snapshot
                .project_close
                .as_ref()
                .is_some_and(|close| close.handoff)
            {
                return Err("Original Project removal owns this close".into());
            }
        }
        if !handoff
            && registry.removing_projects.contains(project)
            && snapshot.project_close.is_none()
        {
            return Err("Original Project removal still owns close admission".into());
        }
        if snapshot.post_activation_recovery_inflight {
            return Err("Project post-activation recovery is still running".into());
        }
        if let Some(close) = &snapshot.project_close {
            if handoff && (!close.handoff || close.request_id != request_id) {
                return Err(
                    "Project close cannot transfer its lease to a different request".into(),
                );
            }
            return Ok((
                CloseTicket {
                    project: project.clone(),
                    request_id: close.request_id.clone(),
                    lifecycle: close.lifecycle.clone(),
                    generation: close.generation,
                    handoff: close.handoff,
                    observation: close.observation.clone(),
                },
                false,
            ));
        }
        let lifecycle = snapshot
            .project_lifecycle
            .clone()
            .ok_or("Project lifecycle is unavailable")?;
        let preparation_pending = snapshot.phase != "Remove"
            && snapshot.status == "preparing"
            && snapshot.project_activation != project_activation::ActivationResult::Completed;
        registry.closing_projects.insert(project.clone());
        snapshot.lifecycle("Quiescing");
        let observation = Arc::new(Mutex::new(None));
        let close = ProjectClose {
            request_id: request_id.to_owned(),
            lifecycle: lifecycle.clone(),
            generation: 0,
            state: CloseState::Quiescing,
            failed_phase: None,
            error: None,
            preparation_pending,
            handoff,
            retired: RetiredOwner::default(),
            stopped: None,
            retirement_done: false,
            lease_absent: false,
            lease_handed_off: false,
            observation: observation.clone(),
        };
        snapshot.project_close = Some(close);
        Ok((
            CloseTicket {
                project: project.clone(),
                request_id: request_id.to_owned(),
                lifecycle,
                generation: 0,
                handoff,
                observation,
            },
            true,
        ))
    }

    pub(super) fn save_close_stop(
        &self,
        ticket: &CloseTicket,
        stopped: crate::StopProjectExecutionResult,
    ) -> Result<bool, ErrorInput> {
        Ok(self
            .with_close(ticket, |snapshot| {
                snapshot.project_close.as_mut().unwrap().stopped = Some(stopped);
                true
            })?
            .unwrap_or(false))
    }

    pub(super) fn retain_close_owner(
        &self,
        ticket: &CloseTicket,
        retired: Option<project_data::ActiveProjectData>,
    ) -> Result<bool, ErrorInput> {
        self.with_close(ticket, |snapshot| {
            let close = snapshot.project_close.as_mut().unwrap();
            if close.handoff {
                if retired.is_none() {
                    return Err("Original removal writer lease is unavailable".into());
                }
                *close
                    .retired
                    .0
                    .lock()
                    .map_err(|_| "Project close lease lock poisoned")? = retired;
            } else {
                drop(retired);
            }
            close.retirement_done = true;
            Ok::<_, ErrorInput>(true)
        })?
        .transpose()
        .map(|value| value.unwrap_or(false))
    }

    pub(super) fn mark_close_retirement_without_owner(
        &self,
        ticket: &CloseTicket,
    ) -> Result<bool, ErrorInput> {
        Ok(self
            .with_close(ticket, |snapshot| {
                let close = snapshot.project_close.as_mut().unwrap();
                close.retired = RetiredOwner::default();
                close.lease_absent = true;
                close.retirement_done = true;
                true
            })?
            .unwrap_or(false))
    }

    pub(super) fn close_retirement_done(&self, ticket: &CloseTicket) -> Result<bool, ErrorInput> {
        Ok(self
            .with_close(ticket, |snapshot| {
                snapshot.project_close.as_ref().unwrap().retirement_done
            })?
            .unwrap_or(false))
    }

    pub(crate) fn take_removal_close(
        &self,
        registry: &Mutex<ExecutionRegistry>,
        project: &ProjectId,
        request: &str,
    ) -> Result<
        (
            Option<crate::StopProjectExecutionResult>,
            Option<RetiredOwner>,
        ),
        ErrorInput,
    > {
        let mut registry = registry
            .lock()
            .map_err(|_| "execution registry lock poisoned")?;
        if registry.starting_projects.contains_key(project)
            || registry
                .revising_changes
                .iter()
                .any(|(id, _)| id == project)
            || registry
                .stopping_changes
                .iter()
                .any(|(id, _)| id == project)
        {
            return Err("Admitted Project work is still settling".into());
        }
        let mut projects = self
            .projects
            .lock()
            .map_err(|_| "project preparation state lock poisoned")?;
        let snapshot = projects
            .get_mut(project)
            .ok_or("Original Project close is unavailable")?;
        let close = snapshot
            .project_close
            .as_mut()
            .ok_or("Original Project close is unavailable")?;
        if !close.handoff
            || close.request_id != request
            || !matches!(close.state, CloseState::Handoff | CloseState::Completed)
        {
            return Err("Original removal close has not completed its lease handoff".into());
        }
        let retired = close
            .retired
            .0
            .lock()
            .map_err(|_| "Project close lease lock poisoned")?
            .take();
        if retired.is_none() && !close.lease_absent && !close.lease_handed_off {
            return Err("Original removal writer lease is unavailable".into());
        }
        close.lease_handed_off = true;
        let result = (close.stopped.clone(), retired.map(RetiredOwner::from_owner));
        let observation = close.observation.clone();
        close.state = CloseState::Completed;
        snapshot.status = "closed";
        snapshot.lifecycle("Inactive");
        *observation
            .lock()
            .map_err(|_| "Project close observation lock poisoned")? = Some(CloseFinal {
            state: CloseState::Completed,
            error: None,
        });
        registry.closing_projects.remove(project);
        Ok(result)
    }

    pub(crate) fn release_removal_lease(
        &self,
        project: &ProjectId,
        request: &str,
    ) -> Result<(), ErrorInput> {
        let projects = self
            .projects
            .lock()
            .map_err(|_| "project preparation state lock poisoned")?;
        if let Some(close) = projects
            .get(project)
            .and_then(|snapshot| snapshot.project_close.as_ref())
        {
            if !close.handoff || close.request_id != request || close.state != CloseState::Completed
            {
                return Err("Original removal lease identity changed".into());
            }
            drop(
                close
                    .retired
                    .0
                    .lock()
                    .map_err(|_| "Project close lease lock poisoned")?
                    .take(),
            );
        }
        Ok(())
    }

    pub(crate) fn removal_stop_result(
        &self,
        project: &ProjectId,
        request: &str,
    ) -> Result<crate::StopProjectExecutionResult, ErrorInput> {
        let projects = self
            .projects
            .lock()
            .map_err(|_| "project preparation state lock poisoned")?;
        let close = projects
            .get(project)
            .and_then(|snapshot| snapshot.project_close.as_ref())
            .ok_or("Original Project close is unavailable")?;
        if !close.handoff
            || close.request_id != request
            || !matches!(close.state, CloseState::Handoff | CloseState::Completed)
        {
            return Err("Original removal close has not completed".into());
        }
        close
            .stopped
            .clone()
            .ok_or_else(|| ErrorInput::message("Original removal stop result is unavailable"))
    }

    pub(super) fn project_close_handoff(&self, ticket: &CloseTicket) -> Result<bool, ErrorInput> {
        Ok(self
            .with_close(ticket, |snapshot| {
                let close = snapshot.project_close.as_mut().unwrap();
                if !close.handoff || close.state != CloseState::Closing || !close.retirement_done {
                    return false;
                }
                close.state = CloseState::Handoff;
                snapshot.revision += 1;
                true
            })?
            .unwrap_or(false))
    }

    pub(crate) fn project_close_view(
        &self,
        registry: &Mutex<ExecutionRegistry>,
        project: &ProjectId,
    ) -> Result<Option<CloseView>, ErrorInput> {
        let registry = registry
            .lock()
            .map_err(|_| "execution registry lock poisoned")?;
        let projects = self
            .projects
            .lock()
            .map_err(|_| "project preparation state lock poisoned")?;
        Ok(projects.get(project).and_then(|snapshot| {
            snapshot.project_close.as_ref().map(|close| CloseView {
                request_id: close.request_id.clone(),
                state: close.state,
                error: close.error.clone(),
                preparation_pending: close.preparation_pending,
                other_stop_pending: !close.handoff && registry.stopping_projects.contains(project),
                handoff: close.handoff,
            })
        }))
    }

    pub(super) fn project_close_view_for_ticket(
        &self,
        registry: &Mutex<ExecutionRegistry>,
        ticket: &CloseTicket,
    ) -> Result<Option<CloseView>, ErrorInput> {
        let registry = registry
            .lock()
            .map_err(|_| "execution registry lock poisoned")?;
        let projects = self
            .projects
            .lock()
            .map_err(|_| "project preparation state lock poisoned")?;
        let current = projects.get(&ticket.project).and_then(|snapshot| {
            snapshot
                .project_close
                .as_ref()
                .filter(|close| {
                    close.request_id == ticket.request_id
                        && close.generation == ticket.generation
                        && Arc::ptr_eq(&close.lifecycle, &ticket.lifecycle)
                })
                .map(|close| CloseView {
                    request_id: close.request_id.clone(),
                    state: close.state,
                    error: close.error.clone(),
                    preparation_pending: close.preparation_pending,
                    other_stop_pending: !close.handoff
                        && registry.stopping_projects.contains(&ticket.project),
                    handoff: close.handoff,
                })
        });
        if current.is_some() {
            return Ok(current);
        }
        let original = ticket
            .observation
            .lock()
            .map_err(|_| "Project close observation lock poisoned")?
            .clone();
        Ok(original.map(|final_state| CloseView {
            request_id: ticket.request_id.clone(),
            state: final_state.state,
            error: final_state.error,
            preparation_pending: false,
            other_stop_pending: false,
            handoff: ticket.handoff,
        }))
    }

    fn with_close<T>(
        &self,
        ticket: &CloseTicket,
        f: impl FnOnce(&mut PreparationSnapshot) -> T,
    ) -> Result<Option<T>, ErrorInput> {
        let mut projects = self
            .projects
            .lock()
            .map_err(|_| "project preparation state lock poisoned")?;
        let Some(snapshot) = projects.get_mut(&ticket.project) else {
            return Ok(None);
        };
        let valid = snapshot.project_close.as_ref().is_some_and(|close| {
            close.request_id == ticket.request_id
                && close.generation == ticket.generation
                && Arc::ptr_eq(&close.lifecycle, &ticket.lifecycle)
        });
        Ok(valid.then(|| f(snapshot)))
    }

    pub(crate) fn project_close_closing(
        &self,
        registry: &Mutex<ExecutionRegistry>,
        ticket: &CloseTicket,
    ) -> Result<bool, ErrorInput> {
        let registry = registry
            .lock()
            .map_err(|_| "execution registry lock poisoned")?;
        if registry.starting_projects.contains_key(&ticket.project)
            || (!ticket.handoff && registry.stopping_projects.contains(&ticket.project))
            || registry
                .revising_changes
                .iter()
                .any(|(project, _)| project == &ticket.project)
            || registry
                .stopping_changes
                .iter()
                .any(|(project, _)| project == &ticket.project)
        {
            return Ok(false);
        }
        Ok(self
            .with_close(ticket, |snapshot| {
                let close = snapshot.project_close.as_mut().unwrap();
                if close.state != CloseState::Quiescing || close.preparation_pending {
                    return false;
                }
                close.state = CloseState::Closing;
                snapshot.lifecycle("Closing");
                true
            })?
            .unwrap_or(false))
    }

    pub(super) fn close_preparation_settled(
        &self,
        project: &ProjectId,
        request: &str,
        lifecycle: &Arc<crate::control_plane::project_handle::ProjectLifecycle>,
    ) -> Result<(), ErrorInput> {
        let mut projects = self
            .projects
            .lock()
            .map_err(|_| "project preparation state lock poisoned")?;
        if let Some(snapshot) = projects.get_mut(project)
            && snapshot.request_id == request
            && snapshot
                .project_lifecycle
                .as_ref()
                .is_some_and(|current| Arc::ptr_eq(current, lifecycle))
        {
            if let Some(close) = snapshot.project_close.as_mut() {
                close.preparation_pending = false;
            }
            if let Some((_, ready)) = snapshot.pending_removal.as_mut() {
                *ready = true;
            }
            snapshot.revision += 1;
        }
        Ok(())
    }

    pub(crate) fn handoff_pending_removal(
        &self,
        project: &ProjectId,
        request: &str,
    ) -> Result<bool, ErrorInput> {
        let mut projects = self
            .projects
            .lock()
            .map_err(|_| "project preparation state lock poisoned")?;
        let snapshot = projects
            .get_mut(project)
            .ok_or("Project preparation is unavailable")?;
        let Some((owner, ready)) = snapshot.pending_removal.as_ref() else {
            return Ok(true);
        };
        if owner != request {
            return Err("Project removal request identity changed".into());
        }
        if !ready {
            return Ok(false);
        }
        snapshot.pending_removal = None;
        snapshot.request_id = request.to_owned();
        snapshot.phase = "Remove".into();
        snapshot.status = "preparing";
        snapshot.project_activation = project_activation::ActivationResult::None;
        snapshot.revision += 1;
        Ok(true)
    }

    pub(crate) fn project_close_failed(
        &self,
        ticket: &CloseTicket,
        error: AppError,
    ) -> Result<bool, ErrorInput> {
        Ok(self
            .with_close(ticket, |snapshot| {
                let close = snapshot.project_close.as_mut().unwrap();
                if !matches!(close.state, CloseState::Quiescing | CloseState::Closing) {
                    return false;
                }
                if let Some(primary) = &mut close.error {
                    primary.handling_failed(error);
                } else {
                    close.error = Some(error);
                }
                close.failed_phase = Some(close.state);
                close.state = CloseState::Failed;
                snapshot.error = close.error.clone().map(CommandError::Failure);
                snapshot.status = "blocked";
                snapshot.revision += 1;
                *close
                    .observation
                    .lock()
                    .expect("Project close observation lock") = Some(CloseFinal {
                    state: close.state,
                    error: close.error.clone(),
                });
                true
            })?
            .unwrap_or(false))
    }

    pub(crate) fn retry_project_close(
        &self,
        ticket: &CloseTicket,
    ) -> Result<Option<CloseTicket>, ErrorInput> {
        self.with_close(ticket, |snapshot| {
            let close = snapshot.project_close.as_mut().unwrap();
            if close.state != CloseState::Failed {
                return None;
            }
            close.generation += 1;
            close.state = close.failed_phase.take().unwrap_or(CloseState::Quiescing);
            close.observation = Arc::new(Mutex::new(None));
            let next = CloseTicket {
                project: ticket.project.clone(),
                request_id: close.request_id.clone(),
                lifecycle: close.lifecycle.clone(),
                generation: close.generation,
                handoff: close.handoff,
                observation: close.observation.clone(),
            };
            let phase = if close.state == CloseState::Closing {
                "Closing"
            } else {
                "Quiescing"
            };
            snapshot.status = "preparing";
            snapshot.lifecycle(phase);
            Some(next)
        })
        .map(Option::flatten)
    }

    pub(crate) fn complete_project_close(
        &self,
        registry: &Mutex<ExecutionRegistry>,
        ticket: &CloseTicket,
    ) -> Result<bool, ErrorInput> {
        let mut registry = registry
            .lock()
            .map_err(|_| "execution registry lock poisoned")?;
        if registry.starting_projects.contains_key(&ticket.project)
            || (!ticket.handoff && registry.stopping_projects.contains(&ticket.project))
            || registry
                .revising_changes
                .iter()
                .any(|(project, _)| project == &ticket.project)
            || registry
                .stopping_changes
                .iter()
                .any(|(project, _)| project == &ticket.project)
        {
            return Ok(false);
        }
        let completed = self
            .with_close(ticket, |snapshot| {
                let close = snapshot.project_close.as_mut().unwrap();
                if close.handoff || close.state != CloseState::Closing || !close.retirement_done {
                    return false;
                }
                close.state = CloseState::Completed;
                let observation = close.observation.clone();
                snapshot.status = "closed";
                snapshot.lifecycle("Inactive");
                *observation.lock().expect("Project close observation lock") = Some(CloseFinal {
                    state: CloseState::Completed,
                    error: None,
                });
                true
            })?
            .unwrap_or(false);
        if completed {
            registry.closing_projects.remove(&ticket.project);
        }
        Ok(completed)
    }
}

#[cfg(test)]
mod tests;
