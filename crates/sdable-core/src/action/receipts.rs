use super::*;
use crate::session::{AgentTurn, AgentTurnOutcome, SessionStore};

impl ActionStore {
    pub fn reconcile_definition_receipt_using(
        &mut self,
        id: &ActionExecutionId,
        mut lookup: impl FnMut(&ActionExecution) -> Result<Option<bool>, ActionStoreError>,
        now_ms: u64,
    ) -> Result<Vec<ActionExecution>, ActionStoreError> {
        let mut next = self.clone();
        let mut changed = Vec::new();
        let definitions = self.execution(id).cloned().into_iter();
        for mut action in definitions {
            let Some(actionable) = lookup(&action)? else {
                continue;
            };
            if action.status != ActionStatus::Completed {
                for step in &mut action.steps {
                    if step.status == ActionStepStatus::Failed {
                        step.started_at_ms = None;
                        step.finished_at_ms = None;
                        step.detail = None;
                        step.diagnostic = None;
                    }
                    if step.status != ActionStepStatus::Skipped {
                        step.status = ActionStepStatus::Completed;
                    }
                }
                action.complete();
                action.updated_at_ms = now_ms.max(action.updated_at_ms);
                action.result_reason = None;
                action.recoverable = false;
                action.outputs = [
                    ("proposal", "proposal.md"),
                    ("spec", "delta specs"),
                    ("design", "design.md"),
                    ("tasks", "tasks.md"),
                ]
                .into_iter()
                .map(|(kind, label)| ActionOutput {
                    kind: kind.into(),
                    label: label.into(),
                    path: None,
                })
                .collect();
                action.next_action = actionable.then(|| ActionNext {
                    key: "approveAndRun".into(),
                    label: "Approve & Run".into(),
                    enabled: true,
                });
                changed.push(next.put(action.clone())?);
            }
        }
        *self = next;
        Ok(changed)
    }

    pub fn reconcile_turn_receipt(
        &mut self,
        sessions: &SessionStore,
        turn: &AgentTurn,
        action_id: &str,
    ) -> Result<Vec<ActionExecution>, ActionStoreError> {
        let Some(outcome) = turn.outcome else {
            return Err(ActionStoreError::InvalidExecution(
                "Turn receipt requires a terminal outcome".into(),
            ));
        };
        if sessions.turn(&turn.id).as_ref() != Some(turn)
            || !sessions
                .pending_terminal_receipts()
                .iter()
                .any(|(pending, action)| pending.id == turn.id && action == action_id)
        {
            return Err(ActionStoreError::InvalidExecution(
                "Turn receipt does not match canonical Turn".into(),
            ));
        }
        let id = ActionExecutionId::from(action_id.to_string());
        let mut outer = self
            .execution(&id)
            .cloned()
            .ok_or_else(|| ActionStoreError::NotFound(id.clone()))?;
        let session = sessions
            .session(&turn.session_id)
            .ok_or_else(|| ActionStoreError::InvalidExecution("Turn Session disappeared".into()))?;
        if outer.kind != ActionKey::AgentTurn
            || outer.session_id.as_ref() != Some(&turn.session_id)
            || outer.project_id != session.project_id
        {
            return Err(ActionStoreError::InvalidExecution(
                "Turn receipt Action ownership mismatch".into(),
            ));
        }
        let mut next = self.clone();
        let mut changed = Vec::new();
        let before = outer.clone();
        let diagnostic = outer
            .failure_diagnostic()
            .map(|(code, value)| (code, value.clone()));
        match outcome {
            AgentTurnOutcome::Completed => {
                for step in &mut outer.steps {
                    if step.status == ActionStepStatus::Failed {
                        step.status = ActionStepStatus::Active;
                    }
                }
                outer.complete();
            }
            AgentTurnOutcome::Interrupted => outer.cancel(),
            AgentTurnOutcome::Failed | AgentTurnOutcome::Unknown => {
                outer.cancel();
                outer.status = ActionStatus::Failed;
                outer.error_code = Some(
                    diagnostic
                        .as_ref()
                        .map(|(code, _)| *code)
                        .unwrap_or(ErrorCode::AGENT_TURN_FAILED),
                );
                outer.blocker = Some("actionExecution.failed".into());
            }
        }
        outer.updated_at_ms = turn
            .finished_at_ms
            .unwrap_or(turn.started_at_ms)
            .max(outer.started_at_ms);
        outer.result_reason = turn.error.clone();
        outer.recoverable = matches!(
            outcome,
            AgentTurnOutcome::Unknown | AgentTurnOutcome::Failed
        );
        outer.result_summary = if outer.recoverable {
            diagnostic.as_ref().map(|(_, value)| value.clone())
        } else {
            None
        }
        .or_else(|| Some(serde_json::json!({ "turnId": turn.id, "outcome": outcome })));
        if outer != before {
            changed.push(next.put(outer)?);
        }
        *self = next;
        Ok(changed)
    }
}
