use super::*;
use crate::{
    action::{ActionExecution, ActionExecutionId, ActionKey},
    error::ErrorInput,
    session::{ChangeSessionRead, SessionSummarySource},
    work_storage,
};

pub struct HistoricalActionCurrent {
    pub projection: ChangeListProjection,
    pub attempt: Option<AttemptRecord>,
    pub accept_progress: Option<AcceptProgress>,
    pub effect_receipts: Vec<EffectReceipt>,
    pub has_pending_commit: bool,
    pub has_sessions: Option<bool>,
    pub gate_configured: Option<bool>,
    pub selected_gate_result: bool,
    pub selected_evidence_result: bool,
}

impl AuthorityRepository {
    pub fn action_execution(
        &self,
        project: &ProjectId,
        id: &ActionExecutionId,
    ) -> Result<Option<ActionExecution>, ErrorInput> {
        self.verify_project_owner(project)?;
        let selected = work_storage::load_action_observation(&self.db, project, id)?;
        Ok(selected.execution(id).cloned())
    }

    pub fn action_for_change_command(
        &self,
        project: &ProjectId,
        change: &ChangeId,
        kind: ActionKey,
        command: &str,
    ) -> Result<Option<ActionExecution>, ErrorInput> {
        self.verify_project_owner(project)?;
        let kind_key = serde_json::to_value(kind)?;
        let row: Option<(String, String)> = self.db.query_row(
            "SELECT id,record_json FROM work_actions WHERE change_id=?1
             AND json_extract(record_json,'$.kind')=?2 AND json_extract(record_json,'$.sourceCommandId')=?3
             ORDER BY id LIMIT 1",
            (change.as_str(), kind_key.as_str(), command),
            |row| Ok((row.get(0)?, row.get(1)?)),
        ).optional()?;
        row.map(|(id, json)| {
            let action: ActionExecution = serde_json::from_str(&json)?;
            if action.id.as_str() != id
                || &action.project_id != project
                || action.change_id.as_ref() != Some(change)
            {
                return Err("Managed operation Action differs from its indexed scope".into());
            }
            Ok(action)
        })
        .transpose()
    }

    pub fn observe_historical_action(
        &self,
        project: &ProjectId,
        id: &ActionExecutionId,
        sessions: &dyn SessionSummarySource,
    ) -> Result<
        (
            ActionExecution,
            Option<Result<HistoricalActionCurrent, ErrorInput>>,
        ),
        ErrorInput,
    > {
        let tx = crate::project_storage::read_transaction(&self.db).map_err(ErrorInput::from)?;
        let action = self
            .action_execution(project, id)?
            .ok_or("Action is unavailable in this Project")?;
        let current = action
            .change_id
            .as_ref()
            .map(|change| self.historical_action_current(&tx, project, change, &action, sessions));
        tx.commit().map_err(ErrorInput::from)?;
        Ok((action, current))
    }

    fn historical_action_current(
        &self,
        tx: &Connection,
        project: &ProjectId,
        change: &ChangeId,
        action: &ActionExecution,
        sessions: &dyn SessionSummarySource,
    ) -> Result<HistoricalActionCurrent, ErrorInput> {
        let ids = std::slice::from_ref(change);
        let facts = super::board_facts::BoardFacts::load_for_action(tx, project, change, action.kind)?;
        let record = facts
            .changes
            .get(change)
            .ok_or_else(|| AuthorityError::ChangeNotFound(change.clone()))?;
        let needs_attempt = matches!(
            action.kind,
            ActionKey::VerifyCandidate
                | ActionKey::StartPreview
                | ActionKey::StopPreview
                | ActionKey::PreviewCapture
        );
        let attempt = needs_attempt
            .then(|| {
                record
                    .attempt_id
                    .as_ref()
                    .and_then(|id| facts.attempts.get(id).cloned())
            })
            .flatten();
        let (accept_progress, effect_receipts) = if action.kind == ActionKey::AcceptChange {
            facts.accept_action_facts(project, change)
        } else {
            (None, Vec::new())
        };
        let activity = if action.kind == ActionKey::ResumeChange && record.stage == Stage::Running {
            sessions.read_change_activity(project, ids, ChangeSessionRead::Stop)?
        } else {
            Default::default()
        };
        let projection = self
            .project_change_list(vec![change.clone()], activity, facts)?
            .pop()
            .ok_or_else(|| AuthorityError::ChangeNotFound(change.clone()))?;
        let has_pending_commit = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM work_pending_commits WHERE change_id=?1)",
            [change.as_str()], |row| row.get(0),
        ).map_err(ErrorInput::from)?;
        let mut current = HistoricalActionCurrent {
            projection,
            attempt,
            accept_progress,
            effect_receipts,
            has_pending_commit,
            has_sessions: None,
            gate_configured: None,
            selected_gate_result: false,
            selected_evidence_result: false,
        };
        match action.kind {
            ActionKey::VerifyCandidate => {
                current.has_sessions =
                    Some(sessions.has_established_change_session(project, change)?);
                current.gate_configured = Some(tx.query_row(
                    "SELECT EXISTS(SELECT 1 FROM work_gate_configuration WHERE id=?1)",
                    [project.as_str()], |row| row.get(0),
                ).map_err(ErrorInput::from)?);
                current.selected_gate_result = selected_gate_result(tx, change, action)?;
            }
            ActionKey::AdmitEvidence => {
                if let Some(attempt) = action.attempt_id.as_ref() {
                    current.selected_evidence_result = tx.query_row(
                        "SELECT EXISTS(SELECT 1 FROM work_evidence WHERE change_id=?2 AND json_extract(record_json,'$.projectId')=?1 AND json_extract(record_json,'$.changeId')=?2 AND json_extract(record_json,'$.id')=id AND json_extract(record_json,'$.sourceActionExecution')=?3 AND json_extract(record_json,'$.attemptId')=?4)",
                        (project.as_str(), change.as_str(), action.id.as_str(), attempt.as_str()),
                        |row| row.get(0),
                    ).map_err(ErrorInput::from)?;
                }
            }
            _ => {}
        }
        Ok(current)
    }
}

fn selected_gate_result(
    tx: &Connection,
    change: &ChangeId,
    action: &ActionExecution,
) -> Result<bool, ErrorInput> {
    let mut query = tx.prepare(
        "SELECT record_json FROM work_gate_results WHERE change_id=?1 AND action_id=?2 ORDER BY ordinal",
    ).map_err(ErrorInput::from)?;
    let rows = query
        .query_map(
            (change.as_str(), action.id.as_str()),
            |row| row.get::<_, String>(0),
        )
        .map_err(ErrorInput::from)?;
    let mut matched = false;
    for row in rows {
        let result =
            serde_json::from_str(&row.map_err(ErrorInput::from)?).map_err(ErrorInput::from)?;
        matched |= crate::action::association::gate_result_matches(action, &result);
    }
    Ok(matched)
}
