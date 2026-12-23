use super::*;
use crate::{
    error::ErrorInput,
    session::{AgentTrigger, SessionId, SessionReadScope, SessionStore, TurnId},
    work_round::{RoundHandoff, RoundStore, WorkRound, WorkRoundOutcome, WorkflowControl},
    work_storage::{DomainEdit, RecordSelection},
};

mod reads;

impl AuthorityRepository {
    pub fn ensure_work_round(
        &mut self,
        project: &ProjectId,
        change: &ChangeId,
        attempt: &AttemptId,
        worker: &SessionId,
        at: u64,
    ) -> Result<WorkRound, ErrorInput> {
        self.bind_work_round(project, change, attempt, worker, at)
            .map(|(round, _)| round)
    }

    pub fn bind_work_round(
        &mut self,
        project: &ProjectId,
        change: &ChangeId,
        attempt: &AttemptId,
        worker: &SessionId,
        at: u64,
    ) -> Result<(WorkRound, Vec<String>), ErrorInput> {
        self.edit_domains(
            project,
            &RecordSelection::Change(change.clone()),
            |(actions, rounds): &mut (crate::action::ActionStore, RoundStore)| {
                bind_worker(actions, rounds, change, attempt, worker, at, false, false)
            },
        )
    }

    pub fn admit_work_round_worker(
        &mut self,
        project: &ProjectId,
        previous_sessions: &SessionStore,
        next_sessions: &SessionStore,
        worker_id: &SessionId,
        inherit_progress: bool,
        at: u64,
    ) -> Result<Vec<String>, ErrorInput> {
        let worker = next_sessions
            .session(worker_id)
            .filter(|session| {
                session.project_id == *project
                    && session.parent_session_id.is_none()
                    && matches!(
                        session.trigger,
                        Some(AgentTrigger::ApproveAndRun | AgentTrigger::Run | AgentTrigger::Rerun)
                    )
            })
            .ok_or_else(|| {
                admission_rejected("Worker Session does not match its execution scope")
            })?;
        let change = worker
            .change_id()
            .ok_or_else(|| admission_rejected("Worker Session requires a Change"))?;
        let attempt = worker
            .attempt_id
            .as_ref()
            .ok_or_else(|| admission_rejected("Worker Session requires an Attempt"))?;
        let scope = RecordSelection::Change(change.clone());
        let tx = self.begin_change_write(project, change)?;
        let before = <(crate::action::ActionStore, RoundStore)>::read(&tx, project, &scope)?;
        if previous_sessions.session(worker_id).is_some()
            && before
                .1
                .rounds_for_change(change)
                .iter()
                .any(|round| &round.attempt_id == attempt && &round.worker_session_id == worker_id)
        {
            return Ok(Vec::new());
        }
        let current: ChangeRecord = serde_json::from_value(
            read::project_change(&tx, change.as_str())?
                .ok_or_else(|| admission_rejected("WorkRound Change is unavailable"))?,
        )?;
        if current.stage != Stage::Running || current.attempt_id.as_ref() != Some(attempt) {
            return Err(admission_rejected("WorkRound Attempt is no longer current"));
        }
        if inherit_progress {
            super::human_decisions::require_no_pending(&tx, change)?;
        }
        let mut after = before.clone();
        let (_, changed) = bind_worker(
            &after.0,
            &mut after.1,
            change,
            attempt,
            worker_id,
            at,
            inherit_progress,
            false,
        )?;
        next_sessions
            .persist_owned_project_delta_in(&tx, project, previous_sessions)
            .map_err(ErrorInput::source)?;
        let changes = after.save(&tx, project, &scope, &before)?;
        crate::change_history::append_work_changes(&tx, project, &changes)?;
        tx.commit().map_err(ErrorInput::source)?;
        Ok(changed)
    }

    pub fn continue_work_round_worker(
        &mut self,
        project: &ProjectId,
        worker: &crate::session::AgentSession,
        at: u64,
    ) -> Result<Vec<String>, ErrorInput> {
        if worker.project_id != *project
            || worker.parent_session_id.is_some()
            || !matches!(
                worker.trigger,
                Some(AgentTrigger::ApproveAndRun | AgentTrigger::Run | AgentTrigger::Rerun)
            )
        {
            return Err(admission_rejected(
                "Continued worker Session does not match its execution scope",
            ));
        }
        let change = worker
            .change_id()
            .ok_or_else(|| admission_rejected("Continued worker Session requires a Change"))?;
        let attempt = worker
            .attempt_id
            .as_ref()
            .ok_or_else(|| admission_rejected("Continued worker Session requires an Attempt"))?;
        let scope = RecordSelection::Change(change.clone());
        let tx = self.begin_change_write(project, change)?;
        let before = <(crate::action::ActionStore, RoundStore)>::read(&tx, project, &scope)?;
        if let Some(active) = before.1.active_round(change, attempt) {
            if &active.worker_session_id == &worker.id {
                return Ok(Vec::new());
            }
            return Err(admission_rejected(
                "WorkRound already has a different active worker",
            ));
        }
        let current: ChangeRecord = serde_json::from_value(
            read::project_change(&tx, change.as_str())?
                .ok_or_else(|| admission_rejected("WorkRound Change is unavailable"))?,
        )?;
        if current.stage != Stage::Running || current.attempt_id.as_ref() != Some(attempt) {
            return Err(admission_rejected("WorkRound Attempt is no longer current"));
        }
        super::human_decisions::require_no_pending(&tx, change)?;
        let mut after = before.clone();
        let (_, changed) = bind_worker(
            &after.0,
            &mut after.1,
            change,
            attempt,
            &worker.id,
            at,
            true,
            true,
        )?;
        let changes = after.save(&tx, project, &scope, &before)?;
        crate::change_history::append_work_changes(&tx, project, &changes)?;
        tx.commit().map_err(ErrorInput::source)?;
        Ok(changed)
    }

    pub fn close_work_round(
        &mut self,
        project: &ProjectId,
        change: &ChangeId,
        round_id: &str,
        outcome: WorkRoundOutcome,
        at: u64,
    ) -> Result<WorkRound, ErrorInput> {
        self.edit_domains_checked(
            project,
            &RecordSelection::Change(change.clone()),
            |db| {
                if matches!(
                    outcome,
                    WorkRoundOutcome::Incomplete | WorkRoundOutcome::Blocked
                ) {
                    super::human_decisions::require_no_pending(db, change)?;
                }
                Ok(())
            },
            |rounds: &mut crate::work_round::RoundStore| {
                let round = rounds
                    .rounds
                    .get_mut(round_id)
                    .ok_or("WorkRound disappeared")?;
                if round.change_id != *change {
                    return Err("WorkRound belongs to another Change".into());
                }
                if round.is_open() {
                    round.close(outcome, at);
                } else if round.outcome != Some(outcome) {
                    return Err("Closed WorkRound already has a different outcome".into());
                }
                Ok(round.clone())
            },
        )
    }

    pub fn reject_round_with_handoff(
        &mut self,
        project: &ProjectId,
        change: &ChangeId,
        round_id: &str,
        outcome: WorkRoundOutcome,
        handoff: RoundHandoff,
        settle_submission: Option<Result<serde_json::Value, ErrorInput>>,
        at: u64,
    ) -> Result<(), ErrorInput> {
        if &handoff.change_id != change {
            return Err("Round handoff belongs to another Change".into());
        }
        self.edit_domains_checked(
            project,
            &RecordSelection::Change(change.clone()),
            |db| super::human_decisions::require_no_pending(db, change),
            |(actions, rounds): &mut (
                crate::action::ActionStore,
                crate::work_round::RoundStore,
            )| {
                let submission_id = rounds
                    .rounds
                    .get(round_id)
                    .and_then(|round| round.submission_id.clone());
                let round = rounds
                    .rounds
                    .get_mut(round_id)
                    .ok_or("WorkRound disappeared")?;
                if &round.change_id != change {
                    return Err("WorkRound belongs to another Change".into());
                }
                if round.is_open() {
                    round.close(outcome, at);
                } else if round.outcome != Some(outcome) {
                    return Err("Closed WorkRound already has a different outcome".into());
                }
                rounds
                    .put_handoff(handoff.clone())
                    .map_err(ErrorInput::message)?;
                let round = rounds.rounds.get_mut(round_id).expect("checked WorkRound");
                round.handoff_id = Some(handoff.handoff_id.clone());
                if let (Some(id), Some(result)) = (submission_id, settle_submission)
                    && let Some(submission) = actions.submission_by_id(&id)
                    && submission.status == crate::work_round::SubmissionStatus::Working
                {
                    actions
                        .finish_submission(
                            &submission.execution_id,
                            &submission.request_key,
                            result,
                            at,
                        )
                        .map_err(ErrorInput::message)?;
                }
                Ok(())
            },
        )
    }

    pub fn set_round_review_session(
        &mut self,
        project: &ProjectId,
        change: &ChangeId,
        round_id: &str,
        review_session: &SessionId,
        at: u64,
    ) -> Result<WorkRound, ErrorInput> {
        self.edit_domains(
            project,
            &RecordSelection::Change(change.clone()),
            |rounds: &mut crate::work_round::RoundStore| {
                let round = rounds
                    .rounds
                    .get_mut(round_id)
                    .ok_or("WorkRound disappeared")?;
                if let Some(existing) = round.review_session_id.as_ref()
                    && existing != review_session
                {
                    return Err("WorkRound already owns a different reviewer Session".into());
                }
                round.review_session_id = Some(review_session.clone());
                round.updated_at_ms = at;
                Ok(round.clone())
            },
        )
    }

    pub fn record_round_handoff(
        &mut self,
        project: &ProjectId,
        change: &ChangeId,
        handoff: RoundHandoff,
    ) -> Result<RoundHandoff, ErrorInput> {
        if handoff.change_id != *change {
            return Err("Round handoff belongs to another Change".into());
        }
        self.edit_domains(
            project,
            &RecordSelection::Change(change.clone()),
            |rounds: &mut crate::work_round::RoundStore| {
                rounds
                    .put_handoff(handoff.clone())
                    .map_err(ErrorInput::message)?;
                let round = rounds
                    .rounds
                    .get_mut(&handoff.round_id)
                    .ok_or("Handoff source WorkRound disappeared")?;
                round.handoff_id = Some(handoff.handoff_id.clone());
                Ok(handoff)
            },
        )
    }

    pub fn admit_work_round_turn(
        &mut self,
        previous: &SessionStore,
        next: &SessionStore,
        session_id: &SessionId,
        turn_id: &TurnId,
        resume_round_id: Option<&str>,
        worker_basis: Option<crate::work_round::WorkerTurnBasis<'_>>,
    ) -> Result<Option<String>, ErrorInput> {
        let session = previous
            .session(session_id)
            .ok_or_else(|| admission_rejected("WorkRound Session is unavailable"))?;
        let proposed = next
            .session(session_id)
            .ok_or_else(|| admission_rejected("WorkRound Session is unavailable"))?;
        if proposed.project_id != session.project_id
            || proposed.subject != session.subject
            || proposed.session_space != session.session_space
            || proposed.attempt_id != session.attempt_id
            || proposed.trigger != session.trigger
            || proposed.parent_session_id != session.parent_session_id
        {
            return Err(admission_rejected("WorkRound Session identity changed"));
        }
        let turn = next
            .turn(turn_id)
            .filter(|turn| &turn.session_id == session_id)
            .ok_or_else(|| admission_rejected("WorkRound Turn belongs to different input"))?;
        let project = &session.project_id;
        let tx =
            self.begin_project_write(project, crate::project_storage::BeginWritePolicy::ORDINARY)?;
        let persisted = SessionStore::read_owner_verified_scope_in(
            &tx,
            project,
            &SessionReadScope::Session(session_id.clone()),
        )
        .map_err(ErrorInput::source)?;
        if let Some(existing) = persisted.turn(turn_id) {
            return if existing == turn {
                Ok(None)
            } else {
                Err(admission_rejected(
                    "WorkRound Turn belongs to different input",
                ))
            };
        }
        if previous.turn(turn_id).is_some()
            || previous.active_turn_for_session(session_id).is_some()
            || persisted.active_turn_for_session(session_id).is_some()
            || next.active_turn_for_session(session_id).as_ref() != Some(&turn)
        {
            return Err(admission_rejected(
                "WorkRound admission requires a new active Turn",
            ));
        }
        if let Some(change) = session.change_id() {
            crate::authority_storage::require_writable_change(&tx, project, change.as_str())?;
            super::human_decisions::require_no_pending(&tx, change)?;
        }
        let mut handoff_source = None;
        if let Some(basis) = worker_basis {
            let change = session
                .change_id()
                .ok_or_else(|| admission_rejected("WorkRound Session requires a Change"))?;
            super::implementation::require_worker_definition(
                &tx,
                change,
                basis.definition_revision,
            )?;
            if let Some(handoff) = basis.handoff_id {
                handoff_source = Some(consume_worker_handoff(
                    &tx,
                    project,
                    change,
                    session_id,
                    handoff,
                    turn.started_at_ms,
                )?);
            }
        }
        let work_delta = if let Some(round_id) = resume_round_id {
            let change = session
                .change_id()
                .ok_or_else(|| admission_rejected("WorkRound Session requires a Change"))?;
            let current: ChangeRecord = serde_json::from_value(
                read::project_change(&tx, change.as_str())
                    .map_err(ErrorInput::source)?
                    .ok_or_else(|| admission_rejected("WorkRound Change is unavailable"))?,
            )
            .map_err(ErrorInput::source)?;
            if current.stage != Stage::Running || current.attempt_id != session.attempt_id {
                return Err(admission_rejected("WorkRound Attempt is no longer current"));
            }
            let attempt = current
                .attempt_id
                .as_ref()
                .ok_or_else(|| admission_rejected("WorkRound Attempt is unavailable"))?;
            let scope = RecordSelection::Change(change.clone());
            let rounds: RoundStore = crate::work_storage::read_domain(&tx, project, &scope)?;
            let active = rounds
                .active_round(change, attempt)
                .filter(|round| round.round_id == round_id)
                .ok_or_else(|| admission_rejected("WorkRound is no longer current and open"))?;
            let mut evidence_delta = None;
            if active.review_session_id.as_ref() == Some(session_id) {
                let mut authority =
                    hydrate::change(&tx, project, change, &[], &[]).map_err(ErrorInput::from)?;
                hydrate::human_decisions(&tx, &mut authority, change).map_err(ErrorInput::from)?;
                let facts = super::owner_reads::ReviewFacts {
                    actions: crate::work_storage::read_domain(&tx, project, &scope)?,
                    evidence: crate::work_storage::read_domain(&tx, project, &scope)?,
                    rounds: rounds.clone(),
                };
                let basis = &facts
                    .evidence
                    .review_for_session(session_id)
                    .ok_or_else(|| admission_rejected("Review is unavailable"))?
                    .input
                    .material_basis;
                Self::review_automatic_continuation_input(
                    &session, previous, &authority, &facts, basis,
                )?;
                let mut evidence = facts.evidence.clone();
                evidence.resume_review(session_id)?;
                evidence_delta = Some((facts.evidence, evidence));
            }
            let mut after = rounds.clone();
            let round = after
                .rounds
                .get_mut(&active.round_id)
                .expect("active round");
            let count = if &round.worker_session_id == session_id {
                &mut round.worker_resume_count
            } else if round.review_session_id.as_ref() == Some(session_id) {
                &mut round.reviewer_resume_count
            } else {
                return Err(admission_rejected(
                    "Session does not own this WorkRound role",
                ));
            };
            if *count >= crate::work_round::MAX_IN_SESSION_RESUMES {
                return Err(admission_rejected(
                    "WorkRound role already used its single continuation",
                ));
            }
            *count += 1;
            round.updated_at_ms = turn.started_at_ms;
            Some((scope, rounds, after, evidence_delta))
        } else {
            None
        };
        next.persist_owned_project_delta_in(&tx, project, previous)
            .map_err(ErrorInput::source)?;
        if let Some((scope, before, after, evidence_delta)) = work_delta {
            let mut changes =
                crate::work_storage::save_domain(&tx, project, &scope, &before, &after)?;
            if let Some((before, after)) = evidence_delta {
                changes.extend(crate::work_storage::save_domain(
                    &tx, project, &scope, &before, &after,
                )?);
            }
            crate::change_history::append_work_changes(&tx, project, &changes)
                .map_err(ErrorInput::source)?;
        }
        tx.commit().map_err(ErrorInput::source)?;
        Ok(handoff_source)
    }

    pub fn record_round_progress(
        &mut self,
        project: &ProjectId,
        change: &ChangeId,
        round_id: &str,
        fingerprint: &str,
        at: u64,
    ) -> Result<WorkRound, ErrorInput> {
        self.edit_domains_checked(
            project,
            &RecordSelection::Change(change.clone()),
            |db| super::human_decisions::require_no_pending(db, change),
            |rounds: &mut crate::work_round::RoundStore| {
                let round = rounds
                    .rounds
                    .get_mut(round_id)
                    .ok_or("WorkRound disappeared")?;
                round.progress_fingerprint = Some(fingerprint.into());
                round.updated_at_ms = at;
                Ok(round.clone())
            },
        )
    }

    pub fn read_work_round_summary(
        &self,
        project: &ProjectId,
        id: &ChangeId,
        active: impl FnOnce(&crate::session::SessionId) -> bool,
    ) -> Result<Option<crate::work_round::WorkRoundListSummary>, ErrorInput> {
        let tx = crate::project_storage::read_transaction(&self.db).map_err(ErrorInput::from)?;
        let ids = std::slice::from_ref(id);
        self.verify_project_owner(project)?;
        let facts = crate::work_storage::round_list_facts(&tx, ids)?;
        let summary = facts.summary(id, active);
        tx.commit().map_err(ErrorInput::from)?;
        Ok(summary)
    }

    pub fn work_round_advance_candidate(
        &self,
        project: &ProjectId,
        change: &ChangeId,
        require_idle: bool,
    ) -> Result<Option<ChangeRecord>, ErrorInput> {
        let eligible: bool = self.db.query_row(
            &format!(
                "SELECT EXISTS(
                SELECT 1 FROM changes c
                WHERE {}=?1 AND c.id=?2 AND c.stage='Running'
                  AND c.current_attempt_id IS NOT NULL
                  AND (?3=0 OR NOT EXISTS (SELECT 1 FROM work_rounds r
                      WHERE r.change_id=c.id
                        AND r.attempt_id=c.current_attempt_id AND r.round_outcome IS NULL))
                  AND NOT EXISTS (SELECT 1 FROM work_round_workflows w
                      WHERE w.change_id=c.id AND w.playing=0)
                  AND NOT EXISTS (SELECT 1 FROM work_pending_commits p
                      WHERE p.change_id=c.id
                        AND json_extract(p.record_json,'$.postcondition.kind')='projectFiles')
            )",
                read::PROJECT_OWNER
            ),
            (project.as_str(), change.as_str(), require_idle),
            |row| row.get(0),
        )?;
        if !eligible {
            return Ok(None);
        }
        let record = self.change(project, change)?;
        if require_idle && record.execution_state != crate::authority::ExecutionState::Active {
            return Ok(None);
        }
        let mut statement = self.db.prepare(
            "SELECT record_json FROM work_actions
             WHERE change_id=?1
               AND json_extract(record_json,'$.kind') IN ('approveAndRun','resumeChange')
               AND json_extract(record_json,'$.status')<>'completed'",
        )?;
        let rows = statement.query_map([change.as_str()], |row| row.get::<_, String>(0))?;
        let actions = rows
            .map(|row| {
                serde_json::from_str::<crate::action::ActionExecution>(&row?)
                    .map_err(ErrorInput::source)
            })
            .collect::<Result<Vec<_>, ErrorInput>>()?;
        Ok(
            (crate::action::startup::plan_activity(&actions, project, change)
                == crate::action::startup::PlanActivity::None)
                .then_some(record),
        )
    }

    pub fn work_round_session_is_current(
        &self,
        project: &ProjectId,
        change: &ChangeId,
        attempt: Option<&AttemptId>,
        session: &SessionId,
    ) -> Result<Option<bool>, ErrorInput> {
        self.verify_project_owner(project)?;
        self.db
            .query_row(
                "SELECT MAX(is_open) FROM (
                    SELECT round_outcome IS NULL AS is_open
                    FROM work_rounds INDEXED BY work_rounds_session
                    WHERE session_id=?1 AND change_id=?2
                      AND (?3 IS NULL OR attempt_id=?3)
                    UNION ALL
                    SELECT round_outcome IS NULL
                    FROM work_rounds INDEXED BY work_rounds_reviewer_session
                    WHERE review_session_id=?1 AND change_id=?2
                      AND (?3 IS NULL OR attempt_id=?3)
                )",
                (
                    session.as_str(),
                    change.as_str(),
                    attempt.map(AttemptId::as_str),
                ),
                |row| row.get(0),
            )
            .map_err(ErrorInput::source)
    }

    pub fn current_work_round(
        &self,
        project: &ProjectId,
        change: &ChangeId,
    ) -> Result<Option<WorkRound>, ErrorInput> {
        let record: Option<String> = self
            .db
            .query_row(
                &format!(
                    "SELECT (
                SELECT r.record_json FROM work_rounds r
                WHERE r.change_id=c.id
                  AND r.attempt_id=c.current_attempt_id
                  AND r.round_outcome IS NULL
                ORDER BY r.round_ordinal DESC,r.id DESC LIMIT 1
             ) FROM changes c WHERE {}=?1 AND c.id=?2",
                    read::PROJECT_OWNER
                ),
                (project.as_str(), change.as_str()),
                |row| row.get(0),
            )
            .optional()?
            .ok_or_else(|| AuthorityError::ChangeNotFound(change.clone()))?;
        record
            .map(|record| serde_json::from_str(&record).map_err(ErrorInput::source))
            .transpose()
    }

    pub fn has_working_round_submission(
        &self,
        project: &ProjectId,
        round: &WorkRound,
    ) -> Result<bool, ErrorInput> {
        self.verify_project_owner(project)?;
        let Some(submission) = &round.submission_id else {
            return Ok(false);
        };
        self.db.query_row(
            "SELECT EXISTS(SELECT 1 FROM work_round_submissions WHERE change_id=?1 AND id=?2 AND json_extract(record_json, '$.status')='working')",
            (round.change_id.as_str(), submission),
            |row| row.get(0),
        ).map_err(ErrorInput::from)
    }

    pub fn round_store(
        &self,
        project: &ProjectId,
        change: &ChangeId,
    ) -> Result<RoundStore, ErrorInput> {
        self.rounds_for_change(project, change).map_err(Into::into)
    }

    pub fn save_workflow_control(
        &mut self,
        project: &ProjectId,
        control: &WorkflowControl,
    ) -> Result<(), ErrorInput> {
        let tx =
            self.begin_project_write(project, crate::project_storage::BeginWritePolicy::ORDINARY)?;
        crate::work_storage::save_workflow_control(&tx, project, control)?;
        tx.commit().map_err(ErrorInput::source)
    }

    pub fn read_workflow_control(
        &self,
        project: &ProjectId,
        change: &ChangeId,
    ) -> Result<Option<WorkflowControl>, ErrorInput> {
        self.verify_project_owner(project)?;
        crate::work_storage::workflow_control(&self.db, change)
    }
}

fn bind_worker(
    actions: &crate::action::ActionStore,
    rounds: &mut RoundStore,
    change: &ChangeId,
    attempt: &AttemptId,
    worker: &SessionId,
    at: u64,
    inherit_progress: bool,
    allow_historical_worker: bool,
) -> Result<(WorkRound, Vec<String>), ErrorInput> {
    let mut changed_rounds = Vec::new();
    if let Some(existing) = rounds.active_round(change, attempt) {
        if &existing.worker_session_id == worker {
            return Ok((existing.clone(), changed_rounds));
        }
        if let Some(submission_id) = existing.submission_id.as_ref()
            && actions
                .submission_by_id(submission_id)
                .is_some_and(|submission| {
                    submission.status == crate::work_round::SubmissionStatus::Working
                })
        {
            return Err(
                "The active WorkRound submission is still in flight; its worker cannot be replaced"
                    .into(),
            );
        }
        let round_id = existing.round_id.clone();
        let mut replaced = existing.clone();
        replaced.close(WorkRoundOutcome::Superseded, at);
        *rounds
            .rounds
            .get_mut(&round_id)
            .ok_or("Superseded WorkRound disappeared")? = replaced;
        changed_rounds.push(round_id);
    }
    if !allow_historical_worker
        && rounds
            .rounds_for_change(change)
            .iter()
            .any(|round| &round.attempt_id == attempt && &round.worker_session_id == worker)
    {
        return Err(
            "A historical WorkRound worker cannot open another round in the same Attempt".into(),
        );
    }
    let predecessor = rounds
        .rounds_for_change(change)
        .into_iter()
        .filter(|round| &round.attempt_id == attempt)
        .max_by_key(|round| round.ordinal);
    let ordinal = predecessor.map_or(0, |round| round.ordinal.saturating_add(1));
    let mut round = WorkRound::new(change.clone(), attempt.clone(), ordinal, worker.clone(), at);
    if inherit_progress {
        round.progress_fingerprint =
            predecessor.and_then(|round| round.progress_fingerprint.clone());
    }
    rounds
        .put_round(round.clone())
        .map_err(ErrorInput::message)?;
    changed_rounds.push(round.round_id.clone());
    Ok((round, changed_rounds))
}

fn consume_worker_handoff(
    db: &rusqlite::Connection,
    project: &ProjectId,
    change: &ChangeId,
    worker: &SessionId,
    id: &str,
    at: u64,
) -> Result<String, ErrorInput> {
    let raw:Option<String>=db.query_row(
        "SELECT h.record_json FROM work_round_handoffs h
         JOIN work_rounds source ON source.id=json_extract(h.record_json,'$.roundId')
         JOIN work_rounds recipient ON recipient.change_id=source.change_id AND recipient.attempt_id=source.attempt_id
         JOIN changes c ON c.id=recipient.change_id AND c.current_attempt_id=recipient.attempt_id
         WHERE h.id=?1 AND h.change_id=?2 AND source.change_id=?2 AND recipient.session_id=?3
           AND recipient.round_outcome IS NULL AND recipient.round_ordinal>source.round_ordinal
           AND json_extract(h.record_json,'$.delivered')=0",
        (id,change.as_str(),worker.as_str()),|r|r.get(0)).optional()?;
    let mut handoff: RoundHandoff = serde_json::from_str(&raw.ok_or_else(|| {
        admission_rejected("Worker handoff is no longer pending for the assigned round")
    })?)?;
    let mut before = RoundStore::default();
    before.handoffs.insert(id.to_owned(), handoff.clone());
    handoff.delivered = true;
    handoff.delivered_at_ms = Some(at);
    let mut after = RoundStore::default();
    let source_round = handoff.round_id.clone();
    after.handoffs.insert(id.to_owned(), handoff);
    let changes = crate::work_storage::save_domain(
        db,
        project,
        &RecordSelection::Change(change.clone()),
        &before,
        &after,
    )?;
    crate::change_history::append_work_changes(db, project, &changes)
        .map_err(ErrorInput::source)?;
    Ok(source_round)
}

fn admission_rejected(message: &str) -> ErrorInput {
    crate::error::ErrorScope::named("changeAuthorityRejected")
        .message(message)
        .into()
}

#[cfg(test)]
mod tests;
