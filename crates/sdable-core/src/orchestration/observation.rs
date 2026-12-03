use super::*;

pub fn observed_waiting_reason(
    task: &OrchestrationSubscription,
    stage: crate::authority::Stage,
    workflow: Option<&crate::work_round::WorkflowControl>,
    live: bool,
    human: bool,
    revision: u64,
    last_operation: Option<&OrchestrationOperation>,
) -> Option<String> {
    use crate::authority::Stage;
    if matches!(stage, Stage::Done | Stage::Cancelled) || live || task.active_operation_id.is_some()
    {
        return None;
    }
    if human {
        return Some("humanDecision".into());
    }
    let failed = last_operation.filter(|operation| operation.state == OperationState::Failed);
    match stage {
        Stage::Draft => failed
            .filter(|operation| operation.kind == OperationKind::Start)
            .map(|_| "operationFailed".into()),
        Stage::Running => workflow.filter(|control| !control.playing).map(|control| {
            control
                .reason
                .clone()
                .unwrap_or_else(|| "explicitContinuationRequired".into())
        }),
        Stage::Ready => {
            let current = task
                .acceptance_wait
                .as_ref()
                .filter(|facts| facts.revision == revision);
            if acceptance_retry_required(failed, current) {
                return Some("operationFailed".into());
            }
            current
                .filter(|facts| acceptance_waits(facts))
                .map(|_| "acceptanceBlocked".into())
        }
        _ => None,
    }
}

pub fn acceptance_retry_required(
    operation: Option<&OrchestrationOperation>,
    preflight: Option<&crate::acceptance::AcceptPreflight>,
) -> bool {
    let Some(operation) = operation.filter(|operation| {
        operation.state == OperationState::Failed
            && matches!(
                operation.kind,
                OperationKind::PrepareAccept | OperationKind::Accept
            )
    }) else {
        return false;
    };
    let original = operation
        .basis
        .get("acceptanceBasis")
        .and_then(serde_json::Value::as_str);
    let current = preflight.and_then(|facts| facts.acceptance_basis.as_deref());
    original.is_none() || current.is_none() || original == current
}

fn acceptance_waits(facts: &crate::acceptance::AcceptPreflight) -> bool {
    use crate::acceptance::{AcceptPreflightBlocker, AcceptPreflightOperation};
    if facts.eligible && facts.operation == AcceptPreflightOperation::Accept {
        return false;
    }
    facts.blockers.is_empty()
        || !facts.blockers.iter().all(|blocker| {
            matches!(
                blocker,
                AcceptPreflightBlocker::WriterBusy | AcceptPreflightBlocker::AcceptInProgress
            )
        })
}
