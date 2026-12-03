use super::*;
use crate::{
    action::{ActionExecutionId, ActionStore, ready_request::ReadyRequest},
    candidate::CandidateStore,
    candidate_gate::CandidateGateStore,
    error::ErrorInput,
    evidence::EvidenceStore,
    session::SessionId,
    work_round::RoundStore,
    work_storage::{self, DomainEdit, RecordSelection},
};

#[derive(Clone)]
pub struct ReviewFacts {
    pub actions: ActionStore,
    pub evidence: EvidenceStore,
    pub rounds: RoundStore,
}

impl ReviewFacts {
    pub(super) fn read(
        db: &Connection,
        project: &ProjectId,
        change: &ChangeId,
    ) -> Result<Self, ErrorInput> {
        let selection = RecordSelection::Change(change.clone());
        Ok(Self {
            actions: work_storage::read_domain(db, project, &selection)?,
            evidence: work_storage::read_domain(db, project, &selection)?,
            rounds: work_storage::read_domain(db, project, &selection)?,
        })
    }
}

impl DomainEdit for ReviewFacts {
    fn read(
        db: &Connection,
        project: &ProjectId,
        selection: &RecordSelection,
    ) -> Result<Self, ErrorInput> {
        let RecordSelection::Change(change) = selection else {
            return Err("Review validation requires a Change identity".into());
        };
        Self::read(db, project, change)
    }

    fn save(
        &self,
        db: &Connection,
        project: &ProjectId,
        selection: &RecordSelection,
        before: &Self,
    ) -> Result<Vec<work_storage::WorkChange>, ErrorInput> {
        work_storage::save_domain(db, project, selection, &before.evidence, &self.evidence)
    }
}

impl AuthorityRepository {
    pub fn authority_for_change(
        &self,
        project: &ProjectId,
        change: &ChangeId,
    ) -> Result<AuthorityStore, AuthorityError> {
        self.with_read_snapshot(|repository| {
            let mut authority = hydrate::change(&repository.db, project, change, &[], &[])?;
            hydrate::human_decisions(&repository.db, &mut authority, change)?;
            Ok(authority)
        })
        .map_err(error)
    }

    pub fn review_facts(
        &self,
        project: &ProjectId,
        change: &ChangeId,
    ) -> Result<ReviewFacts, AuthorityError> {
        self.with_read_snapshot(|repository| ReviewFacts::read(&repository.db, project, change))
            .map_err(error)
    }

    pub fn has_pending_change_commit(
        &self,
        project: &ProjectId,
        change: &ChangeId,
    ) -> Result<bool, ErrorInput> {
        self.verify_project_owner(project)?;
        has_pending_change_commit(&self.db, change)
    }

    pub fn ready_request_by_id(
        &self,
        project: &ProjectId,
        id: &str,
    ) -> Result<Option<ReadyRequest>, ErrorInput> {
        self.read_ready_request(project, None, id)
    }

    pub fn ready_request_for_change(
        &self,
        project: &ProjectId,
        change: &ChangeId,
        id: &str,
    ) -> Result<Option<ReadyRequest>, ErrorInput> {
        self.read_ready_request(project, Some(change), id)
    }

    fn read_ready_request(
        &self,
        project: &ProjectId,
        change: Option<&ChangeId>,
        id: &str,
    ) -> Result<Option<ReadyRequest>, ErrorInput> {
        self.verify_project_owner(project)?;
        let row: Option<(String, String)> = self.db.query_row(
            "SELECT action_id,record_json FROM work_round_submissions WHERE id=?1 AND (?2 IS NULL OR change_id=?2)",
            (id, change.map(ChangeId::as_str)),
            |row| Ok((row.get(0)?, row.get(1)?)),
        ).optional()?;
        row.map(|(action, json)| {
            let request: ReadyRequest = serde_json::from_str(&json)?;
            if request.request_id != id || request.execution_id.as_str() != action {
                return Err("Ready submission differs from its indexed identity".into());
            }
            Ok(request)
        })
        .transpose()
    }

    pub fn review_for_session(
        &self,
        project: &ProjectId,
        change: &ChangeId,
        session: &SessionId,
    ) -> Result<Option<crate::evidence::review::EvidenceReview>, ErrorInput> {
        self.review_by_key(project, change, "id", session.as_str())
    }

    pub fn review_for_ready_request(
        &self,
        project: &ProjectId,
        change: &ChangeId,
        request: &str,
    ) -> Result<Option<crate::evidence::review::EvidenceReview>, ErrorInput> {
        self.review_by_key(
            project,
            change,
            "json_extract(record_json,'$.readyRequestId')",
            request,
        )
    }

    fn review_by_key(
        &self,
        project: &ProjectId,
        change: &ChangeId,
        column: &str,
        key: &str,
    ) -> Result<Option<crate::evidence::review::EvidenceReview>, ErrorInput> {
        self.verify_project_owner(project)?;
        let mut stmt = self.db.prepare(&format!(
            "SELECT id,action_id,record_json FROM work_reviews WHERE change_id=?1 AND {column}=?2 ORDER BY id LIMIT 1",
        ))?;
        let mut rows = stmt.query((change.as_str(), key))?;
        let Some(row) = rows.next()? else {
            return Ok(None);
        };
        let session: String = row.get(0)?;
        let action: String = row.get(1)?;
        let review: crate::evidence::review::EvidenceReview =
            serde_json::from_str(&row.get::<_, String>(2)?)?;
        if review.input.project_id != *project
            || review.input.change_id != *change
            || review.session_id.as_str() != session
            || review.execution_id.as_str() != action
        {
            return Err("Review differs from its indexed identity".into());
        }
        Ok(Some(review))
    }

    pub fn actions_for_change(
        &self,
        project: &ProjectId,
        change: &ChangeId,
    ) -> Result<ActionStore, AuthorityError> {
        self.with_read_snapshot(|repository| {
            work_storage::read_domain(
                &repository.db,
                project,
                &RecordSelection::Change(change.clone()),
            )
        })
        .map_err(error)
    }

    pub fn actions_for_session(
        &self,
        project: &ProjectId,
        session: &SessionId,
    ) -> Result<ActionStore, AuthorityError> {
        self.with_read_snapshot(|repository| {
            work_storage::read_domain(
                &repository.db,
                project,
                &RecordSelection::Session(session.clone()),
            )
        })
        .map_err(error)
    }

    pub fn action_receipts(
        &self,
        project: &ProjectId,
        action: &ActionExecutionId,
    ) -> Result<ActionStore, AuthorityError> {
        self.with_read_snapshot(|repository| {
            work_storage::read_domain(
                &repository.db,
                project,
                &RecordSelection::Action(action.clone()),
            )
        })
        .map_err(error)
    }

    pub fn active_project_actions(
        &self,
        project: &ProjectId,
    ) -> Result<ActionStore, AuthorityError> {
        self.verify_project_owner(project).map_err(error)?;
        self.with_read_snapshot(|repository| {
            let mut statement = repository.db.prepare(
                "SELECT id,record_json FROM work_actions WHERE json_extract(record_json,'$.status')='active' ORDER BY id",
            )?;
            let rows = statement.query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })?;
            let mut actions = ActionStore::default();
            for row in rows {
                let (id, json) = row?;
                let action: crate::action::ActionExecution = serde_json::from_str(&json)?;
                if action.id.as_str() != id || &action.project_id != project {
                    return Err("Active Action differs from its indexed scope".into());
                }
                actions.executions.insert(action.id.clone(), action);
            }
            Ok(actions)
        }).map_err(error)
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn project_actions(&self, project: &ProjectId) -> Result<ActionStore, AuthorityError> {
        self.with_read_snapshot(|repository| {
            work_storage::read_domain(&repository.db, project, &RecordSelection::Project)
        })
        .map_err(error)
    }

    pub fn rounds_for_change(
        &self,
        project: &ProjectId,
        change: &ChangeId,
    ) -> Result<RoundStore, AuthorityError> {
        self.with_read_snapshot(|repository| {
            work_storage::read_domain(
                &repository.db,
                project,
                &RecordSelection::Change(change.clone()),
            )
        })
        .map_err(error)
    }

    pub fn evidence_for_change(
        &self,
        project: &ProjectId,
        change: &ChangeId,
    ) -> Result<EvidenceStore, AuthorityError> {
        self.with_read_snapshot(|repository| {
            work_storage::read_domain(
                &repository.db,
                project,
                &RecordSelection::Change(change.clone()),
            )
        })
        .map_err(error)
    }

    pub fn candidates_for_change(
        &self,
        project: &ProjectId,
        change: &ChangeId,
    ) -> Result<CandidateStore, AuthorityError> {
        self.with_read_snapshot(|repository| {
            work_storage::read_domain(
                &repository.db,
                project,
                &RecordSelection::Change(change.clone()),
            )
        })
        .map_err(error)
    }

    pub fn gate_configuration(
        &self,
        project: &ProjectId,
    ) -> Result<CandidateGateStore, AuthorityError> {
        self.with_read_snapshot(|repository| {
            work_storage::read_domain(&repository.db, project, &RecordSelection::GateConfiguration)
        })
        .map_err(error)
    }

    pub fn gates_for_change(
        &self,
        project: &ProjectId,
        change: &ChangeId,
    ) -> Result<CandidateGateStore, AuthorityError> {
        self.with_read_snapshot(|repository| {
            work_storage::read_domain(
                &repository.db,
                project,
                &RecordSelection::Change(change.clone()),
            )
        })
        .map_err(error)
    }

    pub(super) fn edit_domains<D: DomainEdit + Clone, T>(
        &mut self,
        project: &ProjectId,
        selection: &RecordSelection,
        update: impl FnOnce(&mut D) -> Result<T, ErrorInput>,
    ) -> Result<T, ErrorInput> {
        self.edit_domains_checked(project, selection, |_| Ok(()), update)
    }

    pub(super) fn edit_domains_checked<D: DomainEdit + Clone, T>(
        &mut self,
        project: &ProjectId,
        selection: &RecordSelection,
        admit: impl FnOnce(&Connection) -> Result<(), ErrorInput>,
        update: impl FnOnce(&mut D) -> Result<T, ErrorInput>,
    ) -> Result<T, ErrorInput> {
        let tx =
            self.begin_project_write(project, crate::project_storage::BeginWritePolicy::ORDINARY)?;
        admit(&tx)?;
        let before = D::read(&tx, project, selection)?;
        let mut after = before.clone();
        let result = update(&mut after)?;
        let changes = after.save(&tx, project, selection, &before)?;
        crate::change_history::append_work_changes(&tx, project, &changes)?;
        tx.commit().map_err(ErrorInput::source)?;
        Ok(result)
    }

    pub(super) fn edit_change_domains<D: DomainEdit + Clone, T>(
        &mut self,
        project: &ProjectId,
        change: &ChangeId,
        commands: &[CommandId],
        references: &[ChangeId],
        update: impl FnOnce(&mut AuthorityStore, &mut D) -> Result<T, ErrorInput>,
    ) -> Result<T, ErrorInput> {
        let mut transaction = self.begin_change(project, change, commands, references)?;
        let result = transaction.edit_domains(change, update)?;
        transaction.commit()?;
        Ok(result)
    }
}

impl AuthorityTransaction<'_> {
    fn require_change(&self, change: &ChangeId) -> Result<(), AuthorityError> {
        if self.change.as_ref() != Some(change) {
            return Err(AuthorityError::Persistence(
                "Transaction does not own this Change".into(),
            ));
        }
        Ok(())
    }

    pub(super) fn edit_domains<D: DomainEdit + Clone, T>(
        &mut self,
        change: &ChangeId,
        update: impl FnOnce(&mut AuthorityStore, &mut D) -> Result<T, ErrorInput>,
    ) -> Result<T, ErrorInput> {
        self.require_change(change)?;
        let selection = RecordSelection::Change(change.clone());
        let before = D::read(&self.tx, &self.project, &selection)?;
        let mut after = before.clone();
        let result = update(&mut self.after, &mut after)?;
        let changes = after.save(&self.tx, &self.project, &selection, &before)?;
        crate::change_history::append_work_changes(&self.tx, &self.project, &changes)?;
        Ok(result)
    }

    pub(super) fn has_pending_change_commit(&self, change: &ChangeId) -> Result<bool, ErrorInput> {
        self.require_change(change)?;
        has_pending_change_commit(&self.tx, change)
    }

    pub(super) fn action_receipts(
        &self,
        id: &ActionExecutionId,
    ) -> Result<ActionStore, ErrorInput> {
        work_storage::read_domain(
            &self.tx,
            &self.project,
            &RecordSelection::Action(id.clone()),
        )
    }

    pub fn actions_for_change(&self, change: &ChangeId) -> Result<ActionStore, AuthorityError> {
        self.require_change(change)?;
        work_storage::read_domain(
            &self.tx,
            &self.project,
            &RecordSelection::Change(change.clone()),
        )
        .map_err(error)
    }

    pub fn rounds_for_change(&self, change: &ChangeId) -> Result<RoundStore, AuthorityError> {
        self.require_change(change)?;
        work_storage::read_domain(
            &self.tx,
            &self.project,
            &RecordSelection::Change(change.clone()),
        )
        .map_err(error)
    }

    pub fn evidence_for_change(&self, change: &ChangeId) -> Result<EvidenceStore, AuthorityError> {
        self.require_change(change)?;
        work_storage::read_domain(
            &self.tx,
            &self.project,
            &RecordSelection::Change(change.clone()),
        )
        .map_err(error)
    }

    pub fn candidates_for_change(
        &self,
        change: &ChangeId,
    ) -> Result<CandidateStore, AuthorityError> {
        self.require_change(change)?;
        work_storage::read_domain(
            &self.tx,
            &self.project,
            &RecordSelection::Change(change.clone()),
        )
        .map_err(error)
    }

    pub fn gates_for_change(
        &self,
        change: &ChangeId,
    ) -> Result<CandidateGateStore, AuthorityError> {
        self.require_change(change)?;
        work_storage::read_domain(
            &self.tx,
            &self.project,
            &RecordSelection::Change(change.clone()),
        )
        .map_err(error)
    }
}

fn has_pending_change_commit(
    db: &Connection,
    change: &ChangeId,
) -> Result<bool, ErrorInput> {
    Ok(db.query_row(
        "SELECT EXISTS(SELECT 1 FROM work_pending_commits WHERE change_id=?1)",
        [change.as_str()],
        |row| row.get(0),
    )?)
}

#[cfg(any(test, feature = "test-support"))]
mod fixtures;
