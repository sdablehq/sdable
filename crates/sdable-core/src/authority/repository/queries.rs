use super::*;
use crate::error::ErrorInput;
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DefinitionRevisionReview {
    #[serde(flatten)]
    pub proposal: crate::authority::definition_revision::DefinitionRevisionProposal,
}

#[derive(Debug, Clone)]
pub struct ChangeLifecycleObservation {
    pub id: ChangeId,
    pub stage: Stage,
    pub revision: Revision,
    pub review_revision: Revision,
    pub stage_entered_at_ms: Option<u64>,
    pub has_attempt: bool,
}

impl AuthorityRepository {
    pub fn observe_change_lifecycle(
        &self,
        project: &ProjectId,
        change: &ChangeId,
    ) -> Result<ChangeLifecycleObservation, ErrorInput> {
        let (stage, revision, review_revision, stage_entered_at_ms, has_attempt): (String, i64, i64, Option<i64>, bool) = self.db
            .query_row(
                &format!("SELECT stage, revision, review_revision, stage_entered_at_ms, current_attempt_id IS NOT NULL FROM changes WHERE {}=?1 AND id=?2", read::PROJECT_OWNER),
                (project.as_str(), change.as_str()),
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?)),
            )
            .optional()
            .map_err(ErrorInput::from)?
            .ok_or_else(|| AuthorityError::ChangeNotFound(change.clone()))?;
        Ok(ChangeLifecycleObservation {
            id: change.clone(),
            has_attempt,
            stage: serde_json::from_value(serde_json::Value::String(stage))
                .map_err(ErrorInput::from)?,
            revision: Revision::try_from(revision).map_err(ErrorInput::source)?,
            review_revision: Revision::try_from(review_revision).map_err(ErrorInput::source)?,
            stage_entered_at_ms: stage_entered_at_ms
                .map(u64::try_from)
                .transpose()
                .map_err(ErrorInput::source)?,
        })
    }

    pub fn definition_revision_result(
        &self,
        project: &ProjectId,
        change: &ChangeId,
        command: &CommandId,
    ) -> Result<Option<ChangeRecord>, AuthorityError> {
        self.change_command_result(project, change, command)
    }

    fn change_command_result(
        &self,
        project: &ProjectId,
        change: &ChangeId,
        command: &CommandId,
    ) -> Result<Option<ChangeRecord>, AuthorityError> {
        crate::project_storage::validate_owner(&self.db, project).map_err(error)?;
        let raw: Option<String> = self.db.query_row("SELECT outcome_json FROM authority_command_receipts WHERE domain='authority' AND command_id=?1", [command.as_str()], |row| row.get(0)).optional().map_err(error)?;
        let Some(raw) = raw else { return Ok(None) };
        match serde_json::from_str::<CommandOutcome>(&raw).map_err(error)? {
            CommandOutcome::Change(record)
                if &record.project_id == project && &record.id == change =>
            {
                Ok(Some(record))
            }
            _ => Err(error(
                "Definition command result belongs to a different operation",
            )),
        }
    }
    pub fn pending_rework_worker_review(
        &self,
        project: &ProjectId,
        change: &ChangeId,
    ) -> Result<Option<crate::authority::review::ReviewDraft>, ErrorInput> {
        use crate::change_history::{HistoryData, HistorySource};

        self.with_read_snapshot(|repository| {
            let record = repository.observe_change_lifecycle(project, change)?;
            let Some(entered_at) = record
                .stage_entered_at_ms
                .filter(|_| record.stage == Stage::Running)
            else {
                return Ok(None);
            };
            let entry: Option<(String, String, Option<i64>)> = repository
                .db
                .query_row(
                    "SELECT source_json, payload_json, occurred_at_ms FROM change_history_events
                 WHERE project_id=?1 AND change_id=?2 AND kind='changeStageChanged'
                 ORDER BY sequence DESC LIMIT 1",
                    (project.as_str(), change.as_str()),
                    |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
                )
                .optional()?;
            let Some((source, payload, occurred_at)) = entry else {
                return Ok(None);
            };
            if occurred_at.and_then(|ms| u64::try_from(ms).ok()) != Some(entered_at) {
                return Ok(None);
            }
            if !matches!(
                serde_json::from_str::<HistoryData>(&payload)?,
                HistoryData::ChangeStageChanged {
                    from: Stage::Ready,
                    to: Stage::Running
                }
            ) {
                return Ok(None);
            }
            let HistorySource::Change {
                revision,
                command_id: Some(command),
            } = serde_json::from_str(&source)?
            else {
                return Ok(None);
            };
            let current_basis = format!(
                "transition|{}|{}|{}|Running|W1",
                project.as_str(),
                change.as_str(),
                revision
            );
            let historical_basis = format!(
                "transition|{}|{}|{}|Running|W1",
                project.as_str(),
                change.as_str(),
                revision.saturating_sub(1)
            );
            let matches_receipt: bool = repository.db.query_row(
                "SELECT EXISTS(SELECT 1 FROM authority_command_receipts
                 WHERE domain='authority' AND command_id=?1 AND payload_basis IN (?2,?3))",
                (
                    command.as_str(),
                    stable_id("payload", &current_basis),
                    stable_id("payload", &historical_basis),
                ),
                |row| row.get(0),
            )?;
            if !matches_receipt {
                return Ok(None);
            }
            let admitted: bool = repository.db.query_row(
                "SELECT EXISTS(SELECT 1 FROM changes c
                 JOIN work_rounds r ON r.change_id=c.id AND r.attempt_id=c.current_attempt_id
                 JOIN turns t ON t.session_id=r.session_id
                 JOIN session_anchors a ON a.session_id=t.session_id AND a.turn_id=t.id
                 WHERE c.id=?1 AND t.started_at_ms>=c.stage_entered_at_ms
                   AND t.id GLOB 'turn:*:session-turn' AND a.event_id='user:' || t.id
                   AND a.kind=?2 AND a.source=?3)",
                (
                    change.as_str(),
                    serde_json::to_string(&crate::session::SessionAnchorKind::HumanCommand)?,
                    serde_json::to_string(&crate::session::SessionMessageSource::Sdable)?,
                ),
                |row| row.get(0),
            )?;
            if admitted {
                return Ok(None);
            }
            let authority = repository.authority_for_change(project, change)?;
            Ok(authority
                .latest_rework_review(change)
                .filter(|review| review.revision <= record.review_revision)
                .cloned())
        })
    }

    pub fn change_by_id(&self, id: &ChangeId) -> Result<Option<ChangeRecord>, ErrorInput> {
        let tx = crate::project_storage::read_transaction(&self.db).map_err(ErrorInput::from)?;
        let result = read::project_change(&tx, id.as_str())?
            .map(serde_json::from_value)
            .transpose()
            .map_err(ErrorInput::from)?;
        tx.commit().map_err(ErrorInput::from)?;
        Ok(result)
    }
    pub fn accept_progress(&self, id: &ChangeId) -> Result<Option<AcceptProgress>, ErrorInput> {
        self.with_read_snapshot(|reader| {
            if !reader
                .db
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM change_accept_progress WHERE change_id=?1)",
                    [id.as_str()],
                    |r| r.get::<_, bool>(0),
                )
                .map_err(ErrorInput::from)?
            {
                return Ok(None);
            }
            serde_json::from_value(read::imported_record_from(
                &reader.db,
                "accept_progress",
                id.as_str(),
                "authority_command_receipts",
            )?)
            .map(Some)
            .map_err(ErrorInput::from)
        })
    }
    pub fn effect_receipt(&self, id: &ReceiptId) -> Result<Option<EffectReceipt>, ErrorInput> {
        self.with_read_snapshot(|reader| {
            if !reader
                .db
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM effect_receipts WHERE id=?1)",
                    [id.as_str()],
                    |r| r.get::<_, bool>(0),
                )
                .map_err(ErrorInput::from)?
            {
                return Ok(None);
            }
            serde_json::from_value(read::imported_record(&reader.db, "receipts", id.as_str())?)
                .map(Some)
                .map_err(ErrorInput::from)
        })
    }
    pub fn attempt(&self, id: &AttemptId) -> Result<Option<AttemptRecord>, ErrorInput> {
        self.with_read_snapshot(|reader| {
            if !reader
                .db
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM attempts WHERE id=?1)",
                    [id.as_str()],
                    |r| r.get::<_, bool>(0),
                )
                .map_err(ErrorInput::from)?
            {
                return Ok(None);
            }
            serde_json::from_value(read::imported_record_from(
                &reader.db,
                "attempts",
                id.as_str(),
                "authority_command_receipts",
            )?)
            .map(Some)
            .map_err(ErrorInput::from)
        })
    }
    pub fn change_ids_page(
        &self,
        project: &ProjectId,
        after: &str,
        limit: u32,
    ) -> Result<Vec<ChangeId>, ErrorInput> {
        self.change_ids_in_scope(
            project,
            after,
            limit,
            &format!(
                "SELECT id FROM changes WHERE {}=?1 AND id>?2 ORDER BY id LIMIT ?3",
                read::PROJECT_OWNER
            ),
        )
    }
    pub fn running_change_ids_page(
        &self,
        project: &ProjectId,
        after: &str,
        limit: u32,
    ) -> Result<Vec<ChangeId>, ErrorInput> {
        self.change_ids_in_scope(
            project, after, limit,
            &format!("SELECT id FROM changes WHERE {}=?1 AND stage='Running' AND id>?2 ORDER BY id LIMIT ?3", read::PROJECT_OWNER),
        )
    }
    fn change_ids_in_scope(
        &self,
        project: &ProjectId,
        after: &str,
        limit: u32,
        sql: &str,
    ) -> Result<Vec<ChangeId>, ErrorInput> {
        if !(1..=200).contains(&limit) {
            return Err(error("Change page limit must be 1..200").into());
        }
        self.db
            .prepare(sql)
            .map_err(ErrorInput::from)?
            .query_map((project.as_str(), after, limit), |r| {
                r.get::<_, String>(0).map(ChangeId::from)
            })
            .map_err(ErrorInput::from)?
            .collect::<Result<_, _>>()
            .map_err(ErrorInput::from)
    }
    pub fn attempts_for_change(&self, id: &ChangeId) -> Result<Vec<AttemptRecord>, ErrorInput> {
        self.with_read_snapshot(|reader| {
            keys(
                &reader.db,
                "SELECT id FROM attempts WHERE change_id=?1 ORDER BY id",
                id.as_str(),
            )?
            .into_iter()
            .map(|id| {
                reader
                    .attempt(&AttemptId::from(id))?
                    .ok_or_else(|| ErrorInput::from(error("Attempt disappeared")))
            })
            .collect()
        })
    }
    pub fn attempts_for_project(&self, id: &ProjectId) -> Result<Vec<AttemptRecord>, ErrorInput> {
        self.with_read_snapshot(|reader| {
            keys(&reader.db,&format!("SELECT a.id FROM attempts a JOIN changes c ON c.id=a.change_id WHERE {}=?1 ORDER BY a.id",read::PROJECT_OWNER),id.as_str())?.into_iter().map(|id|reader.attempt(&AttemptId::from(id))?.ok_or_else(|| ErrorInput::from(error("Attempt disappeared")))).collect()
        })
    }
    pub fn unresolved_receipts_for_project(
        &self,
        id: &ProjectId,
    ) -> Result<Vec<EffectReceipt>, ErrorInput> {
        self.with_read_snapshot(|reader| {
            keys(
                &reader.db,
                "SELECT id FROM effect_receipts WHERE project_id=?1 AND state='Prepared' ORDER BY id",
                id.as_str(),
            )?
            .into_iter()
            .map(|id| {
                reader.effect_receipt(&ReceiptId::from(id))?
                    .ok_or_else(|| ErrorInput::from(error("Receipt disappeared")))
            })
            .collect()
        })
    }
    pub fn valid_change_bindings(&self) -> Result<BTreeSet<(ProjectId, ChangeId)>, ErrorInput> {
        self.db
            .prepare(&format!("SELECT {},id FROM changes", read::PROJECT_OWNER))
            .map_err(ErrorInput::from)?
            .query_map([], |r| {
                Ok((
                    ProjectId::from(r.get::<_, String>(0)?),
                    ChangeId::from(r.get::<_, String>(1)?),
                ))
            })
            .map_err(ErrorInput::from)?
            .collect::<Result<_, _>>()
            .map_err(ErrorInput::from)
    }
    pub fn has_pending_review(&self, id: &ChangeId) -> Result<bool, ErrorInput> {
        self.with_read_snapshot(|reader| {
            let Some(change) = reader.change_by_id(id)? else {
                return Ok(false);
            };
            Ok(reader
                .change_snapshot(&change.project_id, id)?
                .has_pending_review(id))
        })
    }
    pub fn acquire_writer_lease(
        &mut self,
        project: &ProjectId,
        holder: impl Into<String>,
    ) -> Result<WriterLease, ErrorInput> {
        let holder = holder.into();
        self.update_project_effects(project, &[], &[], |s| {
            s.acquire_writer_lease(project, holder)
                .map_err(ErrorInput::from)
        })
        .map_err(ErrorInput::from)
    }
    pub fn release_writer_lease(&mut self, lease: &WriterLease) -> Result<(), ErrorInput> {
        self.update_project_effects(&lease.project_id, &[], &[], |s| {
            s.release_writer_lease(lease).map_err(ErrorInput::from)
        })
        .map_err(ErrorInput::from)
    }
    pub fn current_writer_lease(
        &self,
        project: &ProjectId,
    ) -> Result<Option<WriterLease>, ErrorInput> {
        self.with_read_snapshot(|reader| {
            let mut scope = AuthorityStore::default();
            hydrate::project(&reader.db, &mut scope, project)?;
            Ok(scope.current_writer_lease(project))
        })
    }
    pub fn lease_is_current(&self, lease: &WriterLease) -> Result<bool, ErrorInput> {
        self.with_read_snapshot(|reader| {
            let mut scope = AuthorityStore::default();
            hydrate::project(&reader.db, &mut scope, &lease.project_id)?;
            Ok(scope.lease_is_current(lease))
        })
    }
}
impl AuthorityRepository {
    pub fn closing_accept_changes(&self, project: &ProjectId) -> Result<Vec<ChangeId>, ErrorInput> {
        self.with_read_snapshot(|reader| {
            let mut closing = Vec::new();
            for id in keys(
                &reader.db,
                &format!(
                    "SELECT p.change_id FROM change_accept_progress p JOIN changes c ON c.id=p.change_id WHERE {}=?1 AND p.done=0",
                    read::PROJECT_OWNER
                ),
                project.as_str(),
            )? {
                let id = ChangeId::from(id);
                if reader.accept_progress(&id)?.is_some_and(|progress| progress.blocks_new_session_turn()) {
                    closing.push(id);
                }
            }
            Ok(closing)
        })
    }

    pub fn pending_change_cleanups(
        &self,
        project: &ProjectId,
    ) -> Result<Vec<ChangeId>, ErrorInput> {
        Ok(keys(
            &self.db,
            "SELECT change_id FROM change_cleanup_progress WHERE project_id=?1 AND result_json IS NULL",
            project.as_str(),
        )?.into_iter().map(ChangeId::from).collect())
    }

    pub fn retained_workspace_deletions(
        &self,
        project: &ProjectId,
    ) -> Result<Vec<(ChangeId, u64)>, ErrorInput> {
        self.verify_project_owner(project)?;
        let mut statement = self.db.prepare(
            "SELECT change_id, expected_revision FROM change_cleanup_progress
             WHERE project_id=?1 AND kind='delete' AND result_json IS NOT NULL
               AND json_type(workspace_cleanup_json, '$.remainingFailure')='object'
             ORDER BY change_id, expected_revision",
        )?;
        let rows = statement.query_map([project.as_str()], |row| {
            Ok((
                ChangeId::from(row.get::<_, String>(0)?),
                row.get::<_, i64>(1)?,
            ))
        })?;
        rows.map(|row| {
            let (change, revision) = row?;
            Ok((change, u64::try_from(revision).map_err(ErrorInput::source)?))
        })
        .collect()
    }

    pub fn approved_definition_projections(
        &self,
        project: &ProjectId,
    ) -> Result<Vec<ChangeId>, ErrorInput> {
        Ok(keys(
            &self.db,
            &format!(
                "SELECT id FROM changes WHERE {}=?1 AND json_extract(definition_revision_json, '$.approved')=1",
                read::PROJECT_OWNER
            ),
            project.as_str(),
        )?.into_iter().map(ChangeId::from).collect())
    }

    pub fn accept_progress_for_project(
        &self,
        project: &ProjectId,
    ) -> Result<Vec<AcceptProgress>, ErrorInput> {
        self.with_read_snapshot(|reader| {
            keys(&reader.db,&format!("SELECT p.change_id FROM change_accept_progress p JOIN changes c ON c.id=p.change_id WHERE {}=?1",read::PROJECT_OWNER),project.as_str())?.into_iter().map(|id|reader.accept_progress(&ChangeId::from(id))?.ok_or_else(|| ErrorInput::from(error("Accept progress disappeared")))).collect()
        })
    }
    pub fn stop_all(
        &mut self,
        project: &ProjectId,
        command: CommandId,
    ) -> Result<Vec<ChangeRecord>, ErrorInput> {
        let tx = self
            .begin_project_write(project, crate::project_storage::BeginWritePolicy::ORDINARY)
            .map_err(ErrorInput::from)?;
        let mut before = AuthorityStore::default();
        hydrate::project(&tx, &mut before, project)?;
        hydrate::commands(&tx, &mut before, std::slice::from_ref(&command))?;
        for id in keys(
            &tx,
            &format!(
                "SELECT id FROM changes WHERE {}=?1 AND stage='Running' ORDER BY id",
                read::PROJECT_OWNER
            ),
            project.as_str(),
        )? {
            before.changes.insert(
                ChangeId::from(id.clone()),
                serde_json::from_value(
                    read::project_change(&tx, &id)?
                        .ok_or_else(|| ErrorInput::from(error("Missing active Change")))?,
                )
                .map_err(ErrorInput::from)?,
            );
        }
        let mut after = before.clone();
        let result = after.stop_all(project, command)?;
        let at = after.command_time_ms()?;
        for change in before.changes.values() {
            let selection = crate::work_storage::RecordSelection::Change(change.id.clone());
            use crate::{action::ActionStore, work_round::RoundStore, work_storage::DomainEdit};
            let previous = <(ActionStore, RoundStore)>::read(&tx, project, &selection)?;
            let mut next = previous.clone();
            next.0
                .cancel_submissions(&mut next.1, project, &change.id, None, at)?;
            for round in next.1.rounds.values_mut() {
                if &round.change_id == &change.id && round.is_open() {
                    round.close(crate::work_round::WorkRoundOutcome::Stopped, at);
                }
            }
            crate::work_storage::save_workflow_control(
                &tx,
                project,
                &crate::work_round::WorkflowControl::paused(change.id.clone(), "humanStopped", at),
            )?;
            let changes = next.save(&tx, project, &selection, &previous)?;
            crate::change_history::append_work_changes(&tx, project, &changes)?;
        }
        persist::delta(&tx, &before, &after)?;
        tx.commit().map_err(ErrorInput::from)?;
        Ok(result)
    }
    pub fn definition_recovery_basis_matches(
        &self,
        action_id: &str,
        project: &ProjectId,
        id: &ChangeId,
        accepted_revision: u64,
    ) -> Result<bool, ErrorInput> {
        let command = CommandId::from(format!("confirm-description:{action_id}"));
        let tx = crate::project_storage::read_transaction(&self.db).map_err(ErrorInput::from)?;
        let store = hydrate::change(&tx, project, id, &[command.clone()], &[])?;
        let matches = store
            .confirmed_definition_revision(action_id, project, id, accepted_revision)
            .is_ok();
        tx.commit().map_err(ErrorInput::from)?;
        Ok(matches)
    }
    pub fn definition_execution_receipt(
        &self,
        action_id: &str,
        project: &ProjectId,
        id: &ChangeId,
    ) -> Result<Option<(ChangeRecord, bool)>, ErrorInput> {
        let command = CommandId::from(format!("materialize-definition:{action_id}"));
        let tx = crate::project_storage::read_transaction(&self.db).map_err(ErrorInput::from)?;
        let store = hydrate::change(&tx, project, id, &[command], &[])?;
        let result = store.definition_execution_receipt(action_id, project, id);
        tx.commit().map_err(ErrorInput::from)?;
        Ok(result)
    }
}
impl AuthorityRepository {
    pub fn legacy_draft_observation_ids(&self) -> Result<Vec<ChangeId>, ErrorInput> {
        Ok(keys(&self.db, "SELECT id FROM changes WHERE stage='Draft' AND json_extract(observation_json,'$.refName')=?1 ORDER BY id", "HEAD")?.into_iter().map(ChangeId::from).collect())
    }
}

impl AuthorityRepository {
    pub fn change_title(
        &self,
        project: &ProjectId,
        id: &ChangeId,
    ) -> Result<Option<String>, ErrorInput> {
        self.db
            .query_row(
                &format!(
                    "SELECT title FROM changes WHERE {}=?1 AND id=?2",
                    read::PROJECT_OWNER
                ),
                (project.as_str(), id.as_str()),
                |r| r.get(0),
            )
            .optional()
            .map_err(ErrorInput::from)
    }
}

impl AuthorityRepository {
    pub fn validate_session_changes(
        &self,
        project: &ProjectId,
        owner: Option<&ChangeId>,
        references: &[ChangeId],
    ) -> Result<(), ErrorInput> {
        AuthorityStore::validate_context_capacity(references)?;
        let tx = crate::project_storage::read_transaction(&self.db).map_err(ErrorInput::from)?;
        let mut scope = AuthorityStore::default();
        if let Some(id) = owner {
            hydrate::one(&tx, &mut scope, id)?;
            scope.ensure_not_cleaning(
                id,
                crate::authority::cleanup::CleanupConflictAttempt::OrdinaryMutation(
                    crate::authority::cleanup::OrdinaryMutationOperation::Review,
                ),
            )?;
            let change = scope
                .changes
                .get(id)
                .ok_or_else(|| AuthorityError::ChangeNotFound(id.clone()))?;
            if &change.project_id != project {
                return Err(AuthorityError::ProjectMismatch.into());
            }
        }
        for id in references {
            hydrate::one(&tx, &mut scope, id)?;
        }
        scope.validate_context_changes(project, owner, references.to_vec())?;
        tx.commit().map_err(ErrorInput::from)
    }
}

impl AuthorityRepository {
    pub fn definition_workspace_revisions(
        &self,
        project: &ProjectId,
        change: &ChangeId,
    ) -> Result<Vec<crate::authority::definition_revision::DefinitionRevision>, ErrorInput> {
        self.verify_project_owner(project)?;
        pending_definition_workspace_revisions(&self.db, project, change)
    }

    pub fn finish_definition_workspace_revision(
        &mut self,
        project: &ProjectId,
        change: &ChangeId,
        revision: Revision,
        plan: Option<(&str, &str)>,
    ) -> Result<(), ErrorInput> {
        let command = CommandId::from(match plan {
            Some((plan, version)) => format!(
                "definition-plan-projection:{}:{plan}:{version}",
                change.as_str()
            ),
            None => format!("definition-projection:{}:{revision}", change.as_str()),
        });
        let commands = [command.clone()];
        let mut tx = self.begin_change(project, change, &commands, &[])?;
        let current = tx
            .changes
            .get(change)
            .ok_or("Definition workspace Change is missing")?;
        if current
            .definition_revision
            .as_ref()
            .is_some_and(|pending| pending.approved)
        {
            tx.complete_definition_revision_projection(project, change, revision, command)?;
        } else {
            let exact = |pending: &crate::authority::definition_revision::DefinitionRevision| {
                pending.revision == revision
                    && pending.plan_id.as_deref() == plan.map(|(plan, _)| plan)
                    && pending.version_id.as_deref() == plan.map(|(_, version)| version)
            };
            if !tx.command_outcomes.contains_key(&command)
                && pending_definition_workspace_revisions(&tx.tx, project, change)?
                    .first()
                    .is_none_or(|pending| !exact(pending))
            {
                return Err(
                    "Definition workspace completion is out of order or unconfirmed".into(),
                );
            }
            tx.record_definition_workspace_completion(project, change, revision, command)?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn definition_proposal_review_at_revision(
        &self,
        project: &ProjectId,
        change: &ChangeId,
        revision: Revision,
    ) -> Result<Option<DefinitionRevisionReview>, AuthorityError> {
        crate::project_storage::validate_owner(&self.db, project).map_err(error)?;
        let mut query=self.db.prepare("SELECT outcome_json FROM authority_command_receipts WHERE domain='authority' AND outcome_kind='Change' AND json_extract(outcome_json,'$.Change.projectId')=?1 AND json_extract(outcome_json,'$.Change.id')=?2 AND json_extract(outcome_json,'$.Change.definitionRevision.revision')=?3 AND json_extract(outcome_json,'$.Change.definitionRevision.planId') IS NULL").map_err(error)?;
        let rows = query
            .query_map(
                rusqlite::params![
                    project.as_str(),
                    change.as_str(),
                    i64::try_from(revision).map_err(error)?
                ],
                |row| row.get::<_, String>(0),
            )
            .map_err(error)?;
        let mut exact = None;
        for raw in rows {
            let outcome: CommandOutcome =
                serde_json::from_str(&raw.map_err(error)?).map_err(error)?;
            if let CommandOutcome::Change(record) = outcome {
                if let Some(pending) = record.definition_revision {
                    let Some(proposal) = pending.proposal else {
                        continue;
                    };
                    if exact.as_ref().is_some_and(|prior| prior != &proposal) {
                        return Err(error("Conflicting exact Definition proposal history"));
                    }
                    exact = Some(proposal);
                }
            }
        }
        Ok(exact.map(|proposal| DefinitionRevisionReview { proposal }))
    }
}

pub(super) fn pending_definition_workspace_revisions(
    db: &Connection,
    project: &ProjectId,
    change: &ChangeId,
) -> Result<Vec<crate::authority::definition_revision::DefinitionRevision>, ErrorInput> {
    let mut statement = db.prepare(
        "SELECT a.outcome_json FROM change_history_events h
         JOIN authority_command_receipts a ON a.domain='authority'
            AND a.command_id=json_extract(h.source_json,'$.commandId')
         WHERE h.project_id=?1 AND h.change_id=?2 AND h.kind='definitionConfirmed'
            AND json_extract(a.outcome_json,'$.Change.definitionRevision.approved')=1
            AND json_type(a.outcome_json,'$.Change.definitionRevision.proposal')='object'
            AND NOT EXISTS (SELECT 1 FROM authority_command_receipts done
                WHERE done.domain='authority'
                  AND done.command_id = CASE
                    WHEN json_extract(a.outcome_json,'$.Change.definitionRevision.planId') IS NOT NULL
                      THEN 'definition-plan-projection:' || h.change_id || ':' ||
                           json_extract(a.outcome_json,'$.Change.definitionRevision.planId') || ':' ||
                           json_extract(a.outcome_json,'$.Change.definitionRevision.versionId')
                    ELSE 'definition-projection:' || h.change_id || ':' ||
                         json_extract(a.outcome_json,'$.Change.definitionRevision.revision')
                  END)
         ORDER BY h.sequence",
    )?;
    let rows = statement.query_map((project.as_str(), change.as_str()), |row| {
        row.get::<_, String>(0)
    })?;
    rows.map(|row| {
        let outcome = serde_json::from_str::<CommandOutcome>(&row?)?;
        match outcome {
            CommandOutcome::Change(record)
                if &record.project_id == project && &record.id == change =>
            {
                record
                    .definition_revision
                    .ok_or_else(|| "Approved Definition receipt is incomplete".into())
            }
            _ => Err("Approved Definition receipt belongs to another Change".into()),
        }
    })
    .collect()
}
