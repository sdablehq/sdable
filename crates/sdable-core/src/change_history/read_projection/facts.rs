use super::*;
pub(super) fn group_key(event: &ReadEvent) -> Option<String> {
    match (&event.summary.source, &event.data) {
        (
            HistorySource::Action { execution_id, .. },
            HistoryData::ActionStarted { .. }
            | HistoryData::ActionStepRecorded { .. }
            | HistoryData::ActionSettled { .. },
        ) => Some(format!("action:{}", execution_id.as_str())),
        (
            HistorySource::Attempt { attempt_id },
            HistoryData::AttemptAllocated { .. }
            | HistoryData::AttemptBound { .. }
            | HistoryData::AttemptFailed { .. },
        ) => Some(format!("attempt:{}", attempt_id.as_str())),
        (
            HistorySource::Effect { receipt_id },
            HistoryData::EffectPrepared { .. } | HistoryData::EffectSettled { .. },
        ) => Some(format!("effect:{}", receipt_id.as_str())),
        (
            HistorySource::Accept { command_id },
            HistoryData::AcceptStepRecorded { .. } | HistoryData::AcceptSettled { .. },
        ) => Some(format!("accept:{command_id}")),
        (
            HistorySource::Cleanup { request_key },
            HistoryData::CleanupStepRecorded { .. } | HistoryData::CleanupFailed { .. },
        ) => Some(format!("cleanup:{request_key}")),
        _ => None,
    }
}

pub(super) fn explicit_start(data: &HistoryData) -> bool {
    matches!(
        data,
        HistoryData::ActionStarted { .. }
            | HistoryData::AttemptAllocated { .. }
            | HistoryData::EffectPrepared { .. }
    )
}

pub(super) fn settles(data: &HistoryData) -> bool {
    matches!(
        data,
        HistoryData::ActionSettled { .. }
            | HistoryData::AttemptBound { .. }
            | HistoryData::AttemptFailed { .. }
            | HistoryData::EffectSettled { .. }
            | HistoryData::AcceptSettled { .. }
            | HistoryData::CleanupFailed { .. }
    )
}

pub(super) fn adverse(data: &HistoryData) -> bool {
    match data {
        HistoryData::ActionStepRecorded {
            status: ActionStepStatus::Failed,
            ..
        }
        | HistoryData::AttemptFailed { .. }
        | HistoryData::CleanupFailed { .. }
        | HistoryData::ProofApplicabilityChanged { .. } => true,
        HistoryData::ActionSettled { receipt } => matches!(
            receipt.status,
            ActionStatus::Failed | ActionStatus::Cancelled | ActionStatus::NeedsInput
        ),
        HistoryData::ActionObservationPreserved { execution } => matches!(
            execution.status,
            ActionStatus::Failed | ActionStatus::Cancelled | ActionStatus::NeedsInput
        ),
        HistoryData::EffectSettled { state } => *state == crate::authority::ReceiptState::Failed,
        HistoryData::AcceptStepRecorded { state, .. } => {
            *state == crate::acceptance::AcceptStepState::Failed
        }
        HistoryData::AcceptSettled { failed, .. } => *failed,
        HistoryData::GateResultRecorded { result } => {
            result.outcome != crate::candidate_gate::CandidateGateOutcome::Succeeded
        }
        HistoryData::EvidenceReviewRecorded { review } => {
            review.failure.is_some()
                || review
                    .verdicts
                    .as_ref()
                    .is_some_and(|v| v.iter().any(|item| !item.approved))
        }
        _ => false,
    }
}

pub(super) fn action_key(data: &HistoryData) -> Option<ActionKey> {
    match data {
        HistoryData::ActionStarted { key, .. } => Some(*key),
        HistoryData::ActionStepRecorded { action_key, .. } => Some(*action_key),
        HistoryData::ActionSettled { receipt } => Some(receipt.kind),
        _ => None,
    }
}
pub(super) fn execution(event: &ReadEvent) -> Option<String> {
    match &event.data {
        HistoryData::EvidenceRecorded { record } => record
            .source_action_execution
            .as_ref()
            .map(|id| id.as_str().into()),
        HistoryData::EvidenceAdmitted { binding } => binding
            .source_action_execution
            .as_ref()
            .map(|id| id.as_str().into()),
        HistoryData::HumanAttentionRaised { execution_id, .. }
        | HistoryData::HumanDecisionRecorded { execution_id, .. } => {
            Some(execution_id.as_str().into())
        }
        _ => match &event.summary.source {
            HistorySource::Action { execution_id, .. }
            | HistorySource::EvidenceReview { execution_id, .. }
            | HistorySource::Gate { execution_id, .. } => Some(execution_id.as_str().into()),
            _ => None,
        },
    }
}

pub(super) fn associated_result(data: &HistoryData) -> bool {
    matches!(
        data,
        HistoryData::EvidenceRecorded { .. }
            | HistoryData::EvidenceAdmitted { .. }
            | HistoryData::EvidenceReviewRecorded { .. }
            | HistoryData::GateResultRecorded { .. }
    )
}
