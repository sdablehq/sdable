use super::*;
use sdable_core::session::{QueueMessageState, SessionReadScope, TurnId};

#[derive(Default)]
struct Pending {
    commands: usize,
    stopped: bool,
}

#[derive(Default)]
pub(super) struct FirstMessages(parking_lot::Mutex<BTreeMap<(ProjectId, TurnId), Pending>>);

pub(crate) struct FirstMessageGuard {
    controller: Arc<SessionController>,
    key: (ProjectId, TurnId),
}

impl Drop for FirstMessageGuard {
    fn drop(&mut self) {
        let mut requests = self.controller.first_messages.0.lock();
        if let Some(request) = requests.get_mut(&self.key) {
            request.commands -= 1;
            if request.commands == 0 {
                requests.remove(&self.key);
            }
        }
    }
}

impl SessionController {
    pub(crate) fn begin_first_message(
        self: &Arc<Self>,
        project: ProjectId,
        turn: TurnId,
    ) -> FirstMessageGuard {
        let key = (project, turn);
        self.first_messages
            .0
            .lock()
            .entry(key.clone())
            .or_default()
            .commands += 1;
        FirstMessageGuard {
            controller: Arc::clone(self),
            key,
        }
    }

    pub(crate) fn first_message_stopped(&self, project: &ProjectId, turn: &TurnId) -> bool {
        self.first_messages
            .0
            .lock()
            .get(&(project.clone(), turn.clone()))
            .is_some_and(|request| request.stopped)
    }

    pub(crate) fn cancel_first_message(
        &self,
        project: &ProjectId,
        session_or_alias: &str,
        turn: &TurnId,
    ) -> Result<bool, ErrorInput> {
        let command = format!("{}:open", turn.as_str());
        let scope = SessionReadScope::FirstMessageAdmission {
            command: command.clone(),
            source: None,
        };
        let mut changed = None;
        let found = self.with_scope_owned(project, &scope, |store| {
            let session = store.session_for_open_command(&command);
            if session_or_alias != turn.as_str()
                && session
                    .as_ref()
                    .is_none_or(|s| s.id.as_str() != session_or_alias)
            {
                return Err("First message does not belong to the specified Session".into());
            }
            let Some(session) = session else {
                return Ok(self.stop_pending_first_message(project, turn));
            };
            let mut next = store.clone();
            if let Some(current) = store.turn(turn) {
                if current.session_id != session.id {
                    return Err("First message belongs to another Session".into());
                }
                if current.status.is_terminal() {
                    return Ok(true);
                }
                self.turn_authority
                    .apply(
                        &mut next,
                        TurnLifecycleCommand::Cancelling {
                            turn_id: turn.clone(),
                        },
                    )
                    .map_err(ErrorInput::source)?;
            } else if let Some(message) = store.queued_message(&session.id, turn) {
                if !matches!(
                    message.state,
                    QueueMessageState::Pending | QueueMessageState::Dispatching
                ) || store.active_turn_for_session(&session.id).is_some()
                {
                    return Ok(true);
                }
            } else {
                return Ok(self.stop_pending_first_message(project, turn));
            }
            next.pause_message_queue(&session.id, None);
            store.persist(next)?;
            changed = Some(session.id);
            Ok(true)
        })?;
        if let Some(id) = changed {
            self.cancel_interactions_for_turn(id.as_str(), turn.as_str());
            if let Some(active) = self
                .active_turns
                .lock()
                .map_err(|_| "Session Controller turn lock poisoned")?
                .values()
                .find(|active| {
                    &active.project_id == project
                        && active.session_id == id
                        && &active.turn_id == turn
                })
            {
                let _ = active.cancel.send(());
            }
            self.publish_interactions_for_turn(&id, turn);
            self.notify_queue_change_by_id(&id);
        }
        Ok(found)
    }

    fn stop_pending_first_message(&self, project: &ProjectId, turn: &TurnId) -> bool {
        let mut requests = self.first_messages.0.lock();
        let Some(request) = requests.get_mut(&(project.clone(), turn.clone())) else {
            return false;
        };
        request.stopped = true;
        true
    }
}

#[cfg(test)]
mod tests;
