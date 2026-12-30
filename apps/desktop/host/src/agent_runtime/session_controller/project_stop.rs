use super::*;

#[derive(Clone, Copy)]
pub(super) enum StopAccess<'a> {
    Business,
    Recovery(
        &'a ProjectId,
        &'a Arc<crate::control_plane::project_handle::ProjectLifecycle>,
    ),
    Continuation(
        &'a ProjectId,
        &'a crate::control_plane::project_handle::ProjectContinuation,
    ),
}

impl SessionController {
    pub(crate) fn signal_sessions_with_continuation(
        &self,
        project: &ProjectId,
        session_ids: &[SessionId],
        permit: &crate::control_plane::project_handle::ProjectContinuation,
    ) -> Result<(), ErrorInput> {
        for session in session_ids {
            self.cancel_family_for_stop(
                session.as_str(),
                StopAccess::Continuation(project, permit),
            )?;
        }
        Ok(())
    }

    pub(super) fn cancel_family_for_stop(
        &self,
        session_or_stream_id: &str,
        access: StopAccess<'_>,
    ) -> Result<(), ErrorInput> {
        let resolved = self
            .active_turns
            .lock()
            .ok()
            .and_then(|turns| {
                turns
                    .get(session_or_stream_id)
                    .map(|turn| turn.session_id.clone())
            })
            .unwrap_or_else(|| SessionId::from(session_or_stream_id.to_string()));
        let mut failures = Vec::new();
        if let Err(error) = self.cancel_one_turn_for_stop(session_or_stream_id, access) {
            failures.push(error);
        }
        let children = self
            .read_family_for_stop(&resolved, access)?
            .children_of(&resolved);
        for child in children {
            if let Err(error) = self.cancel_one_turn_for_stop(child.id.as_str(), access) {
                failures.push(error.context(format!(
                    "Cancellation failed for child Session {}",
                    child.id.as_str()
                )));
            }
        }
        if failures.is_empty() {
            Ok(())
        } else {
            Err(ErrorInput::combined(
                "One or more Agent Turns failed to cancel",
                failures,
            ))
        }
    }

    pub(crate) fn reconcile_stopped_turn(&self, session_id: &SessionId) -> Result<(), ErrorInput> {
        self.reconcile_stopped_turn_with_recovery(session_id, None)
    }
    pub(crate) fn reconcile_stopped_turn_with_recovery(
        &self,
        session_id: &SessionId,
        recovery: Option<(
            &ProjectId,
            &Arc<crate::control_plane::project_handle::ProjectLifecycle>,
        )>,
    ) -> Result<(), ErrorInput> {
        let turn = {
            let sessions = match recovery {
                Some((project, lifecycle)) => self.read_scope_with_recovery(
                    project,
                    &sdable_core::session::SessionReadScope::Session(session_id.clone()),
                    Some(lifecycle),
                )?,
                None => self.read_session(session_id)?,
            };
            if sessions.session(session_id).is_none() {
                return Err("Session belongs to another Project or is unavailable".into());
            }
            sessions.active_turn_for_session(session_id)
        };
        let Some(turn) = turn else { return Ok(()) };
        let live = self
            .active_turns
            .lock()
            .map_err(|_| "active turn lock poisoned")?;
        if live.values().any(|live| &live.session_id == session_id)
            || self.runtime.has_session_turn_work(session_id.as_str())?
        {
            return Err(
                "The original Session Turn worker has not finished; result saving remains pending"
                    .into(),
            );
        }
        drop(live);
        self.stop_session_runtime(session_id.as_str())?;
        let result = self.mutate_family_for_stop(
            session_id,
            recovery.map_or(StopAccess::Business, |(project, lifecycle)| {
                StopAccess::Recovery(project, lifecycle)
            }),
            |store| {
                store.pause_message_queue(session_id, None);
                self.turn_authority
                    .apply(
                        store,
                        TurnLifecycleCommand::HostLossRecovery {
                            turn_id: turn.id.clone(),
                            diagnostic: None,
                            finished_at_ms: now_ms(),
                        },
                    )
                    .map(|_| ())
            },
        );
        if result.is_ok() {
            self.publish_interactions_for_turn(session_id, &turn.id);
            self.notify_queue_change_by_id(session_id);
        }
        result
    }

    pub(crate) fn settle_unknown_reviewer_execution(
        &self,
        project: &ProjectId,
        session_id: &SessionId,
        validate: impl FnOnce(
            &sdable_core::session::SessionStore,
            &sdable_core::session::AgentSession,
        ) -> Result<(), ErrorInput>,
    ) -> Result<bool, ErrorInput> {
        {
            let turns = self
                .active_turns
                .lock()
                .map_err(|_| "active turn lock poisoned")?;
            if turns
                .values()
                .any(|turn| &turn.session_id == session_id && &turn.project_id == project)
                || self.runtime.has_session_turn_work(session_id.as_str())?
            {
                return Err(
                    "The original reviewer execution is still active; stop it and retry".into(),
                );
            }
        }
        self.stop_session_runtime(session_id.as_str())?;
        let result = self.with_scope_owned(
            project,
            &sdable_core::session::SessionReadScope::Project,
            |store| {
                let session = store
                    .session(session_id)
                    .ok_or("Reviewer Session is unavailable")?;
                validate(store, &session)?;
                let mut next = store.clone();
                if let Some(orphan) = next.active_turn_for_session(session_id) {
                    self.turn_authority.apply(
                        &mut next,
                        TurnLifecycleCommand::HostLossRecovery {
                            turn_id: orphan.id,
                            diagnostic: None,
                            finished_at_ms: now_ms(),
                        },
                    )?;
                }
                let changed = next.settle_unknown_delivery(session_id)?;
                store.persist(next)?;
                Ok(changed)
            },
        );
        if result.is_ok() {
            self.notify_queue_change_by_id(session_id);
        }
        result
    }

    pub(crate) fn reconcile_stopped_session_turns(
        &self,
        session_ids: &[SessionId],
    ) -> Result<(), ErrorInput> {
        let mut failures = Vec::new();
        for session_id in session_ids {
            if let Err(error) = self.reconcile_stopped_turn(session_id) {
                failures.push(error.context(format!(
                    "Session {} Turn settlement is not confirmed",
                    session_id.as_str()
                )));
            }
        }
        if failures.is_empty() {
            Ok(())
        } else {
            Err(ErrorInput::combined(
                "One or more Agent Turns were not settled",
                failures,
            ))
        }
    }

    pub fn signal_project_turns(&self, project_id: &ProjectId) -> Result<Vec<String>, ErrorInput> {
        self.signal_project_turns_with_recovery(project_id, None)
    }
    pub(crate) fn signal_project_turns_with_recovery(
        &self,
        project_id: &ProjectId,
        recovery: Option<&Arc<crate::control_plane::project_handle::ProjectLifecycle>>,
    ) -> Result<Vec<String>, ErrorInput> {
        let turns = self
            .active_turns
            .lock()
            .map_err(|_| "Session Controller turn lock poisoned")?;
        let mut cancelled = BTreeSet::new();
        let mut durable_turns = Vec::new();
        for turn in turns.values().filter(|turn| &turn.project_id == project_id) {
            if turn.cancel.send(()).is_ok() {
                cancelled.insert(turn.session_id.as_str().to_string());
                durable_turns.push(turn.turn_id.clone());
            }
        }
        drop(turns);
        for session_id in &cancelled {
            self.cancel_interactions_for_session(session_id);
        }
        for turn_id in durable_turns {
            self.mutate_turn_for_stop(
                &turn_id,
                recovery.map_or(StopAccess::Business, |lifecycle| {
                    StopAccess::Recovery(project_id, lifecycle)
                }),
                |store| {
                    self.turn_authority
                        .apply(
                            store,
                            TurnLifecycleCommand::Cancelling {
                                turn_id: turn_id.clone(),
                            },
                        )
                        .map(|_| ())
                },
            )?;
        }
        Ok(cancelled.into_iter().collect())
    }

    fn cancel_one_turn_for_stop(
        &self,
        session_or_stream_id: &str,
        access: StopAccess<'_>,
    ) -> Result<(), ErrorInput> {
        let turns = self
            .active_turns
            .lock()
            .map_err(|_| "Session Controller turn lock poisoned")?;
        let turn = turns.get(session_or_stream_id).or_else(|| {
            turns
                .values()
                .find(|turn| turn.session_id.as_str() == session_or_stream_id)
        });
        let Some(turn) = turn else {
            let id = SessionId::from(session_or_stream_id.to_string());
            if self.runtime.has_session_turn_work(id.as_str())? {
                let unconfirmed = "The Session Turn worker has not finished; stop is not confirmed";
                if !matches!(access, StopAccess::Business) {
                    return Err(unconfirmed.into());
                }
                self.with_family_owned(&id, |store| {
                    let queue = store.message_queue(&id).map_err(ErrorInput::message)?;
                    if store.active_turn_for_session(&id).is_some()
                        || !queue.messages.iter().any(|message| {
                            message.state == sdable_core::session::QueueMessageState::Dispatching
                        })
                    {
                        return Err(unconfirmed.into());
                    }
                    let mut next = store.clone();
                    next.pause_message_queue(&id, None);
                    store.persist(next)
                })?;
                drop(turns);
                self.notify_queue_change_by_id(&id);
                return Ok(());
            }
            let result = self.mutate_family_for_stop(&id, access, |store| {
                if store.session(&id).is_none() {
                    return Err(sdable_core::session::SessionError::SessionNotFound(
                        id.clone(),
                    ));
                }
                store.pause_message_queue(&id, None);
                if let Some(pending) = store.pending_delegated_followup_turn(&id) {
                    store.release_delegated_followup(
                        &id,
                        &pending,
                        "Parent or child stopped before dispatch".into(),
                    )?;
                }
                if store
                    .session(&id)
                    .is_some_and(|session| session.parent_session_id.is_some())
                {
                    if store.turns_for_session(&id).is_empty() {
                        store.mark_delegation_start_failed(
                            &id,
                            "Parent or child stopped before dispatch".into(),
                        )?;
                    }
                    store.record_delegated_stop_boundary(&id)?;
                }
                if let Some(orphan) = store.active_turn_for_session(&id) {
                    self.turn_authority.apply(
                        store,
                        TurnLifecycleCommand::HostLossRecovery {
                            turn_id: orphan.id,
                            diagnostic: None,
                            finished_at_ms: now_ms(),
                        },
                    )?;
                }
                Ok(())
            });
            drop(turns);
            if result.is_ok() {
                self.notify_queue_change_by_id(&id);
            }
            return result;
        };
        let turn_id = turn.turn_id.clone();
        let session_id = turn.session_id.as_str().to_string();
        drop(turns);
        let session = SessionId::from(session_id.clone());
        let is_child = self
            .read_family_for_stop(&session, access)?
            .session(&session)
            .is_some_and(|value| value.parent_session_id.is_some());
        self.cancel_interactions_for_session(&session_id);
        if is_child {
            self.mutate_family_for_stop(&session, access, |store| {
                self.turn_authority.apply(
                    store,
                    TurnLifecycleCommand::Cancelling {
                        turn_id: turn_id.clone(),
                    },
                )?;
                store.pause_message_queue(&session, None);
                store.record_delegated_stop_boundary(&session)?;
                Ok(())
            })?;
        } else {
            self.mutate_turn_for_stop(&turn_id, access, |store| {
                self.turn_authority.apply(
                    store,
                    TurnLifecycleCommand::Cancelling {
                        turn_id: turn_id.clone(),
                    },
                )?;
                store.pause_message_queue(&session, None);
                Ok(())
            })?;
        }
        self.publish_interactions_for_turn(&SessionId::from(session_id.clone()), &turn_id);
        self.notify_queue_change_by_id(&SessionId::from(session_id.clone()));
        let turns = self
            .active_turns
            .lock()
            .map_err(|_| "Session Controller turn lock poisoned")?;
        if let Some(turn) = turns
            .get(session_or_stream_id)
            .or_else(|| {
                turns
                    .values()
                    .find(|turn| turn.session_id.as_str() == session_or_stream_id)
            })
            .filter(|turn| turn.turn_id == turn_id)
        {
            let _ = turn.cancel.send(());
        }
        Ok(())
    }
    fn read_family_for_stop(
        &self,
        session: &SessionId,
        access: StopAccess<'_>,
    ) -> Result<SessionStore, ErrorInput> {
        let project = match access {
            StopAccess::Business => return self.read_family(session),
            StopAccess::Recovery(project, _) | StopAccess::Continuation(project, _) => project,
        };
        let owner = self
            .owners
            .lock()
            .session_project(session)
            .ok_or("Session is unavailable")?;
        if &owner != project {
            return Err("Session belongs to another Project".into());
        }
        let scope = sdable_core::session::SessionReadScope::Family(session.clone());
        match access {
            StopAccess::Recovery(_, lifecycle) => self.read_recovery(project, &scope, lifecycle),
            StopAccess::Continuation(_, permit) => {
                self.read_continuation_scope(project, &scope, permit)
            }
            StopAccess::Business => unreachable!(),
        }
    }
    fn mutate_family_for_stop<F>(
        &self,
        session: &SessionId,
        access: StopAccess<'_>,
        mutate: F,
    ) -> Result<(), ErrorInput>
    where
        F: FnOnce(&mut SessionStore) -> Result<(), sdable_core::session::SessionError>,
    {
        let commit = |store: &mut project_stores::SessionStoreGuard| {
            let mut next = store.clone();
            mutate(&mut next).map_err(ErrorInput::source)?;
            store.persist(next)
        };
        let scope = sdable_core::session::SessionReadScope::Family(session.clone());
        match access {
            StopAccess::Business => self.with_family_owned(session, commit),
            StopAccess::Recovery(project, lifecycle) => {
                self.check_session_project(session, project)?;
                self.with_scope_recovery_owned(project, &scope, lifecycle, commit)
            }
            StopAccess::Continuation(project, permit) => {
                self.check_session_project(session, project)?;
                self.with_scope_continuation_owned(project, &scope, permit, commit)
            }
        }
    }
    fn check_session_project(
        &self,
        session: &SessionId,
        project: &ProjectId,
    ) -> Result<(), ErrorInput> {
        let owner = self
            .owners
            .lock()
            .session_project(session)
            .ok_or("Session is unavailable")?;
        if &owner != project {
            return Err("Session belongs to another Project".into());
        }
        Ok(())
    }
    fn check_turn_project(
        &self,
        turn: &sdable_core::session::TurnId,
        project: &ProjectId,
    ) -> Result<(), ErrorInput> {
        let owner = self
            .owners
            .lock()
            .turn_project(turn)
            .ok_or("Turn is unavailable")?;
        if &owner != project {
            return Err("Turn belongs to another Project".into());
        }
        Ok(())
    }
    fn mutate_turn_for_stop<F>(
        &self,
        turn: &sdable_core::session::TurnId,
        access: StopAccess<'_>,
        mutate: F,
    ) -> Result<(), ErrorInput>
    where
        F: FnOnce(&mut SessionStore) -> Result<(), sdable_core::session::SessionError>,
    {
        let commit = |store: &mut project_stores::SessionStoreGuard| {
            let mut next = store.clone();
            mutate(&mut next).map_err(ErrorInput::source)?;
            store.persist(next)
        };
        let scope = sdable_core::session::SessionReadScope::Turn(turn.clone());
        match access {
            StopAccess::Business => self.with_turn_state_owned(turn, commit),
            StopAccess::Recovery(project, lifecycle) => {
                self.check_turn_project(turn, project)?;
                self.with_scope_recovery_owned(project, &scope, lifecycle, commit)
            }
            StopAccess::Continuation(project, permit) => {
                self.check_turn_project(turn, project)?;
                self.with_scope_continuation_owned(project, &scope, permit, commit)
            }
        }
    }

    #[cfg(test)]
    pub(crate) fn project_stop_sessions(
        &self,
        project: &ProjectId,
    ) -> Result<Vec<sdable_core::session::AgentSession>, ErrorInput> {
        self.project_stop_sessions_with_recovery(project, None)
    }
    pub(crate) fn project_stop_sessions_with_recovery(
        &self,
        project: &ProjectId,
        recovery: Option<&Arc<crate::control_plane::project_handle::ProjectLifecycle>>,
    ) -> Result<Vec<sdable_core::session::AgentSession>, ErrorInput> {
        let durable = self.project_stop_candidate_ids_with_recovery(project, recovery)?;
        let index = self.read_scope_with_recovery(
            project,
            &sdable_core::session::SessionReadScope::Index,
            recovery,
        )?;
        let sessions = index.sessions_for_project(project);
        let mut ids = durable
            .iter()
            .cloned()
            .collect::<std::collections::BTreeSet<_>>();
        for id in &durable {
            if index.session(id).is_none() {
                return Err(ErrorInput::message(
                    "Unfinished Session disappeared from Project index",
                ));
            }
        }
        drop(index);
        let owned = self
            .runtime
            .owned_session_ids()?
            .into_iter()
            .collect::<std::collections::BTreeSet<_>>();
        for session in &sessions {
            if owned.contains(session.id.as_str()) {
                ids.insert(session.id.clone());
            }
        }
        ids.extend(
            self.active_turn_sessions()?
                .into_iter()
                .filter(|(owner, _)| owner == project)
                .map(|(_, id)| id),
        );
        for session in &sessions {
            if ids.contains(&session.id) {
                if let Some(parent) = &session.parent_session_id {
                    ids.insert(parent.clone());
                }
            }
        }
        Ok(sessions
            .into_iter()
            .filter(|session| ids.contains(&session.id))
            .collect())
    }

    pub fn signal_project_session_families(
        &self,
        project_id: &ProjectId,
    ) -> Result<(), ErrorInput> {
        self.signal_project_session_families_with_recovery(project_id, None)
    }
    pub(crate) fn signal_project_session_families_with_recovery(
        &self,
        project_id: &ProjectId,
        recovery: Option<&Arc<crate::control_plane::project_handle::ProjectLifecycle>>,
    ) -> Result<(), ErrorInput> {
        let parents = self
            .project_stop_sessions_with_recovery(project_id, recovery)?
            .into_iter()
            .filter(|session| session.parent_session_id.is_none())
            .map(|session| session.id)
            .collect::<std::collections::BTreeSet<_>>();
        for parent in &parents {
            self.cancel_one_turn_for_stop(
                parent.as_str(),
                recovery.map_or(StopAccess::Business, |lifecycle| {
                    StopAccess::Recovery(project_id, lifecycle)
                }),
            )?;
        }
        let children = self
            .project_stop_sessions_with_recovery(project_id, recovery)?
            .into_iter()
            .filter(|session| {
                session
                    .parent_session_id
                    .as_ref()
                    .is_some_and(|parent| parents.contains(parent))
            })
            .map(|session| session.id)
            .collect::<Vec<_>>();
        let mut failures = Vec::new();
        for child in children {
            if let Err(error) = self.cancel_one_turn_for_stop(
                child.as_str(),
                recovery.map_or(StopAccess::Business, |lifecycle| {
                    StopAccess::Recovery(project_id, lifecycle)
                }),
            ) {
                failures.push(error.context(format!(
                    "Cancellation failed for child Session {}",
                    child.as_str()
                )));
            }
        }
        if failures.is_empty() {
            Ok(())
        } else {
            Err(ErrorInput::combined(
                "One or more Agent Turns failed to cancel",
                failures,
            ))
        }
    }
}
