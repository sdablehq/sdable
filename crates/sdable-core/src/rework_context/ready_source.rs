use crate::{
    action::{
        ActionExecution, ActionKey, ActionStore,
        ready_request::{ReadyRequest, ReadyRequestStatus},
    },
    authority::{AuthorityStore, ChangeRecord},
    candidate::{CandidateRecord, CandidateStore},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReadySourceError {
    AmbiguousReceipt,
    CandidateMissing,
    CandidateAmbiguous,
    ReviewIdentityMismatch,
}

impl std::fmt::Display for ReadySourceError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::AmbiguousReceipt => "Multiple successful Ready receipts have the same revision",
            Self::CandidateMissing => "Successful Ready receipt has no exact sealed Candidate",
            Self::CandidateAmbiguous => "Successful Ready receipt has multiple sealed Candidates",
            Self::ReviewIdentityMismatch => {
                "Successful Ready receipt and Candidate reference different Reviews"
            }
        })
    }
}
impl std::error::Error for ReadySourceError {}

pub(super) fn request(
    actions: &ActionStore,
    change: &ChangeRecord,
    basis: &str,
    upper_revision: u64,
    previous_revision: Option<u64>,
) -> Result<Option<(u64, ReadyRequest, ActionExecution)>, ReadySourceError> {
    let mut selected: Option<(u64, u64, &ReadyRequest, &ActionExecution)> = None;
    let mut tied = false;
    for request in actions.submissions.values() {
        let Some(execution) = actions.execution(&request.execution_id) else {
            continue;
        };
        let Some(result) = request.result.as_ref() else {
            continue;
        };
        let Some(token) = result
            .get("reviewRevision")
            .or_else(|| result.get("revision"))
            .and_then(|value| value.as_u64())
        else {
            continue;
        };
        let material_revision = result
            .get("revision")
            .and_then(|value| value.as_u64())
            .unwrap_or(token);
        if request.status != ReadyRequestStatus::Completed
            || result.get("status").and_then(|value| value.as_str()) != Some("ready")
            || result.get("changeId").and_then(|value| value.as_str()) != Some(change.id.as_str())
            || result
                .get("candidateBasis")
                .and_then(|value| value.as_str())
                != Some(basis)
            || token > upper_revision
            || previous_revision.is_some_and(|previous| token <= previous)
            || execution.project_id != change.project_id
            || execution.change_id.as_ref() != Some(&change.id)
            || execution.attempt_id != change.attempt_id
            || execution.kind != ActionKey::ImplementChange
        {
            continue;
        }
        match selected {
            None => {
                selected = Some((token, material_revision, request, execution));
                tied = false;
            }
            Some((prior, _, _, _)) if token > prior => {
                selected = Some((token, material_revision, request, execution));
                tied = false;
            }
            Some((prior, _, _, _)) if token == prior => tied = true,
            _ => {}
        }
    }
    if tied {
        return Err(ReadySourceError::AmbiguousReceipt);
    }
    Ok(selected.map(|(_, revision, request, execution)| {
        (revision, request.clone(), execution.clone())
    }))
}

pub(super) fn candidate(
    candidates: &CandidateStore,
    change: &ChangeRecord,
    basis: &str,
    request: &ReadyRequest,
    execution: &ActionExecution,
) -> Result<CandidateRecord, ReadySourceError> {
    let mut selected = candidates
        .candidates_for_change(&change.project_id, &change.id)
        .into_iter()
        .filter(|candidate| {
            candidate.sealed
                && Some(&candidate.attempt_id) == execution.attempt_id.as_ref()
                && candidate.candidate_basis == basis
                && candidate
                    .review_basis
                    .as_ref()
                    .is_some_and(|review| review.ready_request_id == request.request_id)
        });
    let first = selected.next().ok_or(ReadySourceError::CandidateMissing)?;
    if selected.next().is_some() {
        return Err(ReadySourceError::CandidateAmbiguous);
    }
    let receipt_session = request
        .result
        .as_ref()
        .and_then(|value| value.pointer("/review/reviewSessionId"))
        .and_then(|value| value.as_str());
    if receipt_session.is_some_and(|session| {
        first
            .review_basis
            .as_ref()
            .is_none_or(|basis| basis.review_session_id.as_str() != session)
    }) {
        return Err(ReadySourceError::ReviewIdentityMismatch);
    }
    Ok(first)
}

pub fn successful_ready_candidate(
    actions: &ActionStore,
    candidates: &CandidateStore,
    change: &ChangeRecord,
    authority: &AuthorityStore,
) -> Result<Option<(ReadyRequest, CandidateRecord)>, ReadySourceError> {
    let previous = authority
        .latest_rework_review(&change.id)
        .map(|review| review.revision);
    successful_ready_candidate_after(actions, candidates, change, previous)
}

pub(crate) fn successful_ready_candidate_after(
    actions: &ActionStore,
    candidates: &CandidateStore,
    change: &ChangeRecord,
    previous: Option<u64>,
) -> Result<Option<(ReadyRequest, CandidateRecord)>, ReadySourceError> {
    let Some(basis) = change.candidate_basis.as_deref() else {
        return Ok(None);
    };
    let Some((_, request, execution)) =
        request(actions, change, basis, change.review_revision, previous)?
    else {
        return Ok(None);
    };
    let candidate = candidate(candidates, change, basis, &request, &execution)?;
    Ok(Some((request, candidate)))
}
