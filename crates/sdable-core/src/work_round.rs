mod blocker;
pub use blocker::{
    HumanBlockerInput, PendingWorkRoundBlockers, RuntimeWorkRoundBlocker, WorkRoundBlocker,
    WorkRoundBlockerDecision, WorkRoundBlockerScope,
};

use crate::{
    action::{ActionExecutionId, ActionStore},
    authority::{AttemptId, ChangeId},
    session::{SessionId, TurnId},
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const MAX_IN_SESSION_RESUMES: u32 = 1;

mod card;
pub use card::{WorkRoundActivityScope, WorkRoundCardObservation, WorkRoundCardStatus};
mod list;
pub use list::{
    EXECUTOR_NEEDS_ACTION_REASON, EXECUTOR_WAITING_REASON, WorkRoundExecutorWait,
    WorkRoundExpectedOutcome, WorkRoundListReview, WorkRoundListRound, WorkRoundListSummary,
    WorkRoundRole,
};

#[derive(Clone, Copy)]
pub struct WorkerTurnBasis<'a> {
    pub definition_revision: crate::authority::Revision,
    pub handoff_id: Option<&'a str>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkReport {
    pub author_summary: String,
    pub verification: String,
    pub unresolved_gaps: String,
}

impl WorkReport {
    pub fn validate(&self) -> Result<(), String> {
        for (field, value) in [
            ("authorSummary", &self.author_summary),
            ("verification", &self.verification),
            ("unresolvedGaps", &self.unresolved_gaps),
        ] {
            if value.trim().is_empty() {
                return Err(format!("Work report requires {field}"));
            }
            if value.contains('\0') {
                return Err(format!("Work report {field} must not contain NUL"));
            }
        }
        if [
            self.author_summary.as_str(),
            self.verification.as_str(),
            self.unresolved_gaps.as_str(),
        ]
        .iter()
        .any(|value| *value != value.trim())
        {
            return Err("Work report fields must not have surrounding whitespace".into());
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SubmissionStatus {
    Working,
    Completed,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkRoundSubmission {
    pub request_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub round_id: Option<String>,
    pub execution_id: ActionExecutionId,
    #[serde(deserialize_with = "present_option")]
    pub requester_session_id: Option<SessionId>,
    #[serde(deserialize_with = "present_option")]
    pub requester_turn_id: Option<TurnId>,
    #[serde(deserialize_with = "present_option")]
    pub commit_message: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub work_report: Option<WorkReport>,
    pub request_key: String,
    pub status: SubmissionStatus,
    pub created_at_ms: u64,
    pub updated_at_ms: u64,
    pub result: Option<serde_json::Value>,
    pub error: Option<String>,
}

impl WorkRoundSubmission {
    pub fn has_request_identity(&self) -> bool {
        self.request_id == submission_identity(&self.execution_id, &self.request_key)
    }

    pub fn ensure_same_commit_message(&self, normalized: &str) -> Result<(), String> {
        if self.commit_message.as_deref() != Some(normalized) {
            return Err("Ready request key already belongs to a different commit message".into());
        }
        Ok(())
    }

    pub fn ensure_same_work_report(&self, report: &WorkReport) -> Result<(), String> {
        if self.work_report.as_ref() != Some(report) {
            return Err("Ready request key already belongs to a different work report".into());
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum WorkRoundOutcome {
    Ready,
    Rejected,
    Incomplete,
    Blocked,
    Stopped,
    Superseded,
    Failed,
}

impl WorkRoundOutcome {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ready => "ready",
            Self::Rejected => "rejected",
            Self::Incomplete => "incomplete",
            Self::Blocked => "blocked",
            Self::Stopped => "stopped",
            Self::Superseded => "superseded",
            Self::Failed => "failed",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkRound {
    pub round_id: String,
    pub change_id: ChangeId,
    pub attempt_id: AttemptId,
    pub ordinal: u32,
    pub worker_session_id: SessionId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub submission_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub review_session_id: Option<SessionId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub handoff_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outcome: Option<WorkRoundOutcome>,
    pub created_at_ms: u64,
    pub updated_at_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub closed_at_ms: Option<u64>,
    #[serde(default)]
    pub worker_resume_count: u32,
    #[serde(default)]
    pub reviewer_resume_count: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub progress_fingerprint: Option<String>,
}

impl WorkRound {
    pub fn new(
        change_id: ChangeId,
        attempt_id: AttemptId,
        ordinal: u32,
        worker_session_id: SessionId,
        at: u64,
    ) -> Self {
        Self {
            round_id: round_identity(&attempt_id, ordinal),
            change_id,
            attempt_id,
            ordinal,
            worker_session_id,
            submission_id: None,
            review_session_id: None,
            handoff_id: None,
            outcome: None,
            created_at_ms: at,
            updated_at_ms: at,
            closed_at_ms: None,
            worker_resume_count: 0,
            reviewer_resume_count: 0,
            progress_fingerprint: None,
        }
    }

    pub fn is_open(&self) -> bool {
        self.outcome.is_none()
    }

    pub fn close(&mut self, outcome: WorkRoundOutcome, at: u64) {
        self.outcome = Some(outcome);
        self.updated_at_ms = at;
        self.closed_at_ms = Some(at);
    }

    fn validate(&self) -> Result<(), String> {
        if self.round_id != round_identity(&self.attempt_id, self.ordinal) {
            return Err("Work round identity differs from its Attempt and ordinal".into());
        }
        if self.worker_session_id.as_str().is_empty() {
            return Err("Work round requires its worker Session".into());
        }
        Ok(())
    }
}

pub fn round_identity(attempt: &AttemptId, ordinal: u32) -> String {
    format!("work-round:{}:{ordinal}", attempt.as_str())
}

pub fn handoff_identity(round_id: &str) -> String {
    format!("work-round-handoff:{round_id}")
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RoundHandoff {
    pub handoff_id: String,
    pub round_id: String,
    pub change_id: ChangeId,
    pub attempt_id: AttemptId,
    pub reason: String,
    #[serde(default)]
    pub failed_items: Vec<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub review: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub previous_work_report: Option<WorkReport>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub material_basis: Option<String>,
    pub delivered: bool,
    pub created_at_ms: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delivered_at_ms: Option<u64>,
}

impl RoundHandoff {
    fn validate(&self) -> Result<(), String> {
        if self.handoff_id != handoff_identity(&self.round_id) {
            return Err("Round handoff identity differs from its source round".into());
        }
        if self.reason.trim().is_empty() {
            return Err("Round handoff requires its reason".into());
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RoundStore {
    pub rounds: BTreeMap<String, WorkRound>,
    #[serde(default)]
    pub handoffs: BTreeMap<String, RoundHandoff>,
}

impl RoundStore {
    pub fn round(&self, id: &str) -> Option<&WorkRound> {
        self.rounds.get(id)
    }

    pub fn active_round(&self, change: &ChangeId, attempt: &AttemptId) -> Option<&WorkRound> {
        self.rounds.values().find(|round| {
            &round.change_id == change && &round.attempt_id == attempt && round.is_open()
        })
    }

    pub fn current_for_session(
        &self,
        session: &SessionId,
        attempt: Option<&AttemptId>,
    ) -> Option<&WorkRound> {
        self.rounds.values().find(|round| {
            &round.worker_session_id == session
                && round.is_open()
                && attempt.is_none_or(|attempt| &round.attempt_id == attempt)
        })
    }

    pub fn rounds_for_change(&self, change: &ChangeId) -> Vec<&WorkRound> {
        self.rounds
            .values()
            .filter(|round| &round.change_id == change)
            .collect()
    }

    pub fn put_round(&mut self, round: WorkRound) -> Result<(), String> {
        round.validate()?;
        if let Some(existing) = self.rounds.get(&round.round_id) {
            if existing != &round {
                return Err("Work round identity already belongs to different state".into());
            }
            if round.is_open() {
                return Err("Attempt already owns an open WorkRound".into());
            }
            return Ok(());
        }
        if round.is_open()
            && self.rounds.values().any(|other| {
                other.change_id == round.change_id
                    && other.attempt_id == round.attempt_id
                    && other.is_open()
            })
        {
            return Err("Attempt already owns an open WorkRound".into());
        }
        self.rounds.insert(round.round_id.clone(), round);
        Ok(())
    }

    pub fn put_handoff(&mut self, handoff: RoundHandoff) -> Result<(), String> {
        handoff.validate()?;
        if let Some(existing) = self.handoffs.get(&handoff.handoff_id) {
            if existing != &handoff {
                return Err("Round handoff identity already belongs to different state".into());
            }
            return Ok(());
        }
        self.handoffs.insert(handoff.handoff_id.clone(), handoff);
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowControl {
    pub change_id: ChangeId,
    pub playing: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    pub updated_at_ms: u64,
}

impl WorkflowControl {
    pub fn playing(change: ChangeId, at: u64) -> Self {
        Self {
            change_id: change,
            playing: true,
            reason: None,
            updated_at_ms: at,
        }
    }

    pub fn paused(change: ChangeId, reason: &str, at: u64) -> Self {
        Self {
            change_id: change,
            playing: false,
            reason: Some(reason.into()),
            updated_at_ms: at,
        }
    }

    pub fn waiting(change: ChangeId, reason: &str, at: u64) -> Self {
        Self {
            change_id: change,
            playing: true,
            reason: Some(reason.into()),
            updated_at_ms: at,
        }
    }

    pub fn executor_wait(&self) -> Option<crate::work_round::WorkRoundExecutorWait> {
        if !self.playing {
            return None;
        }
        self.reason
            .as_deref()
            .and_then(crate::work_round::WorkRoundExecutorWait::from_reason)
    }
}

pub fn normalize_commit_message(message: &str) -> Result<String, String> {
    if message.contains('\0') {
        return Err("Commit message must not contain NUL".into());
    }
    let normalized = message.replace("\r\n", "\n");
    let body = normalized.trim_end_matches('\n');
    let subject = body.lines().next().unwrap_or_default();
    let (prefix, description) = subject
        .split_once(':')
        .ok_or("Commit message requires a Conventional Commit subject")?;
    let prefix = prefix.strip_suffix('!').unwrap_or(prefix);
    let (kind, scope) = match prefix.split_once('(') {
        Some((kind, scope))
            if scope.ends_with(')')
                && scope.len() > 1
                && !scope[..scope.len() - 1].contains(['(', ')']) =>
        {
            (kind, true)
        }
        Some(_) => return Err("Commit message has an invalid scope".into()),
        None => (prefix, false),
    };
    if kind.is_empty()
        || !kind.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
        || !description.starts_with(' ')
        || description.trim().is_empty()
        || (!scope && prefix.contains(')'))
    {
        return Err("Commit message requires a valid Conventional Commit subject".into());
    }
    if body.lines().any(|line| {
        let line = line.trim_start();
        line.split_once([':', '#'])
            .is_some_and(|(key, _)| key.trim().eq_ignore_ascii_case("sdable-accept"))
    }) {
        return Err("Commit message contains a reserved Sdable-Accept trailer".into());
    }
    Ok(format!("{body}\n"))
}

fn present_option<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(deserializer)
}

fn submission_identity(execution: &ActionExecutionId, key: &str) -> String {
    let input = serde_json::to_vec(&(execution, key)).expect("string tuple");
    format!(
        "ready-request:{:x}",
        <sha2::Sha256 as sha2::Digest>::digest(input)
    )
}

impl ActionStore {
    pub fn has_pending_submission_for_change(
        &self,
        project: &crate::ProjectId,
        change: &ChangeId,
    ) -> bool {
        self.submissions.values().any(|submission| {
            submission.status == SubmissionStatus::Working
                && self
                    .executions
                    .get(&submission.execution_id)
                    .is_some_and(|execution| {
                        &execution.project_id == project
                            && execution.change_id.as_ref() == Some(change)
                    })
        })
    }

    pub fn submission(
        &self,
        execution: &ActionExecutionId,
        key: &str,
    ) -> Option<WorkRoundSubmission> {
        self.submissions
            .get(&submission_identity(execution, key))
            .cloned()
    }

    pub fn submission_by_id(&self, request_id: &str) -> Option<WorkRoundSubmission> {
        self.submissions.get(request_id).cloned()
    }

    pub fn submissions_for_change(&self, change: &ChangeId) -> Vec<WorkRoundSubmission> {
        self.submissions
            .values()
            .filter(|submission| {
                self.executions
                    .get(&submission.execution_id)
                    .is_some_and(|execution| execution.change_id.as_ref() == Some(change))
            })
            .cloned()
            .collect()
    }

    #[allow(clippy::too_many_arguments)]
    pub fn submit_work_round_submission(
        &mut self,
        rounds: &mut RoundStore,
        execution: &ActionExecutionId,
        key: &str,
        requester_session_id: &SessionId,
        requester_turn_id: &TurnId,
        commit_message: &str,
        work_report: &WorkReport,
        at: u64,
    ) -> Result<(WorkRoundSubmission, bool), String> {
        let commit_message = normalize_commit_message(commit_message)?;
        work_report.validate()?;
        if key.trim() != key || key.is_empty() || key.len() > 128 {
            return Err(
                "Ready request key must contain 1 to 128 bytes without surrounding whitespace"
                    .into(),
            );
        }
        if let Some(existing) = self.submission(execution, key) {
            if existing.requester_session_id.as_ref() != Some(requester_session_id) {
                return Err("Ready request key belongs to a different worker Session".into());
            }
            existing.ensure_same_commit_message(&commit_message)?;
            existing.ensure_same_work_report(work_report)?;
            return Ok((existing, false));
        }
        if requester_session_id.as_str().is_empty() {
            return Err("Ready submission requires its actual requesting Session".into());
        }
        if requester_turn_id.as_str().is_empty() {
            return Err("Ready submission requires its actual requesting Turn".into());
        }
        let goal = self
            .execution(execution)
            .ok_or("ImplementChange objective disappeared")?;
        if goal.kind != crate::action::ActionKey::ImplementChange {
            return Err("Ready submission requires its ImplementChange receipt".into());
        }
        let change = goal
            .change_id
            .clone()
            .ok_or("Ready submission requires its Change")?;
        let attempt = goal
            .attempt_id
            .clone()
            .ok_or("Ready submission requires its Attempt")?;
        let round = rounds
            .active_round(&change, &attempt)
            .cloned()
            .ok_or("Ready submission requires a current Coordinator-owned WorkRound")?;
        if &round.worker_session_id != requester_session_id {
            return Err(
                "Ready command belongs to a Session that is not the current WorkRound worker"
                    .into(),
            );
        }
        if round.submission_id.is_some() {
            return Err(
                "The active WorkRound already accepted a Ready submission; query its request key"
                    .into(),
            );
        }
        let request = WorkRoundSubmission {
            request_id: submission_identity(execution, key),
            round_id: Some(round.round_id.clone()),
            execution_id: execution.clone(),
            requester_session_id: Some(requester_session_id.clone()),
            requester_turn_id: Some(requester_turn_id.clone()),
            commit_message: Some(commit_message),
            work_report: Some(work_report.clone()),
            request_key: key.into(),
            status: SubmissionStatus::Working,
            created_at_ms: at,
            updated_at_ms: at,
            result: None,
            error: None,
        };
        let mut updated = round;
        updated.submission_id = Some(request.request_id.clone());
        updated.updated_at_ms = at;
        if let Some(stored) = rounds.rounds.get_mut(&updated.round_id) {
            *stored = updated;
        }
        self.submissions
            .insert(request.request_id.clone(), request.clone());
        Ok((request, true))
    }

    pub fn finish_submission(
        &mut self,
        execution: &ActionExecutionId,
        key: &str,
        result: Result<serde_json::Value, crate::error::ErrorInput>,
        at: u64,
    ) -> Result<WorkRoundSubmission, String> {
        let request = self
            .submissions
            .get_mut(&submission_identity(execution, key))
            .ok_or("Ready submission disappeared")?;
        let (status, value, error) = match result {
            Ok(value) => (SubmissionStatus::Completed, Some(value), None),
            Err(error) => {
                let error = crate::error::ErrorScope::named("agentToolFailed").capture(error);
                let value = serde_json::json!({"code":error.code,"data":error.diagnostic_data(),"message":error.technical_detail});
                (
                    SubmissionStatus::Failed,
                    Some(value),
                    Some(error.to_string()),
                )
            }
        };
        if request.status != SubmissionStatus::Working {
            if request.status == status && request.result == value && request.error == error {
                return Ok(request.clone());
            }
            return Err("Ready submission already has a different terminal result".into());
        }
        request.status = status;
        request.result = value;
        request.error = error;
        request.updated_at_ms = at;
        Ok(request.clone())
    }

    pub(crate) fn complete_formed_ready(
        &mut self,
        change: &crate::authority::ChangeRecord,
        request_id: &str,
        review: &crate::evidence::review::EvidenceReview,
        at: u64,
    ) -> Result<WorkRoundSubmission, crate::error::ErrorInput> {
        let request = self
            .submission_by_id(request_id)
            .ok_or("Ready submission disappeared")?;
        let result = serde_json::json!({
            "status": "ready", "changeId": change.id, "revision": change.revision,
            "reviewRevision": change.review_revision,
            "candidateBasis": change.candidate_basis,
            "review": crate::evidence::review::ReviewReceipt::from(review),
        });
        if request.status == SubmissionStatus::Completed && request.result.as_ref() == Some(&result)
        {
            return Ok(request);
        }
        if request.status != SubmissionStatus::Working {
            return Err("Ready submission is not working".into());
        }
        let goal = self
            .execution(&request.execution_id)
            .ok_or("ImplementChange objective disappeared")?;
        let revision = goal.revision;
        self.update(&request.execution_id, revision, at, |goal| {
            goal.status = crate::action::ActionStatus::Completed;
            goal.material_basis = change.candidate_basis.clone();
            goal.result_source_turn_id = request.requester_turn_id.clone();
            goal.blocker = None;
            goal.error_code = None;
            goal.result_reason = None;
            goal.recoverable = false;
            goal.projection_revision = Some(change.revision);
            goal.result_summary = Some(serde_json::json!({
                "changeId":change.id, "stage":"Ready", "candidateBasis":change.candidate_basis,
                "reviewRevision":change.review_revision,
            }));
            if let Some(step) = goal.steps.first_mut() {
                step.status = crate::action::ActionStepStatus::Completed;
                step.detail = Some("Core formed Ready from the exact sealed Candidate".into());
            }
        })
        .map_err(crate::error::ErrorInput::from)?;
        self.finish_submission(&request.execution_id, &request.request_key, Ok(result), at)
            .map_err(crate::error::ErrorInput::message)
    }

    pub fn cancel_submissions(
        &mut self,
        rounds: &mut RoundStore,
        project: &crate::ProjectId,
        change: &ChangeId,
        requester: Option<&SessionId>,
        at: u64,
    ) -> Result<Vec<String>, crate::error::ErrorInput> {
        let pending = self
            .submissions
            .values()
            .filter(|request| {
                request.status == SubmissionStatus::Working
                    && requester.is_none_or(|id| request.requester_session_id.as_ref() == Some(id))
                    && self.execution(&request.execution_id).is_some_and(|goal| {
                        &goal.project_id == project && goal.change_id.as_ref() == Some(change)
                    })
            })
            .map(|request| (request.execution_id.clone(), request.request_key.clone()))
            .collect::<Vec<_>>();
        let mut changed_rounds = Vec::new();
        for (execution, key) in pending {
            let failure = crate::error::ErrorScope::named("changeAuthorityRejected")
                .message("The original Ready request was cancelled by Stop");
            self.finish_submission(&execution, &key, Err(failure.into()), at)
                .map_err(crate::error::ErrorInput::message)?;
            if let Some(submission) = self.submission(&execution, &key) {
                changed_rounds.extend(submission.round_id.iter().cloned());
                Self::close_round_for_submission(
                    rounds,
                    &submission,
                    WorkRoundOutcome::Stopped,
                    at,
                );
            }
        }
        Ok(changed_rounds)
    }

    pub fn close_round_for_submission(
        rounds: &mut RoundStore,
        submission: &WorkRoundSubmission,
        outcome: WorkRoundOutcome,
        at: u64,
    ) {
        let Some(round_id) = submission.round_id.as_ref() else {
            return;
        };
        if let Some(round) = rounds.rounds.get_mut(round_id) {
            round.close(outcome, at);
        }
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn submit_ready_request(
        &mut self,
        execution: &ActionExecutionId,
        key: &str,
        requester_session_id: &SessionId,
        requester_turn_id: &TurnId,
        commit_message: &str,
        at: u64,
    ) -> Result<(WorkRoundSubmission, bool), String> {
        let mut rounds = RoundStore::default();
        let goal = self
            .execution(execution)
            .ok_or("ImplementChange objective disappeared")?;
        rounds.put_round(WorkRound::new(
            goal.change_id
                .clone()
                .ok_or("Ready submission requires its Change")?,
            goal.attempt_id
                .clone()
                .ok_or("Ready submission requires its Attempt")?,
            0,
            requester_session_id.clone(),
            at,
        ))?;
        self.submit_work_round_submission(
            &mut rounds,
            execution,
            key,
            requester_session_id,
            requester_turn_id,
            commit_message,
            &WorkReport {
                author_summary: "Test fixture".into(),
                verification: "Test fixture".into(),
                unresolved_gaps: "Test fixture".into(),
            },
            at,
        )
    }

    pub(super) fn recover_submissions(
        &mut self,
        at: u64,
        protected: &std::collections::BTreeSet<String>,
    ) {
        for request in self
            .submissions
            .values_mut()
            .filter(|r| r.status == SubmissionStatus::Working)
        {
            if protected.contains(&request.request_id) {
                continue;
            }
            let completed = self.executions.get(&request.execution_id).filter(|goal| {
                goal.kind == crate::action::ActionKey::ImplementChange
                    && goal.status == crate::action::ActionStatus::Completed
                    && goal.material_basis.is_some()
            });
            if let Some(goal) = completed {
                request.status = SubmissionStatus::Completed;
                let mut result = serde_json::json!({"status":"ready", "changeId":goal.change_id,
                    "candidateBasis":goal.material_basis, "revision":goal.projection_revision});
                if let Some(review_revision) = goal
                    .result_summary
                    .as_ref()
                    .and_then(|summary| summary.get("reviewRevision"))
                    .and_then(serde_json::Value::as_u64)
                {
                    result["reviewRevision"] = review_revision.into();
                }
                request.result = Some(result);
            } else {
                request.status = SubmissionStatus::Failed;
                request.error = Some("Host restarted before Ready request completed; inspect current Change and resume through Core".into());
            }
            request.updated_at_ms = at;
        }
    }
}

#[cfg(test)]
mod tests;
