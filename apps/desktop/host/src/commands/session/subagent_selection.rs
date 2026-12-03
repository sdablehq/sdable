use super::*;
use sdable_core::error::ErrorInput;
use serde_json::{Value, json};

pub(super) fn context(
    state: &RegistryState,
    preference: Option<sdable_core::session::SubagentModelPreference>,
) -> Result<Value, ErrorInput> {
    let metadata = state
        .agent_metadata
        .lock()
        .map_err(|_| "Agent metadata cache lock poisoned")?;
    let choices = metadata
        .entries
        .keys()
        .filter_map(|adapter| {
            if agent_runtime::require_managed_delegation(adapter).is_err() {
                return None;
            }
            let entry = metadata.usable_entry(adapter).ok()?;
            Some(json!({"agent":adapter,"models":entry.models}))
        })
        .collect::<Vec<_>>();
    Ok(json!({
        "preference":preference,
        "guidance":preference.map(|value| value.guidance()),
        "choices":choices,
        "selectionRule":"Choose an explicit Agent and model from this current catalog. A user-specified model takes priority. Model defaults may supply reasoning effort; the parent model is never inherited. Admission revalidates the actual runtime, workspace, permissions and model."
    }))
}
