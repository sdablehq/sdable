use super::*;
use sdable_core::acceptance::{AcceptPreparation, preparation_requests::PreparationReceipt};
pub(in crate::commands) fn consume(
    receipt: PreparationReceipt,
    executing: bool,
    transport_failure: Option<serde_json::Value>,
    settle: impl FnOnce(OperationState, serde_json::Value) -> Result<(), ErrorInput>,
) -> Result<Option<AcceptPreparation>, ErrorInput> {
    match receipt {
        PreparationReceipt::Running => {
            settle(
                if executing {
                    OperationState::Accepted
                } else {
                    OperationState::Unknown
                },
                serde_json::json!({"ownerResult":if executing {"executing"} else {"unconfirmed"},"effectsReplayed":false, "failure":transport_failure}),
            )?;
            Ok(None)
        }
        PreparationReceipt::NotAdmitted => {
            settle(
                OperationState::Failed,
                serde_json::json!({"ownerResult":"notAdmitted", "effectsReplayed":false, "failure":transport_failure}),
            )?;
            Ok(None)
        }
        PreparationReceipt::Finished { result: Ok(p), .. } => {
            settle(
                if p.conflicts.is_empty() {
                    OperationState::Succeeded
                } else {
                    OperationState::Failed
                },
                serde_json::to_value(&p)?,
            )?;
            Ok(Some(p))
        }
        PreparationReceipt::Finished {
            result: Err(error), ..
        } => {
            settle(OperationState::Failed, error)?;
            Ok(None)
        }
    }
}
