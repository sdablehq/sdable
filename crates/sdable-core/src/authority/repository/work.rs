use super::*;
use crate::work_storage::{self, RecordSelection};
use crate::{
    action::ActionExecution,
    session::{AgentTurn, SessionStore},
};

#[derive(Debug)]
pub struct CommittedTurnReceipt {
    turn: crate::session::TurnId,
    action_id: String,
    changed: Vec<ActionExecution>,
}

impl CommittedTurnReceipt {
    pub fn adopt(
        self,
        sessions: &mut SessionStore,
    ) -> Result<Vec<ActionExecution>, crate::session::SessionError> {
        sessions.acknowledge_turn_receipt(&self.turn, &self.action_id)?;
        Ok(self.changed)
    }
}

#[cfg(test)]
mod runtime_read_tests {
    use super::*;
    use crate::action::{
        ActionDefinition, ActionKey, ActionStatus, ActionStep, ActionStepStatus,
        commit::{ActionCommit, ActionPostcondition},
        test_support::sample_execution,
    };
    use crate::work_storage::FixtureSelection;

    #[test]
    fn accept_observation_reads_only_original_request_and_matching_receipt() {
        let (_root, mut repo, change) = super::super::tests::repo();
        let project: ProjectId = "p".to_string().into();
        let running = super::super::tests::run(&mut repo, &change);
        let (ready, presented_basis) = super::super::tests::ready_with_basis(&mut repo, &running);
        let mut progress = AcceptProgress::new(
            project.clone(),
            change.id.clone(),
            ready.revision,
            "original".into(),
        );
        progress.presented_basis = Some(presented_basis);
        repo.update_change(&project, &change.id, &[], &[], |authority| {
            authority
                .set_accept_progress(progress.clone())
                .map_err(Into::into)
        })
        .unwrap();
        let definition = ActionDefinition::registered(ActionKey::AcceptChange);
        let mut action = sample_execution();
        action.id = "accept-action".to_string().into();
        action.project_id = project.clone();
        action.change_id = Some(change.id.clone());
        action.kind = ActionKey::AcceptChange;
        action.domain = definition.domain;
        action.presentation = definition.presentation;
        action.source_command_id = Some("recovery".into());
        action.result_summary = Some(serde_json::json!({"acceptCommandId":"original"}));
        action.steps = definition
            .steps
            .iter()
            .map(|key| ActionStep {
                key: (*key).into(),
                status: ActionStepStatus::Pending,
                ..Default::default()
            })
            .collect();
        repo.seed_domains_for_test(
            &project,
            &FixtureSelection::Change(change.id.clone()),
            |work| {
                work.actions
                    .put(action.clone())
                    .map_err(crate::error::ErrorInput::from)?;
                work.actions
                    .put(action.clone())
                    .map_err(crate::error::ErrorInput::from)
            },
        )
        .unwrap();
        action.revision = 1;
        repo.db.execute("INSERT INTO work_evidence(id,change_id,action_id,record_json) VALUES('unrelated-proof',?1,NULL,'{}')", [change.id.as_str()]).unwrap();
        let (actual, actions) = repo
            .accept_observation_snapshot(&project, &change.id, "recovery")
            .unwrap();
        assert_eq!(actual, Some(progress.clone()));
        assert_eq!(actions, vec![action]);
        assert!(
            repo.read_fixture_domains(&project, &FixtureSelection::Change(change.id.clone()))
                .is_err()
        );
        assert!(
            repo.accept_observation_snapshot(&project, &change.id, "other")
                .unwrap()
                .0
                .is_none()
        );
        assert_eq!(
            repo.accept_observation_snapshot(&project, &change.id, "original")
                .unwrap()
                .0,
            Some(progress)
        );
    }

    #[test]
    fn detail_and_verification_avoid_unrelated_action_history_and_receipts() {
        let root = tempfile::tempdir().unwrap();
        let project: ProjectId = "p".to_string().into();
        let mut repo =
            AuthorityRepository::create_project(&root.path().join("project.sqlite3"), &project)
                .unwrap();
        let change = repo
            .create_change(
                &project,
                "create".to_string().into(),
                CreateChangeInput {
                    title: "scope".into(),
                    description: "scope".into(),
                    ..Default::default()
                },
            )
            .unwrap();
        let mut active = sample_execution();
        active.id = "active".to_string().into();
        active.project_id = project.clone();
        active.change_id = Some(change.id.clone());
        let definition = ActionDefinition::registered(ActionKey::IntegratePreview);
        let mut pending = active.clone();
        pending.id = "pending".to_string().into();
        pending.kind = ActionKey::IntegratePreview;
        pending.domain = definition.domain;
        pending.presentation = definition.presentation;
        pending.status = ActionStatus::Completed;
        pending.material_basis = Some("basis".into());
        pending.steps = definition
            .steps
            .iter()
            .map(|key| ActionStep {
                key: (*key).into(),
                status: ActionStepStatus::Completed,
                ..Default::default()
            })
            .collect();
        repo.seed_change_domains_for_test(&project, &change.id, &[], &[], |_, work| {
            work.actions
                .put(active.clone())
                .map_err(crate::error::ErrorInput::source)?;
            work.actions
                .prepare_commit(ActionCommit {
                    execution: pending.clone(),
                    postcondition: ActionPostcondition::ProjectFiles { files: vec![] },
                })
                .map_err(crate::error::ErrorInput::source)?;
            Ok(())
        })
        .unwrap();
        let lease = repo.acquire_writer_lease(&project, "test").unwrap();
        let current_receipt = repo
            .prepare_change_effect(
                "effect".to_string().into(),
                &lease,
                &change.id,
                "current effect".into(),
            )
            .unwrap();
        repo.db.execute("INSERT INTO work_actions(id,change_id,action_id,record_json) VALUES('old',?1,'old','{\"status\":\"completed\"}')", [change.id.as_str()]).unwrap();
        repo.db.execute("INSERT INTO effect_receipts(id,project_id,change_id,lease_json,description,state) VALUES('old-effect',?1,?2,'{}','unrelated history','Settled')", rusqlite::params![project.as_str(), change.id.as_str()]).unwrap();
        repo.db.execute("INSERT INTO change_reviews(change_id,kind,ordinal,candidate_basis,revision,comments_json) VALUES(?1,'submitted',0,'old',1,'{}'),(?1,'submitted',1,'previous',2,'{\"requirements\":{},\"overall\":\"\"}'),(?1,'submitted',2,'latest',3,'{\"requirements\":{},\"overall\":\"\"}')", [change.id.as_str()]).unwrap();
        assert!(repo.read_change_fixture(&project, &change.id).is_err());
        let (authority, actions) = repo.change_detail_snapshot(&project, &change.id).unwrap();
        assert!(authority.changes().any(|item| item.id == change.id));
        assert_eq!(
            authority.effect_receipt(&current_receipt.id),
            Some(current_receipt)
        );
        assert!(authority.latest_rework_review(&change.id).is_none());
        assert!(actions.executions_for_project(&project).is_empty());
        let (proof_basis, _) = repo
            .change_verification_snapshot(&project, &change.id, change.revision)
            .unwrap();
        assert_eq!(
            proof_basis
                .latest_rework_review(&change.id)
                .unwrap()
                .candidate_basis,
            "latest"
        );
        repo.db.execute("INSERT INTO work_evidence(id,change_id,action_id,record_json) VALUES('broken-proof',?1,NULL,'{}')", [change.id.as_str()]).unwrap();
        repo.db
            .execute(
                "DELETE FROM work_actions WHERE id='old'",
                [],
            )
            .unwrap();
        let tx = repo.db.unchecked_transaction().unwrap();
        assert!(
            work_storage::read_fixture_domains(
                &tx,
                &project,
                &FixtureSelection::Change(change.id.clone())
            )
            .is_err()
        );
        tx.commit().unwrap();
        repo.db
            .execute(
                "UPDATE change_definitions SET documents_json='{}', fingerprint='confirmed-definition' WHERE change_id=?1",
                [change.id.as_str()],
            )
            .unwrap();
        let cards = repo
            .change_summaries(
                &project,
                std::slice::from_ref(&change.id),
                &SessionStore::default(),
            )
            .unwrap();
        assert!(cards.items[0].change.definition_fingerprint.is_none());
        let (action, same_snapshot) = repo
            .observe_historical_action(
                &project,
                &"active".to_string().into(),
                &SessionStore::default(),
            )
            .unwrap();
        assert_eq!(action.id.as_str(), "active");
        let current = same_snapshot.unwrap().unwrap();
        assert_eq!(current.projection.change.id, change.id);
        assert!(current.has_pending_commit);
        repo.db
            .execute(
                "UPDATE changes SET frozen_definition_json='{}' WHERE id=?1",
                [change.id.as_str()],
            )
            .unwrap();
        let (action, current) = repo
            .observe_historical_action(
                &project,
                &"active".to_string().into(),
                &SessionStore::default(),
            )
            .unwrap();
        assert_eq!(action.id.as_str(), "active");
        assert!(matches!(current, Some(Ok(_))));
    }
}

impl AuthorityRepository {
    pub fn accept_observation_snapshot(
        &self,
        project: &ProjectId,
        change: &ChangeId,
        request: &str,
    ) -> Result<(Option<AcceptProgress>, Vec<ActionExecution>), crate::error::ErrorInput> {
        let tx = crate::project_storage::read_transaction(&self.db)
            .map_err(crate::error::ErrorInput::from)?;
        self.verify_project_owner(project)?;
        let actions: Vec<_> = work_storage::actions_for_command(&tx, project, request)?
            .into_iter()
            .filter(|action| {
                action.kind == crate::action::ActionKey::AcceptChange
                    && action.change_id.as_ref() == Some(change)
            })
            .collect();
        let receipt_command: Option<String> = tx.query_row(
            "SELECT p.command_id FROM change_accept_progress p JOIN changes c ON c.id=p.change_id WHERE p.change_id=?1",
            [change.as_str()], |row| row.get(0),
        ).optional().map_err(crate::error::ErrorInput::from)?;
        let matches = receipt_command.as_ref().is_some_and(|command| {
            command == request
                || actions
                    .iter()
                    .any(|action| action.accept_command_id() == Some(command.as_str()))
        });
        let progress = if matches {
            Some(
                serde_json::from_value(read::imported_record_from(
                    &tx,
                    "accept_progress",
                    change.as_str(),
                    "authority_command_receipts",
                )?)
                .map_err(crate::error::ErrorInput::from)?,
            )
        } else {
            None
        };
        tx.commit().map_err(crate::error::ErrorInput::from)?;
        Ok((progress, actions))
    }
    pub fn settle_turn_receipt(
        &mut self,
        project: &ProjectId,
        sessions: &SessionStore,
        turn: &AgentTurn,
        action_id: &str,
    ) -> Result<CommittedTurnReceipt, crate::error::ErrorInput> {
        let selection = RecordSelection::Session(turn.session_id.clone());
        let tx =
            self.begin_project_write(project, crate::project_storage::BeginWritePolicy::ORDINARY)?;
        let before =
            work_storage::read_domain::<crate::action::ActionStore>(&tx, project, &selection)?;
        let mut after = before.clone();
        let changed = after
            .reconcile_turn_receipt(sessions, turn, action_id)
            .map_err(crate::error::ErrorInput::source)?;
        for pending in before.pending_commits() {
            let id = &pending.execution.id;
            if after
                .pending_commits()
                .iter()
                .any(|commit| &commit.execution.id == id)
                && serde_json::to_value(before.execution(id))
                    .map_err(crate::error::ErrorInput::source)?
                    != serde_json::to_value(after.execution(id))
                        .map_err(crate::error::ErrorInput::source)?
            {
                return Err("Action has an incomplete durable commit".into());
            }
        }
        let mut next = sessions.clone();
        next.acknowledge_turn_receipt(&turn.id, action_id)
            .map_err(crate::error::ErrorInput::source)?;
        let changes = work_storage::save_domain(&tx, project, &selection, &before, &after)?;
        crate::change_history::append_work_changes(&tx, project, &changes)
            .map_err(crate::error::ErrorInput::source)?;
        next.persist_owned_project_delta_in(&tx, project, sessions)
            .map_err(crate::error::ErrorInput::source)?;
        tx.commit().map_err(crate::error::ErrorInput::source)?;
        Ok(CommittedTurnReceipt {
            turn: turn.id.clone(),
            action_id: action_id.to_owned(),
            changed,
        })
    }
    pub fn review_session_summaries_for_sessions(
        &self,
        project: &ProjectId,
        ids: &[crate::session::SessionId],
    ) -> Result<Vec<work_storage::review_sessions::ReviewSessionSummary>, AuthorityError> {
        self.verify_project_owner(project).map_err(error)?;
        work_storage::review_sessions::read_for_sessions(&self.db, ids).map_err(error)
    }

    pub fn review_session_summaries(
        &self,
        project: &ProjectId,
    ) -> Result<Vec<work_storage::review_sessions::ReviewSessionSummary>, AuthorityError> {
        self.verify_project_owner(project).map_err(error)?;
        work_storage::review_sessions::read(&self.db).map_err(error)
    }

    pub fn actions_for_command(
        &self,
        project: &ProjectId,
        command_id: &str,
    ) -> Result<Vec<ActionExecution>, AuthorityError> {
        self.verify_project_owner(project).map_err(error)?;
        work_storage::actions_for_command(&self.db, project, command_id).map_err(error)
    }

    pub fn startup_recovery_actions(
        &self,
        project: &ProjectId,
        change: &ChangeId,
    ) -> Result<Vec<ActionExecution>, crate::error::ErrorInput> {
        use crate::error::ErrorInput;
        let tx = crate::project_storage::read_transaction(&self.db).map_err(ErrorInput::from)?;
        self.verify_project_owner(project)?;
        let actions = {
            let mut statement = tx
                .prepare(
                    "SELECT id, record_json FROM work_actions
                 WHERE change_id=?1
                   AND json_extract(record_json,'$.kind') IN ('approveAndRun','resumeChange')
                   AND json_extract(record_json,'$.status')<>'completed'
                 ORDER BY id",
                )
                .map_err(ErrorInput::from)?;
            let rows = statement
                .query_map([change.as_str()], |row| {
                    Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
                })
                .map_err(ErrorInput::from)?;
            rows.map(|row| {
                let (id, json) = row.map_err(ErrorInput::from)?;
                let action: ActionExecution =
                    serde_json::from_str(&json).map_err(ErrorInput::from)?;
                if action.id.as_str() != id
                    || &action.project_id != project
                    || action.change_id.as_ref() != Some(change)
                {
                    return Err("Startup Action identity differs from its indexed scope".into());
                }
                Ok(action)
            })
            .collect::<Result<Vec<_>, ErrorInput>>()?
        };
        tx.commit().map_err(ErrorInput::from)?;
        Ok(actions)
    }

    pub fn startup_implementation_goal_count(
        &self,
        project: &ProjectId,
        change: &ChangeId,
        attempt: &AttemptId,
        session: &crate::session::SessionId,
    ) -> Result<usize, crate::error::ErrorInput> {
        use crate::error::ErrorInput;
        self.verify_project_owner(project)?;
        self.db
            .query_row(
                "SELECT COUNT(*) FROM (SELECT 1 FROM work_actions
             WHERE change_id=?1 AND session_id=?2
               AND json_extract(record_json,'$.kind')='implementChange'
               AND json_extract(record_json,'$.attemptId')=?3 LIMIT 2)",
                (
                    change.as_str(),
                    session.as_str(),
                    attempt.as_str(),
                ),
                |row| row.get::<_, u32>(0).map(|count| count as usize),
            )
            .map_err(ErrorInput::from)
    }

    pub fn actions_for_accept(
        &self,
        project: &ProjectId,
        change: &ChangeId,
        accept_command: &str,
    ) -> Result<Vec<ActionExecution>, crate::error::ErrorInput> {
        self.verify_project_owner(project)?;
        let tx = crate::project_storage::read_transaction(&self.db)
            .map_err(crate::error::ErrorInput::from)?;
        let ids = {
            let mut query = tx
                .prepare(
                    "SELECT id FROM work_actions WHERE change_id=?1
                 AND json_extract(record_json,'$.kind')='acceptChange'
                 AND (json_extract(record_json,'$.resultSummary.acceptCommandId')=?2
                   OR (json_extract(record_json,'$.sourceCommandId')=?2
                     AND json_extract(record_json,'$.resultSummary.acceptCommandId') IS NULL))
                 ORDER BY id",
                )
                .map_err(crate::error::ErrorInput::from)?;
            let ids = query
                .query_map((change.as_str(), accept_command), |row| {
                    row.get::<_, String>(0)
                })
                .map_err(crate::error::ErrorInput::from)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(crate::error::ErrorInput::from)?;
            ids
        };
        let mut actions = Vec::new();
        for id in ids {
            let id = crate::action::ActionExecutionId::from(id);
            let work = work_storage::load_action_observation(&tx, project, &id)?;
            if let Some(action) = work.execution(&id) {
                actions.push(action.clone());
            }
        }
        tx.commit().map_err(crate::error::ErrorInput::from)?;
        Ok(actions)
    }
}
