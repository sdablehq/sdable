use crate::{
    ProjectId,
    action::{ActionExecution, ActionExecutionId, ActionStore, commit::ActionCommit},
    authority::ChangeId,
    candidate::{CandidateRecord, CandidateStore},
    candidate_gate::{CandidateGate, CandidateGateResult, CandidateGateStore},
    error::ErrorInput,
    evidence::{EvidenceBinding, EvidenceRecord, EvidenceStore, review::EvidenceReview},
};
use rusqlite::Connection;

mod domains;
#[cfg(any(test, feature = "test-support"))]
mod historical;
mod materials;
mod owner_io;
pub(crate) mod project_owner;
mod records;
mod review_selection;
pub use review_selection::ReviewSelection;
#[cfg(any(test, feature = "test-support"))]
mod fixtures;
pub mod review_sessions;
pub(crate) mod round_blockers;
mod sql;
#[cfg(any(test, feature = "test-support"))]
pub(crate) use fixtures::{read_fixture_domains, write_fixture_domains};
#[cfg(test)]
mod tests;

pub(crate) use owner_io::RecordSelection;

#[cfg(any(test, feature = "test-support"))]
pub use {historical::FixtureDomains, owner_io::RecordSelection as FixtureSelection};

#[derive(Debug, Clone)]
pub struct RecordChange<T> {
    pub before: Option<T>,
    pub after: Option<T>,
}

#[derive(Debug, Clone)]
pub enum WorkChange {
    Action(RecordChange<ActionExecution>),
    Submission(RecordChange<crate::work_round::WorkRoundSubmission>),
    Round(RecordChange<crate::work_round::WorkRound>),
    Handoff(RecordChange<crate::work_round::RoundHandoff>),
    PendingCommit(RecordChange<ActionCommit>),
    Evidence(RecordChange<EvidenceRecord>),
    Binding(RecordChange<EvidenceBinding>),
    Review(RecordChange<EvidenceReview>),
    Candidate(RecordChange<CandidateRecord>),
    GateConfiguration(RecordChange<CandidateGate>),
    GateResult(RecordChange<CandidateGateResult>),
}

pub fn initialize_schema(db: &Connection) -> Result<(), ErrorInput> {
    sql::initialize_schema(db)
}

pub(crate) fn workflow_control(
    db: &Connection,
    change: &ChangeId,
) -> Result<Option<crate::work_round::WorkflowControl>, ErrorInput> {
    sql::workflow_control(db, change)
}

#[derive(Default)]
pub(crate) struct RoundListFacts {
    pub awaiting_human: std::collections::BTreeSet<ChangeId>,
    pub rounds: std::collections::BTreeMap<
        ChangeId,
        (
            crate::work_round::WorkRound,
            Option<crate::authority::AttemptId>,
        ),
    >,
    pub controls: std::collections::BTreeMap<ChangeId, crate::work_round::WorkflowControl>,
    pub latest_reviews:
        std::collections::BTreeMap<ChangeId, crate::work_round::WorkRoundListReview>,
    pub pending_blockers:
        std::collections::BTreeMap<String, crate::work_round::PendingWorkRoundBlockers>,
    pub last_active_sessions: std::collections::BTreeMap<ChangeId, crate::session::SessionId>,
    pub bound_sessions: std::collections::BTreeMap<ChangeId, Vec<crate::session::SessionId>>,
}

impl RoundListFacts {
    pub(crate) fn needs_session_activity(&self) -> bool {
        self.rounds
            .values()
            .any(|(round, attempt)| round.is_open() && attempt.as_ref() == Some(&round.attempt_id))
    }

    pub(crate) fn summary(
        &self,
        change: &ChangeId,
        active: impl FnOnce(&crate::session::SessionId) -> bool,
    ) -> Option<crate::work_round::WorkRoundListSummary> {
        let (round, attempt) = self.rounds.get(change)?;
        let mut summary = crate::work_round::WorkRoundListSummary::project(
            change,
            attempt.as_ref(),
            std::slice::from_ref(round),
            self.controls.get(change),
            active,
        )?;
        summary.bound_session_ids = self.bound_sessions.get(change).cloned().unwrap_or_default();
        if !summary.working {
            summary.last_active_session_id = self.last_active_sessions.get(change).cloned();
        }
        summary.latest_review = self.latest_reviews.get(change).cloned();
        summary =
            summary.with_pending_blockers(self.pending_blockers.get(&round.round_id).cloned());
        summary.awaiting_human = self.awaiting_human.contains(change);
        Some(summary)
    }
}

pub(crate) fn round_list_facts(
    db: &Connection,
    changes: &[ChangeId],
) -> Result<RoundListFacts, ErrorInput> {
    sql::round_list_facts(db, changes)
}

pub fn save_workflow_control(
    db: &Connection,
    project: &ProjectId,
    control: &crate::work_round::WorkflowControl,
) -> Result<(), ErrorInput> {
    sql::save_workflow_control(db, project, control)
}

pub(crate) fn actions_for_command(
    db: &Connection,
    project: &ProjectId,
    command_id: &str,
) -> Result<Vec<ActionExecution>, ErrorInput> {
    sql::actions_for_command(db, project, command_id)
}

pub(crate) use owner_io::{
    DomainEdit, read_domain, read_owned_changes_filtered, read_owned_domain_filtered, save_domain,
};

pub(crate) fn load_action_observation(
    db: &Connection,
    project: &ProjectId,
    action: &ActionExecutionId,
) -> Result<ActionStore, ErrorInput> {
    read_owned_domain_filtered(
        db,
        project,
        &RecordSelection::Action(action.clone()),
        false,
        &["work_actions"],
    )
}

pub fn delete_change(
    db: &Connection,
    project: &ProjectId,
    change: &ChangeId,
) -> Result<(), ErrorInput> {
    sql::delete_change(db, project, change)
}

pub(crate) use materials::references as collect_image_references;
