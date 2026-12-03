use super::*;
use crate::error::ErrorInput;
const IMPLEMENT_CHANGE_DEADLINE_MS: u64 = 30 * 60 * 1_000;

pub(super) fn require_worker_definition(
    db: &rusqlite::Connection,
    change: &ChangeId,
    revision: Revision,
) -> Result<(), ErrorInput> {
    let (current, approved): (Option<i64>, bool) = db.query_row(
        "SELECT json_extract(frozen_definition_json,'$.revision'),
                COALESCE(json_extract(definition_revision_json,'$.approved'),0)
         FROM changes WHERE id=?1",
        [change.as_str()],
        |row| Ok((row.get(0)?, row.get(1)?)),
    ).optional()?.ok_or("WorkRound Change is unavailable")?;
    if current != Some(i64::try_from(revision).map_err(ErrorInput::source)?) || approved {
        return Err(crate::error::ErrorScope::named("changeAuthorityRejected")
            .rejection("The frozen Definition changed or is awaiting workspace synchronization").into());
    }
    Ok(())
}

impl AuthorityRepository {
    pub fn new_implementation_receipt(
        running: &ChangeRecord,
        session: &crate::session::AgentSession,
        trigger: &str,
        previous: Option<crate::action::ActionExecution>,
        now_ms: u64,
        execution_id: crate::action::ActionExecutionId,
    ) -> Result<crate::action::ActionExecution, ErrorInput> {
        let attempt_id = running
            .attempt_id
            .clone()
            .ok_or("Running Change has no Attempt")?;
        Ok(crate::action::ActionExecution {
            id: execution_id,
            project_id: running.project_id.clone(),
            change_id: Some(running.id.clone()),
            attempt_id: Some(attempt_id),
            session_id: Some(session.id.clone()),
            domain: crate::action::ActionDomain::Change,
            actor: crate::action::ActionActor::Agent {
                session_id: session.id.as_str().to_string(),
            },
            kind: crate::action::ActionKey::ImplementChange,
            title: "Implement Change".into(),
            presentation: crate::action::ActionPresentation::Inline,
            status: crate::action::ActionStatus::Active,
            started_at_ms: now_ms,
            updated_at_ms: now_ms,
            deadline_at_ms: now_ms.saturating_add(IMPLEMENT_CHANGE_DEADLINE_MS),
            objective: Some("Advance the bound Running Change until Core forms Ready".into()),
            trigger: Some(trigger.to_owned()),
            supersedes_execution_id: previous.map(|execution| execution.id),
            material_basis: None,
            configuration_basis: None,
            result_reason: None,
            result_source_turn_id: None,
            source_command_id: None,
            confirmation_basis: None,
            steps: vec![crate::action::ActionStep {
                key: "implement".into(),
                depends_on: Some(Vec::new()),
                status: crate::action::ActionStepStatus::Active,
                detail: None,
                ..Default::default()
            }],
            outputs: Vec::new(),
            blocker: None,
            next_action: None,
            error_code: None,
            recoverable: false,
            result_summary: None,
            projection_revision: None,
            revision: 0,
        })
    }
}

#[cfg(test)]
mod tests;
