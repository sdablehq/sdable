use super::*;
use sdable_core::ProjectId;
use std::{
    collections::{BTreeMap, VecDeque},
    sync::{Condvar, Mutex},
};

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ReceiptOwner {
    pub(crate) project_id: ProjectId,
    pub(crate) command_id: String,
}

#[derive(Default)]
pub(super) struct Repositories {
    shared: Arc<Shared>,
}

#[derive(Default)]
struct Shared {
    state: Mutex<State>,
    changed: Condvar,
    observer: Mutex<Option<Arc<dyn Fn(serde_json::Value) + Send + Sync>>>,
}

#[derive(Default)]
struct State {
    repositories: BTreeMap<PathBuf, Repository>,
    discovering: BTreeMap<ProjectId, Option<ErrorInput>>,
}

#[derive(Default)]
struct Repository {
    held: Option<Holder>,
    reservations: BTreeMap<ReceiptOwner, Reservation>,
    queue: VecDeque<u64>,
    next_ticket: u64,
}

#[derive(Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct WriteContext {
    pub(crate) project_id: Option<ProjectId>,
    pub(crate) change_id: Option<sdable_core::authority::ChangeId>,
    pub(crate) operation: Option<String>,
    pub(crate) step: Option<String>,
}

#[derive(Clone)]
struct Holder {
    owner: Option<ReceiptOwner>,
    context: WriteContext,
    since: Instant,
    since_unix_ms: Option<u128>,
}
struct Reservation {
    workspace: Option<PathBuf>,
    transient: bool,
    holder: Holder,
}

pub(super) struct RepositoryUse {
    shared: Arc<Shared>,
    pub(super) identity: PathBuf,
}

impl Drop for RepositoryUse {
    fn drop(&mut self) {
        if let Ok(mut state) = self.shared.state.lock() {
            if let Some(repository) = state.repositories.get_mut(&self.identity) {
                repository.held = None;
                if repository.reservations.is_empty() && repository.queue.is_empty() {
                    state.repositories.remove(&self.identity);
                }
            }
            self.shared.changed.notify_all();
        }
    }
}

pub(crate) struct WorkspaceWriteUse {
    repositories: Repositories,
    common: PathBuf,
    pub(super) owner: ReceiptOwner,
}
impl Drop for WorkspaceWriteUse {
    fn drop(&mut self) {
        if let Err(error) = self.repositories.release(&self.common, &self.owner) {
            crate::control_plane::process::report_failure(
                sdable_core::error::ErrorScope::named("errorHandlingFailed")
                    .capture(ErrorInput::source(error)),
            );
        }
    }
}
impl Git {
    pub(crate) fn observe_write_waits(
        &self,
        observer: Arc<dyn Fn(serde_json::Value) + Send + Sync>,
    ) -> Result<(), ErrorInput> {
        *self
            .repositories
            .shared
            .observer
            .lock()
            .map_err(|_| ErrorInput::message("Git wait observer is unavailable"))? = Some(observer);
        Ok(())
    }

    #[cfg(test)]
    pub(crate) fn borrow_workspace_write(
        self: &Arc<Self>,
        common: &Path,
        workspace: &Path,
        owner: ReceiptOwner,
    ) -> Result<Arc<WorkspaceWriteUse>, GitMaterialError> {
        self.begin_workspace_write(common, workspace, owner)
    }

    pub(super) fn begin_workspace_write(
        self: &Arc<Self>,
        common: &Path,
        workspace: &Path,
        owner: ReceiptOwner,
    ) -> Result<Arc<WorkspaceWriteUse>, GitMaterialError> {
        let actual_common = common.canonicalize().map_err(cleanup_read_failure)?;
        let actual_workspace = workspace.canonicalize().map_err(cleanup_read_failure)?;
        if actual_common != common
            || actual_workspace != workspace
            || owner.project_id.as_str().is_empty()
            || owner.command_id.is_empty()
        {
            return Err(GitMaterialError::WorkspaceIdentityMismatch(
                "Temporary write use requires exact canonical identity".into(),
            ));
        }
        let mut state = self
            .repositories
            .shared
            .state
            .lock()
            .map_err(|_| poisoned())?;
        ensure_discovered(&state)?;
        let repository = state.repositories.entry(common.to_owned()).or_default();
        if repository.reservations.contains_key(&owner) {
            return Err(pending(
                "The original request already holds this Workspace write use",
                serde_json::json!({"owner":owner}),
            ));
        }
        let mut holder = repository.held.clone().unwrap_or(Holder {
            owner: None,
            context: WriteContext::default(),
            since: Instant::now(),
            since_unix_ms: unix_millis(),
        });
        holder.owner = Some(owner.clone());
        repository.reservations.insert(
            owner.clone(),
            Reservation {
                workspace: Some(workspace.to_owned()),
                transient: true,
                holder,
            },
        );
        Ok(Arc::new(WorkspaceWriteUse {
            repositories: Repositories {
                shared: self.repositories.shared.clone(),
            },
            common: common.to_owned(),
            owner,
        }))
    }
}

impl Repositories {
    pub(super) fn reserve(
        &self,
        identity: PathBuf,
        owner: ReceiptOwner,
        workspace: Option<PathBuf>,
    ) -> Result<(), GitMaterialError> {
        let mut state = self.shared.state.lock().map_err(|_| poisoned())?;
        let current = state
            .repositories
            .entry(identity)
            .or_default()
            .reservations
            .entry(owner.clone())
            .or_insert_with(|| Reservation {
                workspace: None,
                transient: false,
                holder: Holder {
                    owner: Some(owner),
                    context: WriteContext::default(),
                    since: Instant::now(),
                    since_unix_ms: None,
                },
            });
        if workspace.is_some() {
            if current.workspace.is_some() && current.workspace != workspace {
                return Err(GitMaterialError::WorkspaceIdentityMismatch(
                    "The original Git receipt cannot change its file-writing Workspace".into(),
                ));
            }
            current.workspace = workspace;
        }
        self.shared.changed.notify_all();
        Ok(())
    }

    pub(super) fn release(
        &self,
        identity: &Path,
        owner: &ReceiptOwner,
    ) -> Result<(), GitMaterialError> {
        let mut state = self.shared.state.lock().map_err(|_| poisoned())?;
        if let Some(repository) = state.repositories.get_mut(identity) {
            repository.reservations.remove(owner);
            if repository.held.is_none()
                && repository.reservations.is_empty()
                && repository.queue.is_empty()
            {
                state.repositories.remove(identity);
            }
        }
        self.shared.changed.notify_all();
        Ok(())
    }

    pub(super) fn begin_discovery(&self, project: &ProjectId) -> Result<(), GitMaterialError> {
        let mut state = self.shared.state.lock().map_err(|_| poisoned())?;
        if state.discovering.get(project).is_some_and(Option::is_none) {
            return Err(pending(
                "Git receipt discovery is already running",
                serde_json::json!({"projectId":project}),
            ));
        }
        state.discovering.insert(project.clone(), None);
        Ok(())
    }

    pub(super) fn finish_discovery(
        &self,
        project: &ProjectId,
        failure: Option<ErrorInput>,
    ) -> Result<(), GitMaterialError> {
        let mut state = self.shared.state.lock().map_err(|_| poisoned())?;
        match failure {
            Some(error) => {
                state.discovering.insert(project.clone(), Some(error));
            }
            None => {
                state.discovering.remove(project);
            }
        }
        self.shared.changed.notify_all();
        Ok(())
    }

    pub(super) fn ensure_workspace_writer_admission(
        &self,
        workspace: &Path,
    ) -> Result<(), GitMaterialError> {
        let state = self.shared.state.lock().map_err(|_| poisoned())?;
        ensure_discovered(&state)?;
        let owners = state
            .repositories
            .values()
            .flat_map(|repository| repository.reservations.iter())
            .filter_map(|(owner, held)| {
                (held.workspace.as_deref() == Some(workspace)).then_some(owner)
            })
            .collect::<Vec<_>>();
        if !owners.is_empty() {
            return Err(pending(
                "This Workspace has an active or unsettled Git write; wait for its original execution to finish, or let the original owner settle an existing persistent business receipt",
                serde_json::json!({"workspace":workspace,"owners":owners}),
            ));
        }
        Ok(())
    }

    pub(super) fn ensure_project_receipts_settled(
        &self,
        project: &ProjectId,
    ) -> Result<(), GitMaterialError> {
        let state = self.shared.state.lock().map_err(|_| poisoned())?;
        let owners = state
            .repositories
            .values()
            .flat_map(|repository| repository.reservations.keys())
            .filter(|owner| &owner.project_id == project)
            .collect::<Vec<_>>();
        if !owners.is_empty() {
            return Err(pending(
                "Project removal must wait for active Git writes and original-owner settlement of any persistent business receipts",
                serde_json::json!({"projectId":project,"owners":owners}),
            ));
        }
        Ok(())
    }

    pub(super) fn acquire(
        &self,
        identity: PathBuf,
        owner: Option<&ReceiptOwner>,
        context: &WriteContext,
        deadline: Instant,
        check: &(dyn Fn() -> Result<(), ErrorInput> + Send + Sync),
    ) -> Result<Arc<RepositoryUse>, GitMaterialError> {
        let mut waiting = QueuedUse {
            shared: self.shared.clone(),
            identity: identity.clone(),
            ticket: None,
            notice: None,
            id: uuid::Uuid::new_v4().to_string(),
        };
        let mut last_notice: Option<(usize, Instant)> = None;
        loop {
            let checked = check();
            let now = Instant::now();
            let mut state = self.shared.state.lock().map_err(|_| poisoned())?;
            ensure_discovered(&state)?;
            let repository = state.repositories.entry(identity.clone()).or_default();
            let ticket = *waiting.ticket.get_or_insert_with(|| {
                let ticket = repository.next_ticket;
                repository.next_ticket += 1;
                repository.queue.push_back(ticket);
                ticket
            });
            let position = repository
                .queue
                .iter()
                .position(|value| *value == ticket)
                .unwrap()
                + 1;
            let reservation = repository
                .reservations
                .iter()
                .filter(|(reserved, _)| Some(*reserved) != owner)
                .min_by_key(|(_, reservation)| reservation.transient);
            let holder = reservation
                .map(|(_, r)| &r.holder)
                .or(repository.held.as_ref());
            let persistent = reservation.is_some_and(|(_, r)| !r.transient);
            if checked.is_err() || now >= deadline || persistent {
                let reason = if checked.is_err() {
                    "cancelled"
                } else if persistent {
                    "receiptRecoveryRequired"
                } else {
                    "deadline"
                };
                let timed_out = !persistent && now >= deadline;
                let mut diagnostic = sdable_core::error::ErrorScope::named(if timed_out {
                    "gitOperationTimedOut"
                } else {
                    "gitOperationPending"
                })
                .message("Git 写入尚未取得资格");
                diagnostic.context = wait_projection(
                    &identity, holder, persistent, position, deadline, reason, "busy",
                );
                diagnostic.context["gitWriteWait"]["waitId"] = serde_json::json!(waiting.id);
                diagnostic.context["gitWriteWait"]["requester"] =
                    serde_json::json!({"owner":owner,"context":context});
                let failure = if timed_out {
                    GitMaterialError::TimedOut("repository wait")
                } else {
                    GitMaterialError::ReadFailed("Git writer is busy".into())
                };
                drop(state);
                return Err(match checked {
                    Err(error) => {
                        let mut primary = error
                            .find_source::<sdable_core::error::ScopedError>()
                            .cloned()
                            .unwrap_or_else(|| {
                                sdable_core::error::ErrorScope::named("gitOperationCancelled")
                                    .capture(error)
                            });
                        primary.context["gitWriteWait"] =
                            diagnostic.context["gitWriteWait"].clone();
                        failure.with_cause(primary)
                    }
                    Ok(()) => failure.with_cause(diagnostic),
                });
            }
            if repository.held.is_none()
                && reservation.is_none()
                && repository.queue.front() == Some(&ticket)
            {
                repository.queue.pop_front();
                waiting.ticket = None;
                repository.held = Some(Holder {
                    owner: owner.cloned(),
                    context: context.clone(),
                    since: now,
                    since_unix_ms: unix_millis(),
                });
                return Ok(Arc::new(RepositoryUse {
                    shared: self.shared.clone(),
                    identity,
                }));
            }
            let mut projection = wait_projection(
                &identity, holder, persistent, position, deadline, "queued", "waiting",
            );
            projection["gitWriteWait"]["waitId"] = serde_json::json!(waiting.id);
            projection["gitWriteWait"]["requester"] =
                serde_json::json!({"owner":owner,"context":context});
            waiting.notice = Some(projection.clone());
            drop(state);
            if last_notice.is_none_or(|(previous, at)| {
                previous != position || at.elapsed() >= Duration::from_secs(1)
            }) {
                let observer = self.shared.observer.lock().map_err(|_| poisoned())?.clone();
                if let Some(observer) = observer {
                    observer(projection);
                }
                last_notice = Some((position, Instant::now()));
            }
            let state = self.shared.state.lock().map_err(|_| poisoned())?;
            let remaining = deadline.saturating_duration_since(Instant::now());
            let (state, _) = self
                .shared
                .changed
                .wait_timeout(state, remaining.min(Duration::from_millis(50)))
                .map_err(|_| poisoned())?;
            drop(state);
        }
    }

    pub(super) fn describe_receipt(
        &self,
        identity: &Path,
        owner: &ReceiptOwner,
        context: WriteContext,
    ) -> Result<(), GitMaterialError> {
        let mut state = self.shared.state.lock().map_err(|_| poisoned())?;
        if let Some(reservation) = state
            .repositories
            .get_mut(identity)
            .and_then(|r| r.reservations.get_mut(owner))
        {
            reservation.holder.context = context;
        }
        Ok(())
    }
}

fn wait_projection(
    identity: &Path,
    holder: Option<&Holder>,
    persistent: bool,
    position: usize,
    deadline: Instant,
    reason: &str,
    status: &str,
) -> serde_json::Value {
    let now = Instant::now();
    let deadline_at = unix_millis().map(|wall| match deadline.checked_duration_since(now) {
        Some(remaining) => wall.saturating_add(remaining.as_millis()),
        None => wall.saturating_sub(now.duration_since(deadline).as_millis()),
    });
    serde_json::json!({"gitWriteWait": {
        "status":status, "kind":if persistent {"receipt"} else {"lease"},
        "owner":holder.and_then(|h| h.owner.as_ref()),
        "projectId":holder.and_then(|h| h.context.project_id.as_ref()).or_else(|| holder.and_then(|h| h.owner.as_ref().map(|o| &o.project_id))),
        "changeId":holder.and_then(|h| h.context.change_id.as_ref()),
        "operation":holder.and_then(|h| h.context.operation.as_ref()),
        "step":holder.and_then(|h| h.context.step.as_ref()),
        "scope":identity, "heldForMs":if persistent {None} else {holder.map(|h| h.since.elapsed().as_millis())},
        "heldSinceUnixMs":if persistent {None} else {holder.and_then(|h| h.since_unix_ms)},
                    "observedForMs":holder.map(|h| h.since.elapsed().as_millis()),
                    "heldDurationBasis":if persistent {"unknownOriginalStart"} else {"monotonicLease"},
        "queuePosition":position, "deadlineMs":deadline.saturating_duration_since(Instant::now()).as_millis(),
        "deadlineAtUnixMs":deadline_at,
        "reason":reason,
        "recovery":if persistent {serde_json::json!({"action":"resumeOrAbandonOriginalReceipt","owner":holder.and_then(|h|h.owner.as_ref()),
                        "inspectCommand":holder.and_then(|h| h.context.operation.as_deref()).filter(|op| *op == "workspaceRecovery").map(|_| "get_change_execution_recovery"),
                        "recoverCommand":holder.and_then(|h| h.context.operation.as_deref()).filter(|op| *op == "workspaceRecovery").map(|_| "recover_change_execution")})} else {serde_json::Value::Null}
    }})
}

fn unix_millis() -> Option<u128> {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()
        .map(|now| now.as_millis())
}

struct QueuedUse {
    shared: Arc<Shared>,
    identity: PathBuf,
    ticket: Option<u64>,
    notice: Option<serde_json::Value>,
    id: String,
}
impl Drop for QueuedUse {
    fn drop(&mut self) {
        if let Some(ticket) = self.ticket {
            if let Ok(mut state) = self.shared.state.lock() {
                if let Some(repository) = state.repositories.get_mut(&self.identity) {
                    repository.queue.retain(|value| *value != ticket);
                    if repository.held.is_none()
                        && repository.reservations.is_empty()
                        && repository.queue.is_empty()
                    {
                        state.repositories.remove(&self.identity);
                    }
                }
                self.shared.changed.notify_all();
            }
        }
        if let Some(mut projection) = self.notice.take().filter(|_| !std::thread::panicking()) {
            projection["gitWriteWait"]["status"] = serde_json::json!("settled");
            if let Some(observer) = self.shared.observer.lock().ok().and_then(|o| o.clone()) {
                observer(projection);
            }
        }
    }
}

fn ensure_discovered(state: &State) -> Result<(), GitMaterialError> {
    if let Some((project, failure)) = state.discovering.first_key_value() {
        let error = pending(
            "Git receipt discovery is incomplete; inspect the original Project before writing",
            serde_json::json!({"projectId":project}),
        );
        return Err(match failure {
            Some(failure) => error.with_handling_failure(failure.clone()),
            None => error,
        });
    }
    Ok(())
}

fn pending(message: &str, context: serde_json::Value) -> GitMaterialError {
    let mut error = sdable_core::error::ErrorScope::named("gitOperationPending").message(message);
    error.context = context;
    GitMaterialError::ReadFailed(message.into()).with_cause(error)
}

fn poisoned() -> GitMaterialError {
    GitMaterialError::ReadFailed("Git repository coordinator is unavailable".into())
}

#[cfg(test)]
mod tests;
