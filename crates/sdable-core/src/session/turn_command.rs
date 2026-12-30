use super::*;

use crate::{error::ErrorInput, project_storage::DatabaseIdentity};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

#[derive(Default)]
pub struct SessionTurnAuthority(Arc<()>);

#[derive(Clone)]
pub struct TurnProjectRegistration(Arc<RegisteredProject>);

#[derive(Debug)]
pub(super) struct RegisteredProject {
    authority: Arc<()>,
    path: PathBuf,
    project: ProjectId,
    database: DatabaseIdentity,
    _physical: Option<Arc<crate::managed_storage::WriterLease>>,
    lease: Arc<crate::authority_storage::owner::SessionTurnWriterLease>,
}

impl SessionTurnAuthority {
    pub fn register_project(
        &self,
        project: &crate::Project,
        lease: &Arc<crate::managed_storage::WriterLease>,
    ) -> Result<TurnProjectRegistration, ErrorInput> {
        let target =
            crate::project_storage::project_lease_path(project).map_err(ErrorInput::source)?;
        if lease.target() != target {
            return Err(ErrorInput::source(SessionError::TurnWriterMismatch));
        }
        let paths = crate::project_storage::ProjectDataPaths::for_project(project)
            .map_err(ErrorInput::source)?;
        self.register(&paths.database, &project.id, Some(lease.clone()))
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn register_fixture(
        &self,
        path: &Path,
        project: &ProjectId,
    ) -> Result<TurnProjectRegistration, ErrorInput> {
        self.register(path, project, None)
    }

    fn register(
        &self,
        path: &Path,
        project: &ProjectId,
        physical: Option<Arc<crate::managed_storage::WriterLease>>,
    ) -> Result<TurnProjectRegistration, ErrorInput> {
        let (database, lease) =
            crate::authority_storage::owner::claim_session_turn_writer(path, project)?;
        Ok(TurnProjectRegistration(Arc::new(RegisteredProject {
            authority: self.0.clone(),
            path: path.to_owned(),
            project: project.clone(),
            database,
            _physical: physical,
            lease,
        })))
    }

    pub fn apply(
        &self,
        store: &mut SessionStore,
        command: TurnLifecycleCommand,
    ) -> Result<AgentTurn, SessionError> {
        if !store.turn_writer.upgrade().is_some_and(|basis| {
            basis.registration.lease.is_open()
                && Arc::ptr_eq(&basis.registration.authority, &self.0)
        }) {
            return Err(SessionError::TurnWriterMismatch);
        }
        store.apply_turn_command(command)
    }
}

impl TurnProjectRegistration {
    pub fn database_path(&self) -> &Path {
        &self.0.path
    }

    pub fn read_scope(
        &self,
        scope: &SessionReadScope,
    ) -> Result<(SessionStore, SessionWriteScope), ErrorInput> {
        self.bind(SessionStore::read_project_scope_owned_with_identity(
            &self.0.path,
            &self.0.project,
            scope,
        )?)
    }

    pub fn read_restart(&self) -> Result<(SessionStore, SessionWriteScope), ErrorInput> {
        self.bind(SessionStore::read_project_snapshot_owned_with_identity(
            &self.0.path,
            &self.0.project,
        )?)
    }

    fn bind(
        &self,
        (mut store, identity): (SessionStore, DatabaseIdentity),
    ) -> Result<(SessionStore, SessionWriteScope), ErrorInput> {
        if identity != self.0.database || !self.0.lease.is_open() {
            return Err(ErrorInput::source(SessionError::TurnWriterMismatch));
        }
        let scope = SessionWriteScope(Arc::new(WriteBasis {
            registration: self.0.clone(),
        }));
        store.turn_writer = Arc::downgrade(&scope.0);
        Ok((store, scope))
    }
}

#[derive(Debug)]
pub(super) struct WriteBasis {
    registration: Arc<RegisteredProject>,
}

pub struct SessionWriteScope(Arc<WriteBasis>);

impl SessionWriteScope {
    fn require_snapshot(&self, store: &SessionStore) -> Result<(), SessionError> {
        if self.0.registration.lease.is_open() && store.turn_writer.ptr_eq(&Arc::downgrade(&self.0))
        {
            Ok(())
        } else {
            Err(SessionError::TurnWriterMismatch)
        }
    }

    fn advance(&mut self, store: &mut SessionStore) {
        store.history_edits.clear();
        self.0 = Arc::new(WriteBasis {
            registration: self.0.registration.clone(),
        });
        store.turn_writer = Arc::downgrade(&self.0);
    }

    pub fn persist(
        &mut self,
        previous: &SessionStore,
        next: &mut SessionStore,
        read_marker: bool,
        busy: &mut bool,
    ) -> Result<(), SessionError> {
        self.require_snapshot(previous)?;
        self.require_snapshot(next)?;
        let registration = &self.0.registration;
        next.persist_project_delta_observed(
            &registration.path,
            &registration.project,
            previous,
            registration.database,
            read_marker,
            busy,
        )?;
        self.advance(next);
        Ok(())
    }

    pub fn adopt(&mut self, next: &mut SessionStore) -> Result<(), SessionError> {
        self.require_snapshot(next)?;
        self.advance(next);
        Ok(())
    }
}

#[derive(Debug, Clone)]
pub struct TurnBeginCommand {
    pub turn_id: TurnId,
    pub session_id: SessionId,
    pub model: String,
    pub reasoning_effort: Option<String>,
    pub service_tier: Option<String>,
    pub permission_mode: Option<String>,
    pub input_fingerprint: String,
    pub event_id: String,
    pub started_at_ms: u64,
}

#[derive(Debug, Clone)]
pub enum TurnAnchorCommand {
    SettleAssistant {
        interrupted: bool,
        provider_turn_id: Option<String>,
        replaces_event_id: Option<String>,
    },
    Correct {
        expected_user_event_id: String,
        corrected_user: SessionEvent,
        corrected_assistant: SessionEvent,
    },
}

#[derive(Debug, Clone)]
pub enum TurnLifecycleCommand {
    Begin(TurnBeginCommand),
    Running {
        turn_id: TurnId,
    },
    Dispatched {
        turn_id: TurnId,
    },
    PromptReceipt {
        turn_id: TurnId,
        delivery: PromptDelivery,
    },
    Streaming {
        turn_id: TurnId,
    },
    Settling {
        turn_id: TurnId,
    },
    Cancelling {
        turn_id: TurnId,
    },
    Completed {
        turn_id: TurnId,
        provider_turn_id: Option<String>,
        finished_at_ms: u64,
        anchor: Option<TurnAnchorCommand>,
    },
    Interrupted {
        turn_id: TurnId,
        provider_turn_id: Option<String>,
        diagnostic: Option<String>,
        finished_at_ms: u64,
        anchor: Option<TurnAnchorCommand>,
    },
    Failed {
        turn_id: TurnId,
        diagnostic: String,
        finished_at_ms: u64,
        anchor: Option<TurnAnchorCommand>,
    },
    Unknown {
        turn_id: TurnId,
        diagnostic: String,
        finished_at_ms: u64,
        anchor: Option<TurnAnchorCommand>,
    },
    NotDispatched {
        turn_id: TurnId,
        diagnostic: String,
        finished_at_ms: u64,
    },
    HostLossRecovery {
        turn_id: TurnId,
        diagnostic: Option<String>,
        finished_at_ms: u64,
    },
    CleanupStop {
        turn_id: TurnId,
        reason: String,
        finished_at_ms: u64,
    },
}

impl SessionStore {
    pub(super) fn require_registered_writer(
        &self,
        project: &ProjectId,
        database: Option<DatabaseIdentity>,
    ) -> Result<(), SessionError> {
        let Some(basis) = self.turn_writer.upgrade() else {
            return Err(SessionError::TurnWriterMismatch);
        };
        let owner = &basis.registration;
        if &owner.project != project || !owner.lease.is_open() || database != Some(owner.database) {
            return Err(SessionError::TurnWriterMismatch);
        }
        Ok(())
    }

    pub(super) fn apply_turn_command(
        &mut self,
        command: TurnLifecycleCommand,
    ) -> Result<AgentTurn, SessionError> {
        let mut next = self.clone();
        let result = next.apply_turn_command_in_place(command)?;
        *self = next;
        Ok(result)
    }

    fn apply_turn_command_in_place(
        &mut self,
        command: TurnLifecycleCommand,
    ) -> Result<AgentTurn, SessionError> {
        match command {
            TurnLifecycleCommand::Begin(command) => self.begin_turn_internal(
                command.turn_id,
                &command.session_id,
                command.model,
                command.reasoning_effort,
                command.service_tier,
                command.permission_mode,
                command.input_fingerprint,
                command.event_id,
                command.started_at_ms,
            ),
            TurnLifecycleCommand::Running { turn_id } => self.mark_turn_running_internal(&turn_id),
            TurnLifecycleCommand::Dispatched { turn_id } => {
                self.mark_turn_dispatched_internal(&turn_id)
            }
            TurnLifecycleCommand::PromptReceipt { turn_id, delivery } => {
                let turn = self
                    .turn(&turn_id)
                    .ok_or_else(|| SessionError::TurnNotFound(turn_id.clone()))?;
                if !turn.status.is_terminal()
                    && let Some(queue) = self.message_queues.get_mut(&turn.session_id)
                {
                    queue.observe_prompt(&turn_id, delivery);
                }
                Ok(turn)
            }
            TurnLifecycleCommand::Streaming { turn_id } => {
                self.mark_turn_streaming_internal(&turn_id)
            }
            TurnLifecycleCommand::Settling { turn_id } => {
                self.mark_turn_settling_internal(&turn_id)
            }
            TurnLifecycleCommand::Cancelling { turn_id } => {
                self.mark_turn_cancelling_internal(&turn_id)
            }
            TurnLifecycleCommand::Completed {
                turn_id,
                provider_turn_id,
                finished_at_ms,
                anchor,
            } => self.finish_with_anchor(
                &turn_id,
                AgentTurnStatus::Completed,
                provider_turn_id,
                None,
                finished_at_ms,
                anchor,
                false,
                false,
            ),
            TurnLifecycleCommand::Interrupted {
                turn_id,
                provider_turn_id,
                diagnostic,
                finished_at_ms,
                anchor,
            } => self.finish_with_anchor(
                &turn_id,
                AgentTurnStatus::Interrupted,
                provider_turn_id,
                diagnostic,
                finished_at_ms,
                anchor,
                false,
                false,
            ),
            TurnLifecycleCommand::Failed {
                turn_id,
                diagnostic,
                finished_at_ms,
                anchor,
            } => self.finish_with_anchor(
                &turn_id,
                AgentTurnStatus::Failed,
                None,
                Some(diagnostic),
                finished_at_ms,
                anchor,
                false,
                false,
            ),
            TurnLifecycleCommand::Unknown {
                turn_id,
                diagnostic,
                finished_at_ms,
                anchor,
            } => self.finish_with_anchor(
                &turn_id,
                AgentTurnStatus::Interrupted,
                None,
                Some(diagnostic),
                finished_at_ms,
                anchor,
                true,
                true,
            ),
            TurnLifecycleCommand::NotDispatched {
                turn_id,
                diagnostic,
                finished_at_ms,
            } => self.finish_turn_not_dispatched_internal(&turn_id, diagnostic, finished_at_ms),
            TurnLifecycleCommand::HostLossRecovery {
                turn_id,
                diagnostic,
                finished_at_ms,
            } => self.reconcile_turn_after_host_loss_with_error_internal(
                &turn_id,
                diagnostic,
                finished_at_ms,
            ),
            TurnLifecycleCommand::CleanupStop {
                turn_id,
                reason,
                finished_at_ms,
            } => {
                let turn = self
                    .turn(&turn_id)
                    .ok_or_else(|| SessionError::TurnNotFound(turn_id.clone()))?;
                if turn.status.is_terminal() {
                    return Ok(turn);
                }
                let session_id = turn.session_id.clone();
                self.pause_message_queue(&session_id, None);
                let result = if matches!(
                    turn.phase,
                    AgentTurnPhase::Dispatched
                        | AgentTurnPhase::Streaming
                        | AgentTurnPhase::Settling
                ) {
                    self.finish_turn_unknown_internal(&turn_id, reason, finished_at_ms)
                } else {
                    self.finish_turn_internal(
                        &turn_id,
                        AgentTurnStatus::Interrupted,
                        None,
                        Some(reason),
                        finished_at_ms,
                    )
                }?;
                self.record_cleanup_disconnection(&session_id, &turn_id)?;
                Ok(result)
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn finish_with_anchor(
        &mut self,
        turn_id: &TurnId,
        status: AgentTurnStatus,
        provider_turn_id: Option<String>,
        diagnostic: Option<String>,
        finished_at_ms: u64,
        anchor: Option<TurnAnchorCommand>,
        unknown: bool,
        disconnect: bool,
    ) -> Result<AgentTurn, SessionError> {
        let current = self
            .turn(turn_id)
            .ok_or_else(|| SessionError::TurnNotFound(turn_id.clone()))?;
        if current.status.is_terminal() {
            self.record_managed_child_result(&current.session_id, turn_id)?;
            return Ok(current);
        }
        let result = if unknown {
            self.finish_turn_unknown_internal(
                turn_id,
                diagnostic.unwrap_or_default(),
                finished_at_ms,
            )?
        } else {
            self.finish_turn_internal(
                turn_id,
                status,
                provider_turn_id,
                diagnostic,
                finished_at_ms,
            )?
        };
        if let Some(anchor) = anchor {
            let interrupted = result.status != AgentTurnStatus::Completed;
            self.apply_anchor(turn_id, Some(normalize_anchor(anchor, interrupted)))?;
        }
        if disconnect {
            self.record_unknown_disconnection(&result)?;
        }
        Ok(result)
    }

    fn record_unknown_disconnection(&mut self, turn: &AgentTurn) -> Result<(), SessionError> {
        let session = self
            .session(&turn.session_id)
            .ok_or_else(|| SessionError::SessionNotFound(turn.session_id.clone()))?;
        self.record_connection(
            &turn.session_id,
            format!("turn-transport-lost:{}", turn.id.as_str()),
            session.revision,
            SessionStatus::Disconnected,
            turn.error.clone(),
        )?;
        Ok(())
    }

    fn record_cleanup_disconnection(
        &mut self,
        session_id: &SessionId,
        turn_id: &TurnId,
    ) -> Result<(), SessionError> {
        let Some(session) = self.session(session_id) else {
            return Err(SessionError::SessionNotFound(session_id.clone()));
        };
        if !matches!(
            session.status,
            SessionStatus::Connected | SessionStatus::Connecting
        ) {
            return Ok(());
        }
        self.record_connection(
            session_id,
            format!(
                "change-cleanup:{}:{}",
                session_id.as_str(),
                turn_id.as_str()
            ),
            session.revision,
            SessionStatus::Disconnected,
            None,
        )?;
        Ok(())
    }

    fn apply_anchor(
        &mut self,
        turn_id: &TurnId,
        anchor: Option<TurnAnchorCommand>,
    ) -> Result<(), SessionError> {
        let Some(anchor) = anchor else {
            return Ok(());
        };
        match anchor {
            TurnAnchorCommand::SettleAssistant {
                interrupted,
                provider_turn_id,
                replaces_event_id,
            } => {
                self.settle_assistant_anchor_internal(
                    turn_id,
                    provider_turn_id,
                    interrupted,
                    replaces_event_id,
                )?;
            }
            TurnAnchorCommand::Correct {
                expected_user_event_id,
                corrected_user,
                corrected_assistant,
            } => {
                let session_id = self
                    .turn(turn_id)
                    .ok_or_else(|| SessionError::TurnNotFound(turn_id.clone()))?
                    .session_id;
                self.commit_correction_internal(
                    &session_id,
                    &expected_user_event_id,
                    corrected_user,
                    corrected_assistant,
                )?;
            }
        }
        Ok(())
    }
}

fn normalize_anchor(anchor: TurnAnchorCommand, interrupted: bool) -> TurnAnchorCommand {
    match anchor {
        TurnAnchorCommand::SettleAssistant {
            provider_turn_id,
            replaces_event_id,
            ..
        } => TurnAnchorCommand::SettleAssistant {
            interrupted,
            provider_turn_id,
            replaces_event_id,
        },
        TurnAnchorCommand::Correct {
            expected_user_event_id,
            corrected_user,
            mut corrected_assistant,
        } => {
            corrected_assistant.interrupted = interrupted;
            TurnAnchorCommand::Correct {
                expected_user_event_id,
                corrected_user,
                corrected_assistant,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::SessionSpace;

    fn open_turn(label: &str) -> (SessionStore, SessionId, TurnId) {
        let mut store = SessionStore::default();
        let session = store
            .open_global_session(
                &crate::ProjectId::from(format!("project:{label}")),
                SessionSpace::Changes,
                "agent".into(),
                format!("open:{label}"),
            )
            .unwrap();
        let turn = TurnId::from(format!("turn:{label}"));
        store
            .apply_turn_command(TurnLifecycleCommand::Begin(TurnBeginCommand {
                turn_id: turn.clone(),
                session_id: session.id.clone(),
                model: "model".into(),
                reasoning_effort: None,
                service_tier: None,
                permission_mode: None,
                input_fingerprint: format!("input:{label}"),
                event_id: format!("assistant:{label}"),
                started_at_ms: 1,
            }))
            .unwrap();
        (store, session.id, turn)
    }

    #[test]
    fn registered_writer_rejects_a_foreign_command_and_releases_on_close() {
        let directory = tempfile::tempdir().unwrap();
        let (initial, session, turn) = open_turn("writer");
        let project = crate::Project {
            id: initial.session(&session).unwrap().project_id,
            name: "writer".into(),
            source_path: directory.path().into(),
            sdable_path: directory.path().into(),
            management_path: directory.path().into(),
            git_status: crate::GitStatus::Existing,
        };
        let paths = crate::project_storage::ProjectDataPaths::for_project(&project).unwrap();
        std::fs::create_dir_all(&paths.root).unwrap();
        let path = paths.database;
        SessionStore::create_project_database(&path, &project.id, &initial).unwrap();
        let lease = Arc::new(
            crate::managed_storage::WriterLease::try_acquire(
                &crate::project_storage::project_lease_path(&project).unwrap(),
            )
            .unwrap(),
        );
        let wrong = Arc::new(
            crate::managed_storage::WriterLease::try_acquire(&directory.path().join("other"))
                .unwrap(),
        );

        let owner = SessionTurnAuthority::default();
        let other = SessionTurnAuthority::default();
        let refused = other.register_project(&project, &wrong).err().unwrap();
        assert_eq!(
            refused.find_source::<SessionError>(),
            Some(&SessionError::TurnWriterMismatch)
        );
        let registration = owner.register_project(&project, &lease).unwrap();
        let duplicate = other.register_project(&project, &lease).err().unwrap();
        assert_eq!(
            duplicate.find_source::<SessionError>(),
            Some(&SessionError::TurnWriterMismatch)
        );
        let (mut snapshot, scope) = registration
            .read_scope(&SessionReadScope::Turn(turn.clone()))
            .unwrap();
        let before = serde_json::to_value(&snapshot).unwrap();
        let command = TurnLifecycleCommand::Running {
            turn_id: turn.clone(),
        };
        assert_eq!(
            other.apply(&mut snapshot, command.clone()).unwrap_err(),
            SessionError::TurnWriterMismatch
        );
        assert_eq!(serde_json::to_value(&snapshot).unwrap(), before);
        drop(scope);
        drop(registration);

        let replacement = other.register_project(&project, &lease).unwrap();
        let (mut current, mut current_scope) = replacement.read_restart().unwrap();
        assert_eq!(
            owner.apply(&mut snapshot, command.clone()).unwrap_err(),
            SessionError::TurnWriterMismatch
        );
        assert_eq!(
            current_scope.require_snapshot(&snapshot),
            Err(SessionError::TurnWriterMismatch)
        );
        let before_write = current.clone();
        assert_eq!(
            other.apply(&mut current, command.clone()).unwrap().status,
            AgentTurnStatus::Running
        );
        current_scope
            .persist(&before_write, &mut current, false, &mut false)
            .unwrap();
        assert_eq!(
            current_scope.require_snapshot(&before_write),
            Err(SessionError::TurnWriterMismatch)
        );
        crate::authority_storage::owner::close(&path);
        assert_eq!(
            other.apply(&mut current, command).unwrap_err(),
            SessionError::TurnWriterMismatch
        );
        assert_eq!(
            current_scope.require_snapshot(&current),
            Err(SessionError::TurnWriterMismatch)
        );
    }

    #[test]
    fn terminal_commands_preserve_the_first_result_and_cancellation_anchor() {
        let (mut store, session, turn) = open_turn("completed");
        store
            .apply_turn_command(TurnLifecycleCommand::Running {
                turn_id: turn.clone(),
            })
            .unwrap();
        let completed = store
            .apply_turn_command(TurnLifecycleCommand::Completed {
                turn_id: turn.clone(),
                provider_turn_id: Some("provider:completed".into()),
                finished_at_ms: 2,
                anchor: Some(TurnAnchorCommand::SettleAssistant {
                    interrupted: false,
                    provider_turn_id: Some("provider:completed".into()),
                    replaces_event_id: None,
                }),
            })
            .unwrap();
        assert_eq!(completed.status, AgentTurnStatus::Completed);
        assert_eq!(completed.outcome, Some(AgentTurnOutcome::Completed));
        assert_eq!(
            store
                .anchor(&session, "assistant:completed")
                .unwrap()
                .interrupted,
            false
        );
        let anchors = store.anchors_for_session(&session);
        let late = store
            .apply_turn_command(TurnLifecycleCommand::Unknown {
                turn_id: turn.clone(),
                diagnostic: "late".into(),
                finished_at_ms: 3,
                anchor: Some(TurnAnchorCommand::SettleAssistant {
                    interrupted: true,
                    provider_turn_id: None,
                    replaces_event_id: None,
                }),
            })
            .unwrap();
        assert_eq!(late, completed);
        assert_eq!(store.anchors_for_session(&session), anchors);

        let (mut cancelled, cancelled_session, cancelled_turn) = open_turn("cancelled");
        cancelled
            .apply_turn_command(TurnLifecycleCommand::Running {
                turn_id: cancelled_turn.clone(),
            })
            .unwrap();
        cancelled
            .apply_turn_command(TurnLifecycleCommand::Cancelling {
                turn_id: cancelled_turn.clone(),
            })
            .unwrap();
        let interrupted = cancelled
            .apply_turn_command(TurnLifecycleCommand::Completed {
                turn_id: cancelled_turn,
                provider_turn_id: None,
                finished_at_ms: 4,
                anchor: Some(TurnAnchorCommand::SettleAssistant {
                    interrupted: false,
                    provider_turn_id: None,
                    replaces_event_id: None,
                }),
            })
            .unwrap();
        assert_eq!(interrupted.status, AgentTurnStatus::Interrupted);
        assert_eq!(interrupted.outcome, Some(AgentTurnOutcome::Interrupted));
        assert!(
            cancelled
                .anchor(&cancelled_session, "assistant:cancelled")
                .unwrap()
                .interrupted
        );
    }

    #[test]
    fn recovery_and_cleanup_stop_follow_the_observed_phase() {
        let (mut accepted, _, accepted_turn) = open_turn("accepted");
        let failed = accepted
            .apply_turn_command(TurnLifecycleCommand::HostLossRecovery {
                turn_id: accepted_turn,
                diagnostic: None,
                finished_at_ms: 2,
            })
            .unwrap();
        assert_eq!(failed.status, AgentTurnStatus::Failed);
        assert_eq!(failed.outcome, Some(AgentTurnOutcome::Failed));

        let (mut dispatching, _, dispatching_turn) = open_turn("dispatching");
        dispatching
            .apply_turn_command(TurnLifecycleCommand::Running {
                turn_id: dispatching_turn.clone(),
            })
            .unwrap();
        let unknown = dispatching
            .apply_turn_command(TurnLifecycleCommand::HostLossRecovery {
                turn_id: dispatching_turn,
                diagnostic: None,
                finished_at_ms: 2,
            })
            .unwrap();
        assert_eq!(unknown.status, AgentTurnStatus::Interrupted);
        assert_eq!(unknown.outcome, Some(AgentTurnOutcome::Unknown));
        assert!(unknown.error.unwrap().contains("after dispatch"));

        let (mut dispatched, _, dispatched_turn) = open_turn("dispatched");
        dispatched
            .apply_turn_command(TurnLifecycleCommand::Running {
                turn_id: dispatched_turn.clone(),
            })
            .unwrap();
        dispatched
            .apply_turn_command(TurnLifecycleCommand::Dispatched {
                turn_id: dispatched_turn.clone(),
            })
            .unwrap();
        let unknown = dispatched
            .apply_turn_command(TurnLifecycleCommand::CleanupStop {
                turn_id: dispatched_turn,
                reason: "cleanup".into(),
                finished_at_ms: 3,
            })
            .unwrap();
        assert_eq!(unknown.status, AgentTurnStatus::Interrupted);
        assert_eq!(unknown.outcome, Some(AgentTurnOutcome::Unknown));
    }
}
