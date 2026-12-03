use super::*;
use crate::{action::ActionKey, change_runtime_state::AcceptRuntimeFacts, error::ErrorInput};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub(super) struct BoardFacts {
    pub changes: BTreeMap<ChangeId, ChangeRecord>,
    pub has_description: BTreeSet<ChangeId>,
    has_frozen_definition: BTreeSet<ChangeId>,
    pub attempts: BTreeMap<AttemptId, AttemptRecord>,
    pub active_ids: BTreeMap<ChangeId, Vec<String>>,
    pub startup: BTreeMap<ChangeId, Vec<crate::action::ActionExecution>>,
    pub cleanup: BTreeMap<ChangeId, crate::authority::cleanup::CleanupProgress>,
    pub rounds: crate::work_storage::RoundListFacts,
    pub workflow: BTreeMap<ChangeId, (bool, Option<String>)>,
    accept: BTreeMap<ChangeId, crate::acceptance::AcceptProgress>,
    receipts: BTreeMap<ReceiptId, EffectReceipt>,
    accept_live: BTreeSet<ChangeId>,
}

fn objects(
    tx: &rusqlite::Connection,
    table: &str,
    fields: &[(&str, &str)],
    selection: &str,
    ids: &[ChangeId],
) -> Result<Vec<Value>, ErrorInput> {
    let columns = fields.iter().map(|(c, _)| *c).collect::<Vec<_>>().join(",");
    let marks = vec!["?"; ids.len()].join(",");
    let sql = format!("SELECT {columns} FROM {table} WHERE {selection} ({marks})");
    let mut stmt = tx.prepare(&sql).map_err(ErrorInput::from)?;
    let mut rows = stmt
        .query(rusqlite::params_from_iter(ids.iter().map(|id| id.as_str())))
        .map_err(ErrorInput::from)?;
    let mut result = Vec::new();
    while let Some(row) = rows.next().map_err(ErrorInput::from)? {
        result.push(read::decode_object(row, fields)?);
    }
    Ok(result)
}
impl BoardFacts {
    #[cfg(test)]
    pub fn load(
        tx: &rusqlite::Connection,
        project: &ProjectId,
        ids: &[ChangeId],
    ) -> Result<Self, ErrorInput> {
        Self::load_fields(tx, project, ids, true, true, None)
    }

    pub fn load_for_action(
        tx: &rusqlite::Connection,
        project: &ProjectId,
        id: &ChangeId,
        kind: ActionKey,
    ) -> Result<Self, ErrorInput> {
        Self::load_fields(
            tx,
            project,
            std::slice::from_ref(id),
            false,
            false,
            Some(kind),
        )
    }

    #[cfg(test)]
    pub fn load_for_stop(
        tx: &rusqlite::Connection,
        project: &ProjectId,
        ids: &[ChangeId],
    ) -> Result<Self, ErrorInput> {
        Self::load_fields(tx, project, ids, false, false, None)
    }

    fn load_fields(
        tx: &rusqlite::Connection,
        project: &ProjectId,
        ids: &[ChangeId],
        include_card: bool,
        include_rounds: bool,
        action_kind: Option<ActionKey>,
    ) -> Result<Self, ErrorInput> {
        let mut facts = Self::default();
        if ids.is_empty() {
            return Ok(facts);
        }
        let mut fields: Vec<_> = write::CHANGE_FIELDS
            .iter()
            .copied()
            .filter(|(c, _)| {
                !matches!(
                    *c,
                    "description" | "definition_revision_json" | "frozen_definition_json"
                )
            })
            .collect();
        fields.push((read::PROJECT_OWNER, "projectId"));
        fields.push(("frozen_definition_json IS NOT NULL", "hasFrozenDefinition"));
        if include_card {
            fields.push((crate::authority::SAVED_CHANGE_CONTENT_SQL, "hasDescription"));
        }
        if include_rounds {
            fields.push(("CASE WHEN stage='Running' THEN COALESCE((SELECT w.playing FROM work_round_workflows w WHERE w.change_id=changes.id),1) END", "workflowPlaying"));
            fields.push(("CASE WHEN stage='Running' THEN (SELECT w.reason FROM work_round_workflows w WHERE w.change_id=changes.id) END", "workflowReason"));
        }
        for mut value in objects(tx, "changes", &fields, "changes.id IN", ids)? {
            let has_description = value["hasDescription"].as_i64().unwrap_or(0) > 0;
            let has_frozen_definition = value["hasFrozenDefinition"].as_i64().unwrap_or(0) > 0;
            value.as_object_mut().unwrap().remove("hasDescription");
            value.as_object_mut().unwrap().remove("hasFrozenDefinition");
            let row = value.as_object_mut().unwrap();
            let playing = row
                .remove("workflowPlaying")
                .and_then(|value| value.as_i64());
            let reason = row
                .remove("workflowReason")
                .and_then(|value| value.as_str().map(str::to_owned));
            let change: ChangeRecord = serde_json::from_value(value).map_err(ErrorInput::from)?;
            if let Some(playing) = playing {
                facts
                    .workflow
                    .insert(change.id.clone(), (playing != 0, reason));
            }
            if &change.project_id != project {
                return Err(AuthorityError::ProjectMismatch.into());
            }
            if has_description {
                facts.has_description.insert(change.id.clone());
            }
            if has_frozen_definition {
                facts.has_frozen_definition.insert(change.id.clone());
            }
            facts.changes.insert(change.id.clone(), change);
        }
        let needs_capabilities = !matches!(
            action_kind,
            Some(ActionKey::AgentTurn | ActionKey::IntegratePreview | ActionKey::StopAll)
        );
        let needs_implementation =
            action_kind.is_none_or(|kind| kind == ActionKey::ImplementChange);
        let needs_startup = action_kind.is_none_or(|kind| {
            matches!(
                kind,
                ActionKey::DefineChange
                    | ActionKey::ApproveAndRun
                    | ActionKey::ResumeChange
                    | ActionKey::ImplementChange
            )
        });
        let needs_accept = match action_kind {
            None | Some(ActionKey::AcceptChange) => true,
            Some(ActionKey::StartPreview | ActionKey::StopPreview) => facts
                .changes
                .values()
                .any(|change| change.stage == Stage::Ready),
            _ => false,
        };
        let needs_workspace_recovery = action_kind.is_none_or(|kind| {
            matches!(kind, ActionKey::ResumeChange | ActionKey::ImplementChange)
        });

        if needs_capabilities {
            for value in objects(
                tx,
                "attempts JOIN changes ON attempts.id=changes.current_attempt_id",
                &[
                    ("attempts.id", "id"),
                    ("attempts.change_id", "changeId"),
                    (read::PROJECT_OWNER, "projectId"),
                    ("target_ref", "targetRef"),
                    ("workspace_id", "workspaceId"),
                    ("state", "state"),
                ],
                "changes.id IN",
                ids,
            )? {
                let attempt: AttemptRecord =
                    serde_json::from_value(value).map_err(ErrorInput::from)?;
                facts.attempts.insert(attempt.id.clone(), attempt);
            }
        }
        if needs_implementation {
            for value in objects(
                tx,
                "work_actions",
                &[("change_id", "changeId"), ("id", "id")],
                "json_extract(record_json,'$.kind')='implementChange' AND json_extract(record_json,'$.status')='active' AND change_id IN",
                ids,
            )? {
                facts
                    .active_ids
                    .entry(value["changeId"].as_str().unwrap().to_string().into())
                    .or_default()
                    .push(value["id"].as_str().unwrap().into());
            }
        }
        if needs_startup {
            for value in objects(
                tx,
                "work_actions",
                &[("record_json", "record")],
                "json_extract(record_json,'$.kind') IN ('approveAndRun','resumeChange') AND json_extract(record_json,'$.status')<>'completed' AND change_id IN",
                ids,
            )? {
                let action: crate::action::ActionExecution =
                    serde_json::from_value(value["record"].clone()).map_err(ErrorInput::from)?;
                facts
                    .startup
                    .entry(
                        action
                            .change_id
                            .clone()
                            .ok_or_else(|| error("Missing startup owner"))?,
                    )
                    .or_default()
                    .push(action);
            }
        }
        if needs_accept {
            let qualified: Vec<String> = write::ACCEPT_FIELDS
                .iter()
                .map(|(c, _)| format!("change_accept_progress.{c}"))
                .collect();
            let mut accept_fields: Vec<(&str, &str)> = qualified
                .iter()
                .zip(write::ACCEPT_FIELDS)
                .map(|(c, (_, k))| (c.as_str(), *k))
                .collect();
            accept_fields.push((read::PROJECT_OWNER, "projectId"));
            for mut value in objects(
                tx,
                "change_accept_progress JOIN changes ON changes.id=change_accept_progress.change_id",
                &accept_fields,
                "change_id IN",
                ids,
            )? {
                if value["closing"].is_null() {
                    value.as_object_mut().unwrap().remove("closing");
                }
                let progress: crate::acceptance::AcceptProgress =
                    serde_json::from_value(value).map_err(ErrorInput::from)?;
                facts.accept.insert(progress.change_id.clone(), progress);
            }
        }
        if needs_capabilities {
            for value in objects(
                tx,
                "change_cleanup_progress",
                write::CLEANUP_FIELDS,
                "result_json IS NULL AND change_id IN",
                ids,
            )? {
                let progress: crate::authority::cleanup::CleanupProgress =
                    serde_json::from_value(value).map_err(ErrorInput::from)?;
                facts.cleanup.insert(progress.change_id.clone(), progress);
            }
        }
        if needs_accept || needs_workspace_recovery {
            let mut receipt_fields = write::EFFECT_FIELDS.to_vec();
            receipt_fields.retain(|(c, _)| *c != "result");
            if needs_accept {
                receipt_fields.push(("CASE WHEN result=(SELECT failure FROM change_accept_progress WHERE change_id=effect_receipts.change_id) THEN result ELSE NULL END", "result"));
            } else {
                receipt_fields.push(("NULL", "result"));
            }
            for value in objects(
                tx,
                "effect_receipts",
                &receipt_fields,
                match (needs_accept, needs_workspace_recovery) {
                    (true, false) => {
                        "id IN (SELECT json_extract(value,'$.receiptId') FROM change_accept_progress,json_each(steps_json) WHERE change_accept_progress.change_id=effect_receipts.change_id) AND change_id IN"
                    }
                    (false, true) => {
                        "state<>'Failed' AND description GLOB 'workspace-recovery:*' AND change_id IN"
                    }
                    _ => {
                        "((state<>'Failed' AND description GLOB 'workspace-recovery:*') OR id IN (SELECT json_extract(value,'$.receiptId') FROM change_accept_progress,json_each(steps_json) WHERE change_accept_progress.change_id=effect_receipts.change_id)) AND change_id IN"
                    }
                },
                ids,
            )? {
                let receipt: EffectReceipt =
                    serde_json::from_value(value).map_err(ErrorInput::from)?;
                facts.receipts.insert(receipt.id.clone(), receipt);
            }
        }
        if include_card || action_kind.is_some() && needs_accept {
            for value in objects(
                tx,
                &format!(
                    "changes JOIN project_effect_state ON {}=project_effect_state.project_id",
                    read::PROJECT_OWNER
                ),
                &[("changes.id", "id")],
                "json_extract(project_effect_state.lease_json,'$.project_id')=project_effect_state.project_id AND EXISTS(SELECT 1 FROM effect_receipts r WHERE r.project_id=project_effect_state.project_id AND r.change_id=changes.id AND json_extract(r.lease_json,'$.project_id')=project_effect_state.project_id AND json_extract(r.lease_json,'$.holder')=json_extract(project_effect_state.lease_json,'$.holder') AND json_extract(r.lease_json,'$.epoch')=json_extract(project_effect_state.lease_json,'$.epoch') AND json_extract(r.lease_json,'$.fence')=json_extract(project_effect_state.lease_json,'$.fence')) AND changes.id IN",
                ids,
            )? {
                facts
                    .accept_live
                    .insert(value["id"].as_str().unwrap().to_string().into());
            }
        }
        if include_rounds {
            facts.rounds = crate::work_storage::round_list_facts(tx, ids)?;
        }
        Ok(facts)
    }

    pub fn runtime(
        &self,
        change: &ChangeRecord,
        active_sessions: Vec<crate::session::SessionId>,
        pending_interactions: Vec<String>,
    ) -> Result<
        (
            crate::change_runtime::ChangeRuntimeState,
            crate::change_runtime::ChangeRuntimeIntegrity,
            crate::change_runtime::ChangeRuntimeCapabilities,
        ),
        ErrorInput,
    > {
        let attempt = change
            .attempt_id
            .as_ref()
            .and_then(|id| self.attempts.get(id));
        let (accept, receipt_violations, accept_effect_live) = self.accept_facts(change)?;
        Ok(crate::change_runtime::interpret_list(
            change,
            attempt,
            active_sessions,
            pending_interactions,
            self.active_ids.get(&change.id).cloned().unwrap_or_default(),
            receipt_violations,
            accept.as_ref(),
            accept_effect_live,
            self.cleanup.get(&change.id).map(|item| item.kind),
            self.workspace_blocked(change),
            self.startup
                .get(&change.id)
                .map(Vec::as_slice)
                .unwrap_or_default(),
            self.has_frozen_definition.contains(&change.id),
        ))
    }

    pub fn workspace_blocked(&self, change: &ChangeRecord) -> bool {
        crate::authority::pending_workspace_recovery_from_facts(
            change,
            self.receipts
                .values()
                .filter(|r| {
                    r.change_id.as_ref() == Some(&change.id)
                        && r.state != ReceiptState::Failed
                        && r.description.starts_with("workspace-recovery:")
                })
                .map(|r| crate::authority::WorkspaceRecoveryFact {
                    id: &r.id,
                    project_id: &r.project_id,
                    change_id: r.change_id.as_ref(),
                    state: r.state,
                    description: &r.description,
                }),
        )
        .unwrap_or(true)
    }
    pub fn accept_action_facts(
        &self,
        project: &ProjectId,
        change: &ChangeId,
    ) -> (Option<AcceptProgress>, Vec<EffectReceipt>) {
        let progress = self.accept.get(change);
        let receipts = progress
            .into_iter()
            .flat_map(|progress| &progress.steps)
            .filter_map(|step| self.receipts.get(step.receipt_id.as_ref()?))
            .filter(|receipt| {
                &receipt.project_id == project && receipt.change_id.as_ref() == Some(change)
            })
            .cloned()
            .collect();
        (progress.cloned(), receipts)
    }
    pub fn accept_facts(
        &self,
        change: &ChangeRecord,
    ) -> Result<
        (
            Option<AcceptRuntimeFacts>,
            Vec<crate::change_runtime::ChangeRuntimeViolation>,
            bool,
        ),
        ErrorInput,
    > {
        use crate::change_runtime::ChangeRuntimeViolation;
        let Some(progress) = self.accept.get(&change.id) else {
            return Ok((None, vec![], false));
        };
        let mut violations = Vec::new();
        for id in progress.steps.iter().filter_map(|s| s.receipt_id.as_ref()) {
            match self
                .receipts
                .get(id)
                .filter(|r| r.change_id.as_ref() == Some(&change.id))
            {
                None => violations.push(ChangeRuntimeViolation::MissingEffectReceipt {
                    receipt_id: id.clone(),
                }),
                Some(r) if r.project_id != change.project_id => {
                    violations.push(ChangeRuntimeViolation::EffectReceiptChangeMismatch {
                        receipt_id: id.clone(),
                    })
                }
                _ => {}
            }
        }
        if !crate::change_runtime::accept_progress_governs(progress, change) {
            return Ok((None, violations, false));
        }
        let mut facts = AcceptRuntimeFacts::from(progress);
        facts.requires_recovery =
            crate::change_runtime_state::accept_progress_requires_recovery(progress, |id| {
                Ok(self.receipts.get(id).cloned())
            })?;
        let live = self.accept_live.contains(&change.id);
        Ok((Some(facts), violations, live))
    }
}
