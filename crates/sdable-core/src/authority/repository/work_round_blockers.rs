use super::*;
use crate::{
    error::{ErrorInput, ErrorScope},
    project_storage::BeginWritePolicy,
    session::{SessionId, TurnId},
    work_round::{
        HumanBlockerInput, RuntimeWorkRoundBlocker, WorkRound, WorkRoundBlocker,
        WorkRoundBlockerDecision, WorkRoundBlockerScope,
    },
    work_storage::round_blockers,
};

fn rejected(message: &'static str) -> ErrorInput {
    ErrorScope::named("changeAuthorityRejected")
        .rejection(message)
        .into()
}

impl AuthorityRepository {
    pub fn round_blockers(
        &self,
        project: &ProjectId,
        scope: &WorkRoundBlockerScope,
    ) -> Result<Vec<WorkRoundBlocker>, ErrorInput> {
        self.verify_project_owner(project)?;
        round_blockers::list(&self.db, scope, None)
    }

    pub fn pending_work_round_blocker_ids(
        &self,
        project: &ProjectId,
        scope: &WorkRoundBlockerScope,
    ) -> Result<Vec<String>, ErrorInput> {
        self.verify_project_owner(project)?;
        let mut statement = self.db.prepare(
            "SELECT id FROM work_round_blockers
             WHERE change_id=?1 AND attempt_id=?2 AND round_id=?3
               AND decision_command_id IS NULL
             ORDER BY report_id, ordinal",
        )?;
        let rows = statement.query_map(
            (
                scope.change_id.as_str(),
                scope.attempt_id.as_str(),
                &scope.round_id,
            ),
            |row| row.get(0),
        )?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn blockers_for_round(
        &self,
        project: &ProjectId,
        change: &ChangeId,
        round: &str,
    ) -> Result<Vec<WorkRoundBlocker>, ErrorInput> {
        self.verify_project_owner(project)?;
        let current: Option<(String, String)> = self
            .db
            .query_row(
                "SELECT attempt_id,id FROM work_rounds
             WHERE change_id=?1 AND id=?2",
                (change.as_str(), round),
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?;
        match current {
            Some((attempt, round_id)) => self.round_blockers(
                project,
                &WorkRoundBlockerScope {
                    change_id: change.clone(),
                    attempt_id: AttemptId::from(attempt),
                    round_id,
                },
            ),
            None => Ok(Vec::new()),
        }
    }

    pub fn runtime_work_round_blockers(
        &self,
        project: &ProjectId,
        change: &ChangeId,
    ) -> Result<Vec<RuntimeWorkRoundBlocker>, ErrorInput> {
        self.verify_project_owner(project)?;
        round_blockers::list_runtime(&self.db, change)
    }

    pub fn has_current_round_blocker(
        &self,
        project: &ProjectId,
        change: &ChangeId,
    ) -> Result<bool, ErrorInput> {
        current_pending(&self.db, project, change)
    }

    pub fn current_work_round_with_blocker_decision(
        &self,
        project: &ProjectId,
        change: &ChangeId,
    ) -> Result<Option<WorkRound>, ErrorInput> {
        let record: Option<String> = self.db.query_row(
            &format!("SELECT r.record_json FROM changes c JOIN work_rounds r
              ON r.change_id=c.id AND r.attempt_id=c.current_attempt_id
             WHERE {}=?1 AND c.id=?2 AND c.stage='Running' AND r.round_outcome IS NULL
               AND NOT EXISTS (SELECT 1 FROM work_round_workflows w
                 WHERE w.change_id=c.id AND w.playing=0)
               AND EXISTS (SELECT 1 FROM work_round_blockers b
                 WHERE b.change_id=r.change_id AND b.attempt_id=r.attempt_id
                   AND b.round_id=r.id AND b.decision_command_id IS NOT NULL)
             ORDER BY r.round_ordinal DESC,r.id DESC LIMIT 1", read::PROJECT_OWNER),
            (project.as_str(), change.as_str()),
            |row| row.get(0),
        ).optional()?;
        record
            .map(|record| serde_json::from_str(&record).map_err(ErrorInput::source))
            .transpose()
    }

    pub fn round_blockers_are_decided(
        &self,
        project: &ProjectId,
        scope: &WorkRoundBlockerScope,
    ) -> Result<bool, ErrorInput> {
        self.verify_project_owner(project)?;
        self.db.query_row(
            "SELECT EXISTS(SELECT 1 FROM work_round_blockers
                    WHERE change_id=?1 AND attempt_id=?2 AND round_id=?3)
               AND NOT EXISTS(SELECT 1 FROM work_round_blockers
                    WHERE change_id=?1 AND attempt_id=?2 AND round_id=?3 AND decision_command_id IS NULL)",
            (scope.change_id.as_str(), scope.attempt_id.as_str(), &scope.round_id),
            |row| row.get(0),
        ).map_err(ErrorInput::from)
    }

    pub fn report_round_blockers(
        &mut self,
        project: &ProjectId,
        scope: &WorkRoundBlockerScope,
        worker: &SessionId,
        turn: &TurnId,
        invocation: &str,
        content: &[HumanBlockerInput],
    ) -> Result<Vec<WorkRoundBlocker>, ErrorInput> {
        HumanBlockerInput::validate_submission(content)?;
        let tx = self.begin_project_write(project, BeginWritePolicy::ORDINARY)?;
        let round = require_current_round(&tx, project, scope)?;
        if round.worker_session_id != *worker || round.submission_id.is_some() {
            return Err(rejected(
                "The current worker cannot report a blocker after submitting Ready",
            ));
        }
        let old = round_blockers::list(&tx, scope, Some(invocation))?;
        if !old.is_empty() {
            return if old.len() == content.len()
                && old.iter().zip(content).all(|(item, expected)| {
                    item.content == *expected && item.origin_turn_id == *turn
                }) {
                Ok(old)
            } else {
                Err(rejected(
                    "Blocker report identity already binds different content",
                ))
            };
        }
        crate::authority_storage::require_writable_change(&tx, project, scope.change_id.as_str())?;
        let mut items = Vec::with_capacity(content.len());
        for (ordinal, value) in content.iter().enumerate() {
            let item = WorkRoundBlocker {
                id: format!(
                    "work-round-blocker:{}:{invocation}:{ordinal}",
                    scope.round_id
                ),
                scope: scope.clone(),
                origin_turn_id: turn.clone(),
                content: value.clone(),
                revision: 0,
                decision: None,
            };
            round_blockers::insert(&tx, invocation, ordinal as u32, &item)?;
            items.push(item);
        }
        tx.commit()?;
        Ok(items)
    }

    pub fn decide_round_blocker(
        &mut self,
        project: &ProjectId,
        scope: &WorkRoundBlockerScope,
        id: &str,
        expected_revision: u64,
        command: &str,
        decision: WorkRoundBlockerDecision,
    ) -> Result<(WorkRoundBlocker, bool), ErrorInput> {
        decision.validate()?;
        if command.trim().is_empty() {
            return Err(rejected(
                "Blocker decision requires its original command identity",
            ));
        }
        let tx = self.begin_project_write(project, BeginWritePolicy::ORDINARY)?;
        if let Some(prior) = round_blockers::by_command(&tx, command)? {
            return if prior.scope == *scope
                && prior.id == id
                && prior.revision.checked_sub(1) == Some(expected_revision)
                && prior.decision.as_ref() == Some(&decision)
            {
                Ok((prior, false))
            } else {
                Err(rejected(
                    "Blocker decision command already binds different input",
                ))
            };
        }
        let mut item = round_blockers::read(&tx, id)?
            .filter(|item| item.scope == *scope)
            .ok_or_else(|| rejected("Blocker does not belong to the supplied Change, Attempt and WorkRound"))?;
        if item.revision != expected_revision || item.decision.is_some() {
            return Err(rejected(
                "Blocker already has a decision or its revision changed",
            ));
        }
        item.revision = item
            .revision
            .checked_add(1)
            .ok_or_else(|| rejected("Blocker revision exhausted"))?;
        item.decision = Some(decision);
        crate::authority_storage::require_writable_change(&tx, project, item.scope.change_id.as_str())?;
        round_blockers::save_decision(&tx, &item, command)?;
        tx.commit()?;
        Ok((item, true))
    }
}

pub(super) fn current_pending(
    db: &Connection,
    project: &ProjectId,
    change: &ChangeId,
) -> Result<bool, ErrorInput> {
    db.query_row(
        &format!("SELECT EXISTS(
            SELECT 1 FROM work_round_blockers b
            JOIN changes c ON c.id=b.change_id AND c.current_attempt_id=b.attempt_id
            JOIN work_rounds r ON r.id=b.round_id
            WHERE {}=?1 AND b.change_id=?2 AND c.stage='Running'
              AND r.round_outcome IS NULL AND b.decision_command_id IS NULL
        )", read::PROJECT_OWNER),
        (project.as_str(), change.as_str()), |row| row.get(0),
    ).map_err(ErrorInput::from)
}

fn require_current_round(
    db: &Connection,
    project: &ProjectId,
    scope: &WorkRoundBlockerScope,
) -> Result<WorkRound, ErrorInput> {
    let json: Option<String> = db.query_row(
        &format!("SELECT r.record_json FROM work_rounds r JOIN changes c ON c.id=r.change_id
         WHERE {}=?1 AND c.id=?2 AND c.stage='Running' AND c.current_attempt_id=?3 AND r.id=?4", read::PROJECT_OWNER),
        (project.as_str(), scope.change_id.as_str(), scope.attempt_id.as_str(), &scope.round_id),
        |row| row.get(0),
    ).optional()?;
    let round: Option<WorkRound> = json.map(|raw| serde_json::from_str(&raw)).transpose()?;
    round
        .filter(|round| {
            round.is_open()
                && round.attempt_id == scope.attempt_id
                && round.change_id == scope.change_id
        })
        .ok_or_else(|| rejected("Blocker command targets an obsolete WorkRound"))
}

#[cfg(test)]
mod tests;
