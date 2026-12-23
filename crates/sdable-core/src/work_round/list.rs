use super::*;
use crate::authority::AttemptId;
use std::collections::BTreeSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum WorkRoundRole {
    Worker,
    Reviewer,
    Closed,
}

impl WorkRoundRole {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Worker => "worker",
            Self::Reviewer => "reviewer",
            Self::Closed => "closed",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum WorkRoundExpectedOutcome {
    ReadyOrBlockerCommand,
    IndependentReview,
    FormalReview,
}

impl WorkRoundExpectedOutcome {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ReadyOrBlockerCommand => "readyOrBlockerCommand",
            Self::IndependentReview => "independentReview",
            Self::FormalReview => "formalReview",
        }
    }
}

impl WorkRound {
    pub fn role(&self) -> WorkRoundRole {
        if self.outcome.is_some() {
            WorkRoundRole::Closed
        } else if self.review_session_id.is_some() {
            WorkRoundRole::Reviewer
        } else {
            WorkRoundRole::Worker
        }
    }

    pub fn expected_outcome(&self) -> WorkRoundExpectedOutcome {
        if self.review_session_id.is_some() {
            WorkRoundExpectedOutcome::FormalReview
        } else if self.submission_id.is_some() {
            WorkRoundExpectedOutcome::IndependentReview
        } else {
            WorkRoundExpectedOutcome::ReadyOrBlockerCommand
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkRoundListRound {
    pub round_id: String,
    pub ordinal: u32,
    pub role: WorkRoundRole,
    pub expected_outcome: WorkRoundExpectedOutcome,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub outcome: Option<WorkRoundOutcome>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkRoundListReview {
    pub round_id: String,
    pub submission_ordinal: u32,
    pub approved: Option<bool>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum WorkRoundExecutorWait {
    Waiting,
    NeedsAction,
}

pub const EXECUTOR_WAITING_REASON: &str = "executorWaiting";
pub const EXECUTOR_NEEDS_ACTION_REASON: &str = "executorNeedsAction";

impl WorkRoundExecutorWait {
    pub fn reason(self) -> &'static str {
        match self {
            Self::Waiting => EXECUTOR_WAITING_REASON,
            Self::NeedsAction => EXECUTOR_NEEDS_ACTION_REASON,
        }
    }

    pub fn from_reason(reason: &str) -> Option<Self> {
        match reason {
            EXECUTOR_WAITING_REASON => Some(Self::Waiting),
            EXECUTOR_NEEDS_ACTION_REASON => Some(Self::NeedsAction),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkRoundListSummary {
    pub playing: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pause_reason: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub executor_wait: Option<WorkRoundExecutorWait>,
    pub working: bool,
    pub awaiting_human: bool,
    pub pending_blockers: Option<super::PendingWorkRoundBlockers>,
    pub round: Option<WorkRoundListRound>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub latest_review: Option<WorkRoundListReview>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub latest_session_id: Option<SessionId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub worker_session_id: Option<SessionId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_active_session_id: Option<SessionId>,
    pub bound_session_ids: Vec<SessionId>,
}

impl WorkRoundListSummary {
    pub(crate) fn with_pending_blockers(
        mut self,
        pending: Option<super::PendingWorkRoundBlockers>,
    ) -> Self {
        self.awaiting_human = pending.is_some();
        self.pending_blockers = pending;
        self
    }

    pub fn project(
        change: &ChangeId,
        attempt: Option<&AttemptId>,
        rounds: &[WorkRound],
        control: Option<&WorkflowControl>,
        active: impl FnOnce(&SessionId) -> bool,
    ) -> Option<Self> {
        let mut ordered: Vec<&WorkRound> = rounds
            .iter()
            .filter(|round| &round.change_id == change)
            .collect();
        if ordered.is_empty() {
            return None;
        }
        ordered.sort_by_key(|round| round.ordinal);
        let open = ordered.iter().rev().find(|round| {
            round.is_open() && attempt.is_some_and(|attempt| &round.attempt_id == attempt)
        });
        let current = open.or_else(|| ordered.last());
        let playing = control.is_none_or(|control| control.playing);
        let pause_reason = control
            .filter(|control| !control.playing)
            .and_then(|control| control.reason.clone());
        let executor_wait = control.and_then(WorkflowControl::executor_wait);
        let working = open.is_some_and(|round| {
            active(
                round
                    .review_session_id
                    .as_ref()
                    .unwrap_or(&round.worker_session_id),
            )
        });
        let latest_session_id = current.map(|round| {
            round
                .review_session_id
                .as_ref()
                .unwrap_or(&round.worker_session_id)
                .clone()
        });
        let mut bound_session_ids = BTreeSet::new();
        for round in &ordered {
            bound_session_ids.insert(round.worker_session_id.clone());
            if let Some(reviewer) = &round.review_session_id {
                bound_session_ids.insert(reviewer.clone());
            }
        }
        Some(Self {
            playing,
            pause_reason,
            executor_wait,
            working,
            awaiting_human: false,
            pending_blockers: None,
            round: current.map(|round| WorkRoundListRound {
                round_id: round.round_id.clone(),
                ordinal: round.ordinal,
                role: round.role(),
                expected_outcome: round.expected_outcome(),
                outcome: round.outcome,
            }),
            latest_review: None,
            last_active_session_id: latest_session_id.clone().filter(|_| working),
            latest_session_id,
            worker_session_id: current.map(|round| round.worker_session_id.clone()),
            bound_session_ids: bound_session_ids.into_iter().collect(),
        })
    }
}
