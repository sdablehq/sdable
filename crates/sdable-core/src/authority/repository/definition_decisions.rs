use super::*;
use crate::error::ErrorInput;

pub(super) struct DefinitionRegistration {
    pub revision: Revision,
    pub plan_id: Option<String>,
    pub version_id: Option<String>,
    pub turn_started_at_ms: Option<u64>,
}

impl AuthorityRepository {
    pub fn replay_definition_submission(
        &self,
        project: &ProjectId,
        change: &ChangeId,
        command: &CommandId,
        digest: &str,
    ) -> Result<Option<ChangeRecord>, ErrorInput> {
        let Some(record) = self.definition_revision_result(project, change, command)? else {
            return Ok(None);
        };
        let basis: String = self.db.query_row(
            "SELECT payload_basis FROM authority_command_receipts WHERE domain='authority' AND command_id=?1",
            [command.as_str()], |row| row.get(0),
        )?;
        if basis != stable_id("payload", digest) {
            return Err(AuthorityError::CommandPayloadMismatch(command.clone()).into());
        }
        Ok(Some(record))
    }

    pub(super) fn registered_definition_revisions(
        &self,
        project: &ProjectId,
        change: &ChangeId,
    ) -> Result<Vec<DefinitionRegistration>, ErrorInput> {
        self.verify_project_owner(project)?;
        let mut query = self.db.prepare(
            "SELECT json_extract(h.payload_json,'$.pending.revision'), t.started_at_ms
             FROM change_history_events h LEFT JOIN turns t ON t.id=json_extract(h.payload_json,'$.pending.proposal.preparation.turnId')
             WHERE h.project_id=?1 AND h.change_id=?2 AND h.kind='definitionRevisionRecorded'
             AND json_extract(h.payload_json,'$.pending.approved')=0
             AND json_type(h.payload_json,'$.pending.proposal')='object'
             ORDER BY h.sequence",
        )?;
        let rows = query.query_map((project.as_str(), change.as_str()), |row| {
            Ok((row.get::<_, i64>(0)?, row.get::<_, Option<i64>>(1)?))
        })?;
        let mut registrations = rows
            .map(|row| {
                let (revision, turn_started_at_ms) = row?;
                Ok(DefinitionRegistration {
                    revision: u64::try_from(revision)?,
                    plan_id: None,
                    version_id: None,
                    turn_started_at_ms: turn_started_at_ms.map(u64::try_from).transpose()?,
                })
            })
            .collect::<Result<Vec<_>, ErrorInput>>()?;
        let mut plan_query = self.db.prepare(
            "SELECT v.sequence, p.plan_id, v.version_id, t.started_at_ms
             FROM definition_plan_project_versions v
             JOIN definition_plan_projects p USING(plan_id)
             LEFT JOIN turns t ON t.id=json_extract(v.revision_json,'$.proposal.preparation.turnId')
             WHERE p.target_change_id=?1 AND p.abandoned=0 AND v.intent='revision'
               AND v.sequence=(SELECT max(x.sequence) FROM definition_plan_project_versions x WHERE x.plan_id=p.plan_id)
               AND NOT EXISTS(SELECT 1 FROM definition_plan_revision_decisions d WHERE d.version_id=v.version_id)
             ORDER BY v.sequence",
        )?;
        let plan_rows = plan_query.query_map([change.as_str()], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, Option<i64>>(3)?,
            ))
        })?;
        registrations.extend(
            plan_rows
                .map(|row| {
                    let (revision, plan_id, version_id, turn_started_at_ms) = row?;
                    Ok(DefinitionRegistration {
                        revision: u64::try_from(revision)?,
                        plan_id: Some(plan_id),
                        version_id: Some(version_id),
                        turn_started_at_ms: turn_started_at_ms.map(u64::try_from).transpose()?,
                    })
                })
                .collect::<Result<Vec<_>, ErrorInput>>()?,
        );
        Ok(registrations)
    }

    pub fn definition_decision_command(
        change: &ChangeId,
        revision: Revision,
        action: &str,
    ) -> CommandId {
        format!(
            "definition-decision:{}:{revision}:{action}",
            change.as_str()
        )
        .into()
    }

    pub fn definition_plan_decision_command(
        change: &ChangeId,
        plan: &str,
        version: &str,
        action: &str,
    ) -> CommandId {
        format!(
            "{}{plan}:{version}:{action}",
            Self::definition_plan_decision_prefix(change)
        )
        .into()
    }

    pub(crate) fn definition_plan_decision_prefix(change: &ChangeId) -> String {
        format!("definition-plan-decision:{}:", change.as_str())
    }

    pub fn definition_plan_decision(
        &self,
        project: &ProjectId,
        change: &ChangeId,
        plan: &str,
        version: &str,
    ) -> Result<Option<(&'static str, ChangeRecord)>, ErrorInput> {
        for action in ["accept", "decline", "cancel", "withdraw"] {
            let command = Self::definition_plan_decision_command(change, plan, version, action);
            if let Some(saved) = self.definition_revision_result(project, change, &command)? {
                return Ok(Some((action, saved)));
            }
        }
        Ok(None)
    }

    pub fn definition_decision(
        &self,
        project: &ProjectId,
        change: &ChangeId,
        revision: Revision,
    ) -> Result<Option<(&'static str, ChangeRecord)>, ErrorInput> {
        for action in ["accept", "decline", "cancel", "withdraw"] {
            let command = Self::definition_decision_command(change, revision, action);
            if let Some(saved) = self.definition_revision_result(project, change, &command)? {
                return Ok(Some((action, saved)));
            }
        }
        let registration: Option<String> = self.db.query_row(
            "SELECT json_extract(source_json,'$.commandId') FROM change_history_events WHERE project_id=?1 AND change_id=?2
             AND kind='definitionRevisionRecorded' AND json_extract(payload_json,'$.pending.revision')=?3
             AND json_extract(source_json,'$.commandId') GLOB 'definition-proposal:*' LIMIT 1",
            (project.as_str(),change.as_str(),i64::try_from(revision)?), |row| row.get(0),
        ).optional()?;
        let Some(source) = registration
            .as_deref()
            .and_then(|id| id.strip_prefix("definition-proposal:"))
        else {
            return Ok(None);
        };
        let request = format!("interaction:{source}");
        let historical: CommandId = format!("definition-interaction:{request}").into();
        if let Some(saved) = self.definition_revision_result(project, change, &historical)? {
            let payload =
                serde_json::to_string(&("approve-definition-revision", project, change, revision))?;
            let accepted: bool = self.db.query_row(
                "SELECT payload_basis=?2 FROM authority_command_receipts WHERE domain='authority' AND command_id=?1",
                (historical.as_str(), stable_id("payload", &payload)), |row| row.get(0),
            )?;
            let action = if accepted {
                "accept"
            } else {
                let result: Option<String> = self.db.query_row(
                    "SELECT CASE WHEN json_extract(record_json,'$.result')='ignored' THEN 'cancel'
                        ELSE json_extract(record_json,'$.result.answered.response.action') END
                     FROM session_interactions WHERE id=?1", [&request], |row| row.get(0),
                ).optional()?.flatten();
                match result.as_deref() {
                    Some("cancel") => "cancel",
                    Some("decline") => "decline",
                    _ => "notAdopted",
                }
            };
            return Ok(Some((action, saved)));
        }
        let withdrawal = format!("withdraw-definition-interaction:{request}").into();
        Ok(self
            .definition_revision_result(project, change, &withdrawal)?
            .map(|saved| ("withdraw", saved)))
    }
}
