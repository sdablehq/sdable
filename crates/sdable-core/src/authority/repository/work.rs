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
