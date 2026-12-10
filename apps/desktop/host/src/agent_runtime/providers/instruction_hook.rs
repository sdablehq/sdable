use crate::agents;
use sdable_core::error::ErrorInput;
use serde_json::Value;

pub(super) fn outcome_unknown(error: &ErrorInput) -> bool {
    error
        .find_source::<agents::RpcResponseError>()
        .and_then(|error| error.error.pointer("/data/sdable.com~1turn-instructions"))
        .is_some_and(|claim| {
            claim.get("version").and_then(Value::as_u64) == Some(1)
                && claim.get("outcome").and_then(Value::as_str) == Some("unknown")
        })
}
