use super::*;
use rusqlite::OptionalExtension;

impl OrchestrationRepository<'_> {
    pub fn begin_human_start(
        &mut self,
        project: &ProjectId,
        change: &ChangeId,
        command_id: &str,
        started_at_ms: u64,
        reason: &str,
    ) -> Result<Option<OrchestrationOperation>, AuthorityError> {
        if command_id.trim().is_empty() || reason.trim().is_empty() {
            return Err(error(
                "Human start requires the original command and reason",
            ));
        }
        let needs_operation: bool = self.authority.db.query_row(
            "SELECT EXISTS(SELECT 1 FROM orchestration_operations o JOIN orchestration_subscriptions s ON s.id=o.subscription_id WHERE o.id=?1 OR (s.project_id=?2 AND EXISTS(SELECT 1 FROM json_each(o.record_json,'$.basis.playCommands') c WHERE json_extract(c.value,'$.commandId')=?1))) OR EXISTS(SELECT 1 FROM orchestration_subscriptions s WHERE s.project_id=?2 AND s.change_id=?3 AND s.active=1 AND ((json_extract(s.record_json,'$.group')='blocked' AND json_extract(s.record_json,'$.handedOver')=0) OR EXISTS(SELECT 1 FROM orchestration_operations o WHERE o.subscription_id=s.id AND json_extract(o.record_json,'$.kind')='humanStart' AND json_extract(o.record_json,'$.state') IN ('recorded','accepted','unknown'))))",
            (command_id, project.as_str(), change.as_str()), |row| row.get(0),
        ).map_err(error)?;
        if !needs_operation {
            return Ok(None);
        }
        let source = OperationSource::Human {
            command_id: command_id.into(),
            started_at_ms,
            reason: reason.into(),
        };
        let command = serde_json::to_value(&source).map_err(error)?;
        self.mutate_orchestration(project, Scope::Change(change), |db, state| {
            let original: Option<(String, String, String)> = db.query_row(
                "SELECT o.record_json,s.project_id,s.change_id FROM orchestration_operations o JOIN orchestration_subscriptions s ON s.id=o.subscription_id WHERE o.id=?1 OR (s.project_id=?2 AND EXISTS(SELECT 1 FROM json_each(o.record_json,'$.basis.playCommands') c WHERE json_extract(c.value,'$.commandId')=?1))",
                (command_id,project.as_str()), |row| Ok((row.get(0)?,row.get(1)?,row.get(2)?)),
            ).optional().map_err(error)?;
            if let Some((raw, original_project, original_change)) = original {
                let operation: OrchestrationOperation = projection::decode(raw)?;
                let same_source = matches!(&operation.source,
                    OperationSource::Human { command_id: original_id, reason: original_reason, .. }
                    if original_id == command_id && original_reason == reason);
                let same_alias = operation.basis.get("playCommands").and_then(serde_json::Value::as_array).is_some_and(|commands|commands.iter().any(|original|
                    original.get("commandId").and_then(serde_json::Value::as_str) == Some(command_id)
                        && original.get("reason").and_then(serde_json::Value::as_str) == Some(reason)));
                if original_project != project.as_str() || original_change != change.as_str()
                    || operation.kind != OperationKind::HumanStart || !(same_source || same_alias) {
                    return Err(error("Human start command identity changed its original payload"));
                }
                return Ok(Some(operation));
            }
            if let Some(id) = state.active_human_start(change).map(|o|o.id.clone()) {
                let operation = state.operations.iter_mut().find(|o|o.id == id).expect("active operation exists");
                operation.basis["playCommands"].as_array_mut().expect("Human start owns command receipts").push(command.clone());
                return Ok(Some(operation.clone()));
            }
            let current: crate::authority::ChangeRecord = serde_json::from_value(
                crate::authority_storage::read::project_change(db, change.as_str())?
                    .ok_or_else(|| AuthorityError::ChangeNotFound(change.clone()))?,
            ).map_err(error)?;
            if current.project_id != *project { return Err(AuthorityError::ProjectMismatch); }
            if current.stage != crate::authority::Stage::Running {
                return Err(error("Human start requires a Running Change"));
            }
            let Some(subscription) = state.subscriptions.iter().find(|s| &s.change_id == change && s.current() && s.group == Group::Blocked) else { return Ok(None); };
            let operation = OrchestrationOperation {
                id: command_id.into(), subscription_id: subscription.id.clone(),
                kind: OperationKind::HumanStart, state: OperationState::Recorded,
                source,
                basis: serde_json::json!({"changeId":change,"authorizationId":state.configuration.authorization.as_ref().map(|authorization| &authorization.id),"playCommands":[]}), result: None,
            };
            state.operations.push(operation.clone());
            Ok(Some(operation))
        })
    }
}
