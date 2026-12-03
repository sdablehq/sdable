use super::*;
use sdable_core::{authority::ChangeId, session::SessionReadScope};

impl SessionController {
    pub(crate) fn stop_for_change_cleanup(
        &self,
        cleanup: &crate::control_plane::change::cleanup::AdmittedCleanup<'_>,
    ) -> Result<(), ErrorInput> {
        let (project, change) = cleanup.session_stop_target()?;
        let ids = self
            .read_scope(project, &SessionReadScope::Change(change.clone()))?
            .sessions_for_project(project)
            .into_iter()
            .filter(|session| session.change_id() == Some(change))
            .map(|session| session.id.as_str().to_owned())
            .collect::<Vec<_>>();
        if ids.is_empty() {
            return Ok(());
        }
        {
            let turns = self
                .active_turns
                .lock()
                .map_err(|_| "active turn lock poisoned")?;
            for turn in turns
                .values()
                .filter(|turn| ids.iter().any(|id| id == turn.session_id.as_str()))
            {
                let _ = turn.cancel.send(());
            }
        }
        self.runtime.owners.request_change_cleanup_close(
            &ids,
            Instant::now() + Duration::from_secs(2),
            |processes| self.receive_idle_instances(processes),
        )?;
        self.deactivate_change_sessions(project, change, &ids)?;
        self.runtime.release_closed_sessions(&ids)?;
        self.runtime.owners.finish_session_close(&ids)
    }

    fn deactivate_change_sessions(
        &self,
        project: &ProjectId,
        change: &ChangeId,
        ids: &[String],
    ) -> Result<(), ErrorInput> {
        let mut turns = self
            .active_turns
            .lock()
            .map_err(|_| "active turn lock poisoned")?;
        let owns = |turn: &ActiveSessionTurn| {
            &turn.project_id == project && ids.iter().any(|id| id == turn.session_id.as_str())
        };
        self.with_change_owned(project, change, |store| {
            for turn in turns.values().filter(|turn| owns(turn)) {
                turn.continuation.revoke();
            }
            let mut next = store.clone();
            for id in ids {
                let session_id = SessionId::from(id.clone());
                if next.session(&session_id).is_none() {
                    continue;
                }
                next.pause_message_queue(&session_id, None);
                let had_active_turn = next.active_turn_for_session(&session_id).is_some();
                if let Some(turn) = next.active_turn_for_session(&session_id) {
                    let reason = "Change cleanup stopped the local Session";
                    self.turn_authority
                        .apply(
                            &mut next,
                            TurnLifecycleCommand::CleanupStop {
                                turn_id: turn.id,
                                reason: reason.into(),
                                finished_at_ms: now_ms(),
                            },
                        )
                        .map_err(ErrorInput::source)?;
                }
                if !had_active_turn
                    && let Some(session) = next.session(&session_id)
                    && matches!(
                        session.status,
                        sdable_core::session::SessionStatus::Connected
                            | sdable_core::session::SessionStatus::Connecting
                    )
                {
                    next.record_connection(
                        &session_id,
                        format!("change-cleanup:{}:{}", id, session.revision),
                        session.revision,
                        sdable_core::session::SessionStatus::Disconnected,
                        None,
                    )
                    .map_err(ErrorInput::source)?;
                }
            }
            store.persist(next)
        })?;
        for close in self.runtime.idle_closes()? {
            if &close.project == project && ids.contains(&close.session) {
                close.continuation.revoke();
                self.runtime.forget_idle_close(&close)?;
                close.server.process.retire_idle_disconnect_write();
            }
        }
        let released = turns
            .extract_if(.., |_, turn| owns(turn))
            .map(|(_, turn)| turn)
            .collect::<Vec<_>>();
        drop(turns);
        for id in ids {
            mcp_registry::clear(id);
            self.cancel_interactions_for_session(id);
            self.notify_queue_change_by_id(&SessionId::from(id.clone()));
        }
        self.turn_changed.notify_all();
        self.turn_released_async.notify_waiters();
        for turn in released {
            self.turn_notifications
                .publish_release(&turn.session_id, &turn.turn_id);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sdable_core::{authority::Stage, session::TurnId};

    #[test]
    fn change_cleanup_retires_live_turn_and_rejects_late_writes() {
        let dir = tempfile::tempdir().unwrap();
        let controller = Arc::new(SessionController::new());
        let project = ProjectId::from("project".to_owned());
        use sdable_core::authority::{
            AuthorityStore, CommandId,
            cleanup::{CleanupKind, CleanupStep},
        };
        let mut authority = AuthorityStore::default();
        let record = authority
            .create_change(
                &project,
                CommandId::from("create".to_owned()),
                "Target".into(),
            )
            .unwrap();
        let change = record.id.clone();
        let path = dir.path().join("project.sqlite3");
        let changes =
            crate::control_plane::change::make_controller(authority, path.clone());
        let mut initial = SessionStore::default();
        let target = initial
            .open_change_session(
                &project,
                change.clone(),
                vec![],
                Stage::Draft,
                None,
                "codex".into(),
                "target".into(),
            )
            .unwrap()
            .id;
        let other = initial
            .open_change_session(
                &project,
                ChangeId::from("other".to_owned()),
                vec![],
                Stage::Draft,
                None,
                "claude".into(),
                "other".into(),
            )
            .unwrap()
            .id;
        initial
            .persist_project_delta(&path, &project, &SessionStore::default())
            .unwrap();
        controller.register(&project, path).unwrap();
        let register = |session: &SessionId, name: &str| {
            let (cancel, rx) = mpsc::channel();
            let turn = controller
                .register_turn(
                    name.into(),
                    project.clone(),
                    session.clone(),
                    "model".into(),
                    None,
                    None,
                    None,
                    TurnId::from(name.to_owned()),
                    "input".into(),
                    format!("assistant:{name}"),
                    cancel,
                )
                .unwrap();
            (turn, rx)
        };
        let (target_turn, cancellation) = register(&target, "target-turn");
        let (_other_turn, _other_cancellation) = register(&other, "other-turn");
        target_turn.mark_running().unwrap();
        controller
            .mark_session_turn_dispatched(target.as_str())
            .unwrap();
        let _worker = controller.begin_turn_work(target.as_str()).unwrap();

        let stop = || {
            let result = changes.cleanup_using(
                &project,
                &change,
                record.revision,
                CleanupKind::Delete,
                || {},
                |step, _, progress| {
                    assert_eq!(step, CleanupStep::SessionsStopped);
                    controller.stop_for_change_cleanup(progress)?;
                    Err("stop acknowledgement interrupted".into())
                },
            );
            assert_eq!(
                result.unwrap_err().as_error().to_string(),
                "stop acknowledgement interrupted"
            );
        };
        stop();

        assert!(cancellation.try_recv().is_ok());
        assert!(!controller.has_active_turn(target.as_str()));
        assert!(controller.has_active_turn(other.as_str()));
        assert!(target_turn.mark_running().is_err());
        assert!(target_turn.with_live_admission(|| ()).is_err());
        let snapshot = controller.read_family(&target).unwrap();
        assert!(snapshot.active_turn_for_session(&target).is_none());
        assert!(snapshot.message_queue(&target).unwrap().paused);
        assert_eq!(
            snapshot.session(&target).unwrap().status,
            sdable_core::session::SessionStatus::Disconnected
        );
        stop();
        assert!(controller.has_active_turn(other.as_str()));
    }
}
